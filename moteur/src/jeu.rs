//! Cœur du moteur : interpréteur du script et état de l'affichage.
//!
//! Reproduit la boucle de `P_GIRL.EXE` 1.01 : à chaque image, FUN_00401c30
//! fait avancer les effets bloquants ; s'il n'y en a plus, il anime les
//! yeux et les bouches (FUN_00414860) puis, selon l'état d'attente, exécute
//! le script (FUN_00411030) jusqu'à ce qu'un gestionnaire rende la main.
//! Les adresses `FUN_…` renvoient à cet exécutable (voir la fiche moteur).
//! Rien du jeu n'est inclus : tout est lu dans les fichiers du joueur.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::archive::Archive;
use crate::effets::{self, Alea};
use crate::image::{self, Surface, colorref};
use crate::police::Police;
use crate::script::{Choix, Cmd, Elem, Element, Script, Val};
use crate::son::{self, Pcm};

#[path = "systeme.rs"]
mod systeme;
pub use systeme::{Demande, NB_EMPLACEMENTS, Systeme};
#[path = "modes.rs"]
mod modes;

pub const LARGEUR: i32 = 640;
pub const HAUTEUR: i32 = 480;

// Fenêtre de texte (FUN_00401450) : curseur de départ (102, 385), lignes de
// 23 pixels, page pleine quand y ≥ 385 + 92, rectangle (0, 380, 640, 100).
const TEXTE_X0: i32 = 0x66;
const TEXTE_Y0: i32 = 0x181;
const TEXTE_HAUT_MAX: i32 = 0x5c;
const TEXTE_INTERLIGNE: i32 = 0x17;
const FENETRE: (i32, i32, i32, i32) = (0, 0x17c, 0x280, 100);
/// Avance d'un caractère d'un octet en mode cellule : 11 pixels, valeur
/// **choisie** (demi-largeur de MS Gothic 22 px sans gras). L'original avance
/// de la largeur mesurée par GDI, plus probablement 12 pixels en gras simulé
/// (non vérifié, MS Gothic absente du Mac).
const AVANCE_SIMPLE: i32 = 11;
/// Lignes gardées dans l'historique (LOG).
const HISTORIQUE_MAX: usize = 2000;

/// Commandes qui terminent une page de texte (FUN_00411600 : fin d'une
/// attente, d'un choix ou d'une voix à attente), ou après lesquelles l'ordre
/// du fichier n'est plus celui de l'exécution.
fn fin_de_page(c: &Cmd) -> bool {
    matches!(
        c,
        Cmd::Attente { .. }
            | Cmd::Choix(_)
            | Cmd::Aller(_)
            | Cmd::SaufSi { .. }
            | Cmd::Appel { .. }
            | Cmd::Retour
            | Cmd::Carte { .. }
    ) || matches!(c, Cmd::Voix { a, .. } if *a != 0)
}

/// Interligne d'une page de `n` lignes : 23 jusqu'à 4, 18 pour 5 (resserrée,
/// ajout du moteur réécrit), 23 au-delà (la page déborde et continue après
/// un clic : `Attente::Suite`).
pub fn interligne_pour(n: usize) -> i32 {
    if n == 5 { 18 } else { TEXTE_INTERLIGNE }
}
/// Couleur des mots-clés (FUN_004031e0 : `SetTextColor(0xffff00)`, une
/// COLORREF, donc R = 0, V = 255, B = 255).
const COULEUR_MOT_CLE: u32 = 0xffff00;
/// Couleur d'un mot-clé survolé dans un choix (FUN_00413af0 : COLORREF 0xff).
const COULEUR_SURVOL: u32 = 0x0000ff;

/// Tables de l'exécutable (0x43995c) : images des yeux et des bouches.
const TABLES_ANIM: [[i32; 4]; 2] = [[0, 1, 2, 1], [0, 1, 0, 1]];
/// Teintes des personnages selon le moment de la journée (0x439978,
/// COLORREF) : 1 = soir (orangé), 2 = nuit (noir), appliquées à 0x20/128.
const TEINTES: [u32; 3] = [0, 0x0066cc, 0x000000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canal {
    Voix,
    Son,
    /// Son d'une vidéo (joué par DirectShow dans l'original).
    Video,
}

/// Sortie sonore fournie par la plateforme (SDL ou rien en mode sans fenêtre).
pub trait Audio {
    fn jouer(&mut self, canal: Canal, pcm: &Pcm, boucle: bool);
    fn arreter(&mut self, canal: Canal);
    fn en_cours(&self, canal: Canal) -> bool;
    /// Niveau de la voix à la position de lecture (FUN_00408ed0, appelé par
    /// FUN_004031c0 avec le seuil 0x90) : -1 aucune voix, 0 échantillon dans
    /// ±seuil, 1 au-delà.
    fn niveau_voix(&self, seuil: i32) -> i32;
    /// Musique : joue un fichier MIDI depuis le début, répété sans fin ou
    /// une fois (FUN_004083a0).
    fn musique_jouer(&mut self, midi: &[u8], boucle: bool);
    /// Arrêt immédiat (FUN_00408670).
    fn musique_arreter(&mut self);
    /// `IsPlaying` (FUN_00408490).
    fn musique_en_cours(&self) -> bool;
    /// Atténuation en centièmes de décibel, de −9600 à 0
    /// (`IDirectMusicAudioPath::SetVolume`, FUN_004086f0).
    fn musique_volume(&mut self, centibels: i32);
    /// Gain linéaire (0 à 1) d'un canal de sons (voix, bruitages).
    fn volume(&mut self, _canal: Canal, _gain: f32) {}
}

/// Audio muet : les sons sont considérés comme finis aussitôt ; la musique
/// est tenue pour jouée jusqu'à son arrêt, pour que le fondu de sortie
/// (état 3) se déroule comme avec du son.
#[derive(Default)]
pub struct AudioMuet {
    musique: bool,
}

impl Audio for AudioMuet {
    fn jouer(&mut self, _: Canal, _: &Pcm, _: bool) {}
    fn arreter(&mut self, _: Canal) {}
    fn en_cours(&self, _: Canal) -> bool {
        false
    }
    fn niveau_voix(&self, _: i32) -> i32 {
        -1
    }
    fn musique_jouer(&mut self, _: &[u8], _: bool) {
        self.musique = true;
    }
    fn musique_arreter(&mut self) {
        self.musique = false;
    }
    fn musique_en_cours(&self) -> bool {
        self.musique
    }
    fn musique_volume(&mut self, _: i32) {}
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Entree {
    pub souris: (i32, i32),
    /// Clic gauche relâché pendant cette image.
    pub clic: bool,
    /// La souris a bougé (relance le délai d'un choix, FUN_00415d90).
    pub mouvement: bool,
    /// Clic droit relâché pendant cette image (fenêtre de texte cachée,
    /// menus refermés).
    pub clic_droit: bool,
    /// Bouton gauche tenu (curseurs de volume).
    pub bouton: bool,
    /// Molette ou glissement : crans vers le haut (positifs) ou le bas.
    pub molette: i32,
    /// Saut de tout le texte tant que c'est vrai (touche Ctrl tenue).
    pub saut_tout: bool,
    /// Demande de fermeture (fenêtre fermée, touche Échap, retour Android) :
    /// le moteur demande confirmation, puis émet `Demande::Quitter`.
    pub quitter: bool,
    /// Touche Retour d'Android dans un mode du titre (galerie, scènes,
    /// musique) : comme TITLE (image ou scène → liste, liste → titre).
    pub retour: bool,
}

#[derive(Clone, Debug)]
pub struct Reglages {
    /// Délai du texte en pas de 16 ms par caractère double (`+0x1b00`,
    /// 1 dans le constructeur, 0x40ff82 ; modifiable dans les options).
    pub delai_texte: u32,
    /// Ombre noire décalée de (1, 1) sous le texte (FUN_00415e00, réglage).
    pub ombre: bool,
    /// Vitesse des effets (`+0x1afc`, 1 dans le constructeur, 0x40ff7c) :
    /// FUN_0040d950 prend durée × vitesse / 3, la vitesse étant celle de
    /// FUN_00413060 (voir `Jeu::vitesse`).
    pub vitesse_effets: u32,
    /// Mode automatique : clics simulés, premier élément de chaque choix.
    pub auto: bool,
    /// Volumes 0..100 (musique : FUN_00408520(0x46) à l'initialisation ;
    /// voix et bruitages : 100 dans le constructeur 0x408a6a). Le fichier
    /// système de l'original peut les changer (réglages : partie suivante).
    pub volume_musique: i32,
    pub volume_voix: i32,
    pub volume_son: i32,
    /// Script à lire à la place du `p_girl.scr` du dossier du jeu (script
    /// traduit produit par `outils/pg_texte.py reinjecter`) ; les archives
    /// restent lues dans le dossier du jeu.
    pub script: Option<PathBuf>,
    /// Caractères d'un octet à leur avance propre (police proportionnelle)
    /// au lieu de la cellule fixe de 11 pixels des demi-chasses de MS Gothic.
    pub latin_proportionnel: bool,
    /// Volume général (« Total » de l'écran VOLUME, FUN_004088a0), 0..100.
    pub volume_general: i32,
    /// Coupures (Mute) : général, musique, voix, bruitages.
    pub muets: [bool; 4],
    /// BOLD de l'écran OPTION (`+0x10`, 1 par défaut).
    pub gras: bool,
    /// Plein écran (SCREEN MODE) ; la plateforme l'applique.
    pub plein_ecran: bool,
    /// Dossier du correctif (traduction) : `p_girl.scr` (texte libre, police
    /// proportionnelle), `p_girl-40.scr` (coupé à 40, chasse fixe),
    /// `chaines.tsv`, `images/NNNN.png`. Jamais le dossier du jeu.
    pub correctif: Option<PathBuf>,
    /// Dossier des sauvegardes (différent sur chaque plateforme ; jamais le
    /// dossier du jeu). Sans lui, rien n'est écrit.
    pub sauvegardes: Option<PathBuf>,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages {
            delai_texte: 1,
            ombre: true,
            vitesse_effets: 1,
            auto: false,
            volume_musique: crate::musique::VOLUME_MUSIQUE_DEFAUT,
            volume_voix: crate::musique::VOLUME_SON_DEFAUT,
            volume_son: crate::musique::VOLUME_SON_DEFAUT,
            script: None,
            latin_proportionnel: false,
            volume_general: 100,
            muets: [false; 4],
            gras: true,
            plein_ecran: false,
            correctif: None,
            sauvegardes: None,
        }
    }
}

/// Commandes exécutées et non gérées, pour le journal et le mode sans fenêtre.
#[derive(Default, Debug)]
pub struct Journal {
    pub executees: BTreeMap<u8, u64>,
    pub non_gerees: BTreeMap<String, (u64, Vec<usize>)>,
    pub textes: u64,
    pub erreurs: Vec<String>,
    /// Lieux choisis sur les cartes : (numéro de carte, rang du lieu).
    pub lieux: std::collections::BTreeSet<(i32, i32)>,
    /// Plus grande abscisse atteinte par le texte (fin du dernier caractère).
    pub x_max_texte: i32,
    /// Élément de texte où cette abscisse a été atteinte.
    pub x_max_decalage: usize,
    /// Lignes coupées par mots par le moteur (texte qui dépassait le bord).
    pub coupures: u64,
    /// Pages qui débordaient de la fenêtre (4 lignes) : la suite est montrée
    /// après un clic. Nombre et premiers décalages.
    pub debordements: (u64, Vec<usize>),
}

impl Journal {
    fn non_geree(&mut self, quoi: String, decalage: usize) {
        let e = self.non_gerees.entry(quoi.clone()).or_default();
        if e.0 == 0 {
            eprintln!("[moteur] non géré : {quoi} à 0x{decalage:06x}");
        }
        e.0 += 1;
        if e.1.len() < 5 {
            e.1.push(decalage);
        }
    }
}

#[derive(Clone, Debug)]
enum Attente {
    /// Exécution du script (état 0).
    Rien,
    /// État 1 : clic, délai ou fin de voix (FUN_00411ac0, FUN_00415ce0).
    Clic { fin: Option<u32>, sautable: bool, voix: bool },
    /// État 2 : fin du son (op 0x12, a = 1).
    Son,
    /// Ajout du moteur réécrit : une ligne coupée par mots ne tient plus
    /// dans la page ; on attend un clic (sans couper la voix) avant de
    /// continuer sur une page vide.
    Suite,
    /// États 5-6 : choix.
    Choix(Box<ChoixActif>),
    /// État 3 : fondu de sortie de la musique (FUN_00402dd0 →
    /// FUN_004084c0), le script attend. `v` : volume courant, qui perd la
    /// durée de chaque image en ms ; `avant` : état à rétablir.
    FonduMusique { v: i32, avant: Box<Attente>, derniere: u32 },
}

/// Vidéo en cours (état 9, FUN_00401da0) : la boucle normale ne tourne pas.
struct VideoActive {
    video: crate::video::Video,
    debut: u32,
    /// `+0x1ad8` : un clic (gauche ou droit) l'arrête.
    sautable: bool,
}

#[derive(Clone, Debug)]
struct Zone {
    cible: i32,
    rect: (i32, i32, i32, i32),
}

#[derive(Clone, Debug)]
struct ChoixActif {
    zones: Vec<Zone>,
    /// Couches « normale » et « survolée » de la taille de l'écran (ARGB).
    normale: Surface,
    survol: Surface,
    /// Choix sur le texte : pour chaque mot-clé, pixels de ses lettres
    /// (indices dans la couche) qui passent au rouge quand il est survolé.
    lettres: Vec<Vec<u32>>,
    survole: Option<usize>,
    delai: i32,
    echeance: u32,
    cible_delai: i32,
    /// Le choix se dessine dans la couche du texte (genre 0) ou par-dessus
    /// l'écran (autres genres).
    sur_texte: bool,
    /// Décalage de la commande (journal, parcours exploratoire).
    decalage: usize,
    /// Numéro de carte quand le choix vient de l'op 0x19.
    carte: Option<i32>,
}

#[derive(Clone, Copy, Debug)]
enum FinChoix {
    Delai,
    Clic(usize),
}

/// Effet bloquant en cours (liste 0 du gestionnaire d'effets, FUN_0040d840).
#[derive(Clone, Debug)]
enum Effet {
    /// Fondu enchaîné (FUN_0040ccd0) de `avant` vers `apres`.
    Fondu { avant: Surface, apres: Surface, debut: u32, duree: u32 },
    /// Panoramique (effet 0x14, FUN_0040d530) : décalage de l'image de fond.
    Panoramique { debut: u32, duree: u32, de: (i32, i32), a: (i32, i32) },
    /// Secousse de l'écran (type 0x0b, op 0x15). `derniere` : heure de la
    /// dernière image d'effet (une par période de 16 ms).
    Secousse { s: Box<effets::Secousse>, derniere: u32 },
    /// Attente qu'aucun effet du type donné ne reste (type 0x13,
    /// FUN_0040d4f0, FUN_0040e710).
    AttenteType(i32),
    /// Page de vignettes d'un mode du titre en cours de dessin (types 0xe
    /// et 0xf, rappels FUN_00403dc0 et FUN_004040d0 ; `modes.rs`).
    Page(Box<modes::DessinPage>),
}

/// Emplacement de personnage (0x84 octets dans l'original, 3 emplacements).
#[derive(Clone, Debug)]
struct Perso {
    id: i32,
    sprite: i32,
    sprite_prec: i32,
    planche: i32,
    planche_prec: i32,
    teinte_corps: i32,
    teinte_planche: i32,
    visage: i32,
    f: i32,
    g: i32,
    h: i32,
    x: i32,
    y: i32,
    corps: Option<Rc<Surface>>,
    feuille: Option<Rc<Surface>>,
    desc: [i32; 9],
    yeux_x: i32,
    bouche_x: i32,
    bouche_y: i32,
    cligne_nb: i32,
    cligne_prochain: u32,
    cligne_intervalle: u32,
    cligne_image: usize,
    parle: bool,
    parle_compte: i32,
    bouche_prochain: u32,
    bouche_table: usize,
    bouche_image: usize,
}

impl Perso {
    fn libre() -> Perso {
        Perso {
            id: -1,
            sprite: -1,
            sprite_prec: -1,
            planche: -1,
            planche_prec: -1,
            teinte_corps: -1,
            teinte_planche: -1,
            visage: -1,
            f: 0,
            g: 0,
            h: 0,
            x: 0,
            y: 0,
            corps: None,
            feuille: None,
            desc: [0; 9],
            yeux_x: 0,
            bouche_x: 0,
            bouche_y: 0,
            cligne_nb: 0,
            cligne_prochain: 0,
            cligne_intervalle: 0,
            cligne_image: 0,
            parle: false,
            parle_compte: 0,
            bouche_prochain: 0,
            bouche_table: 0,
            bouche_image: 0,
        }
    }
}

/// État de la fenêtre de texte (structure à `+0x7184` de l'original).
#[derive(Clone, Debug)]
struct Texte {
    /// `+4` : fenêtre affichée.
    visible: bool,
    /// `+0xc` : page pleine ou validée, la prochaine ligne efface la page.
    page_pleine: bool,
    x: i32,
    y: i32,
    couleur: u32,
    mot_cle: bool,
    /// Rectangles des mots-clés de la page (x, y, l, h).
    mots_cles: Vec<(i32, i32, i32, i32)>,
    prochain: u32,
    /// Couche ARGB du texte (transparente hors des lettres).
    couche: Surface,
    /// Lettres des mots-clés de la page : rang du mot-clé + 1 là où une de
    /// ses lettres (sans l'ombre) a été dessinée, 0 ailleurs. Sert à
    /// recolorer le mot survolé lettre par lettre (`recolorer`).
    masque: Surface,
    /// Coupures par mots de l'élément de texte en cours (`mise_en_page`) et
    /// indice de cet élément.
    coupures: Vec<usize>,
    coupures_pc: Option<usize>,
    /// Lignes commencées dans la page, la page commence par un nom `【…】`,
    /// abscisse la plus à droite atteinte dans la page (captures, mesures).
    lignes: i32,
    nom: bool,
    x_max_page: i32,
}

/// Résultat de `Jeu::mesurer_texte`.
#[derive(Default, Debug)]
pub struct MesureTexte {
    pub lignes: usize,
    pub pages: usize,
    /// Lignes du script que la mise en page coupe en plusieurs.
    pub coupees: usize,
    /// Lignes qui dépassent encore le bord après coupure (mot trop long).
    pub au_dela: usize,
    pub x_max: i32,
    pub x_max_decalage: usize,
    /// Pages de plus de 4 lignes : (décalage dans le code, lignes).
    pub trop_longues: Vec<(usize, usize)>,
    /// Lignes qui dépassent le bord : (décalage de l'élément dans le code,
    /// rang de la commande qui précède, abscisse de fin).
    pub larges: Vec<(usize, u32, i32)>,
    /// Pages de 5 lignes (interligne resserré, voir `interligne_pour`).
    pub resserrees: usize,
    /// Options de choix plus larges que leur place (462 px depuis x = 125) :
    /// (décalage du choix, rang de commande, largeur).
    pub options_larges: Vec<(usize, u32, i32)>,
}

pub struct Jeu {
    pub dossier: PathBuf,
    script: Script,
    elements: Vec<Element>,
    index: HashMap<usize, usize>,
    dat: Archive,
    se: Archive,
    vc: Archive,
    cache: HashMap<i32, Rc<Surface>>,
    ordre_cache: Vec<i32>,
    police: Police,
    /// Police des caractères d'un octet (script traduit) ; à défaut, `police`.
    latine: Option<Police>,
    pub reglages: Reglages,
    pub journal: Journal,
    alea: Alea,

    // Machine (structure du script, FUN_0040fd00).
    pub(crate) pc: usize,
    pos_texte: usize,
    pub(crate) g: Vec<i32>,
    pub(crate) s: Vec<i32>,
    pub(crate) r: [i32; 10],
    /// Pile d'appels : rang de l'élément où reprendre (l'original empile un
    /// décalage en octets ; le rang d'élément se traduit en rang de
    /// commande dans les sauvegardes, voir `reprise.rs`).
    pub(crate) pile: Vec<usize>,
    pub(crate) lu: Vec<u8>,
    pub(crate) scenes_vues: Vec<u8>,
    pub(crate) galerie_vue: Vec<u8>,
    pub(crate) saut: i32,
    /// Saut de tout le texte, lu ou non (touche tenue ou réglage) : ajout du
    /// moteur réécrit, l'original ne saute que jusqu'à une branche non lue.
    pub saut_tout: bool,
    pub(crate) texte_instant: bool,
    pub(crate) regle_1af8: i32,
    /// `+0x1b18` : plage de variantes du dernier fond (0, 1 = B, 2 = A).
    pub(crate) plage_variante: i32,
    /// Boutons LOAD (−11), SAVE (−10) et TITLE (−12) de la barre de menus,
    /// rangés [−10, −11, −12] (op 0x09, FUN_00405410).
    pub(crate) boutons_menu: [i32; 3],
    voix_perso: i32,
    choix_auto: u32,
    /// Nombre de commandes avant chaque élément, et rang d'élément de chaque
    /// commande : traduction entre positions et rangs de commande.
    pub(crate) rang_cmd: Vec<u32>,
    pub(crate) elem_cmd: Vec<usize>,
    /// Empreintes FNV-1a de la suite des commandes (même valeur pour un
    /// script traduit) et du script entier.
    pub empreinte_commandes: u64,
    pub empreinte_script: u64,
    /// Dernier point de reprise (FUN_00412f60) : ce qu'écrit une sauvegarde.
    pub(crate) reprise: Option<crate::reprise::Reprise>,
    /// Nombre de points de reprise pris depuis l'ouverture (essais : repère
    /// le moment où le point de reprise change).
    pub generation_reprise: u64,
    /// Lignes rangées dans l'historique depuis l'ouverture, et ce nombre au
    /// dernier point de reprise (changement de script : les lignes rejouées
    /// après la reprise ne sont pas rangées deux fois).
    pub(crate) historique_total: u64,
    pub(crate) historique_reprise: u64,
    /// Historique du texte (LOG) : lignes du script affichées, la première
    /// d'une page étant marquée (pas de retrait).
    pub(crate) historique: std::collections::VecDeque<(bool, Vec<u8>)>,
    /// Bruitage joué en boucle (op 0x12, a = 3), -1 aucun.
    pub(crate) son_boucle: i32,
    /// Fond affiché : image (numéro après variante) ou couleur.
    pub(crate) fond_courant: (bool, i32),
    /// Interligne de la page en cours (23, resserré quand une page du
    /// script traduit dépasse 4 lignes, pour que tous ses mots-clés restent
    /// visibles et cliquables).
    interligne: i32,
    /// Menus système, sauvegardes, données globales (`systeme.rs`).
    pub systeme: Systeme,
    /// Choix automatique : (décalage du choix, nombre d'éléments) → rang.
    pub politique: Option<Box<dyn FnMut(usize, usize) -> usize>>,
    /// Nombre d'exécutions de chaque élément du script (couverture).
    pub couverture: Vec<u32>,
    /// Modes du titre (galerie, scènes, musique : `modes.rs`).
    mode: modes::Modes,
    /// En mode automatique, ouvrir quand même les modes du titre (essais) ;
    /// sinon `appel_sys 1` est journalisé et le script continue, comme les
    /// parcours exploratoires l'ont toujours mesuré.
    pub modes_en_auto: bool,

    // Affichage.
    attente: Attente,
    effet: Option<Effet>,
    ecran: Surface,
    image_fond: Rc<Surface>,
    fond_xy: (i32, i32),
    persos: Vec<Perso>,
    texte: Texte,
    interface: Option<Rc<Surface>>,
    pub fini: bool,
    sortie: Surface,
    /// Table des cartes lue dans le `P_GIRL.EXE` du joueur (carte : à écrire).
    pub cartes: Option<crate::exe::TableCartes>,

    // Musique (op 0x10) : morceau courant (`+0x1ae4`, -1 aucun) et drapeau
    // de répétition (`+0x1ae8`), gardés pour les sauvegardes.
    musique_index: i32,
    musique_drapeau: i32,
    // Effets non bloquants.
    liste1: effets::Liste1,
    /// Heure de la dernière image d'effets de la liste 1.
    horloge_liste1: Option<u32>,
    /// Fond animé (type 0x15, liste 0 mais non bloquant).
    fond_anime: Option<effets::FondAnime>,
    puce: Option<(effets::Puce, Rc<Surface>)>,
    /// La puce a dépassé sa durée : retirée après son dernier dessin.
    puce_fin: bool,
    /// Image 15 de `p_girl.dat` : flocons et trait de pluie (surface
    /// `+0x6988` du gestionnaire d'effets, chargée par FUN_0040cc40).
    img_effets: Option<Rc<Surface>>,
    /// `+0x1af4` et `[+0x1a98]+0x20` : dernier effet durable (0x15, 0x17,
    /// 0x18 ; -1 aucun) et son argument, pour les sauvegardes.
    pub effet_durable: (i32, i32),
    video: Option<VideoActive>,
}

fn tronc(v: i32) -> i32 {
    v
}

impl Jeu {
    pub fn ouvrir(dossier: &Path, mut police: Police, reglages: Reglages) -> Result<Jeu, String> {
        // Lettres posées dans la cellule comme avec MS Gothic, quelle que soit
        // la police japonaise du système (voir `Police::ligne_de_base_ms_gothic`).
        police.ligne_de_base_ms_gothic();
        let lire = |n: &str| -> Result<PathBuf, String> {
            // Les noms sont en minuscules dans l'installation ; on tolère la casse.
            let p = dossier.join(n);
            if p.exists() {
                return Ok(p);
            }
            let bas = n.to_lowercase();
            for e in std::fs::read_dir(dossier).map_err(|e| format!("{} : {e}", dossier.display()))?.flatten() {
                if e.file_name().to_string_lossy().to_lowercase() == bas {
                    return Ok(e.path());
                }
            }
            Err(format!("{n} introuvable dans {}", dossier.display()))
        };
        let chemin_scr = match &reglages.script {
            Some(p) => p.clone(),
            None => lire("p_girl.scr")?,
        };
        let octets = std::fs::read(&chemin_scr).map_err(|e| format!("{} : {e}", chemin_scr.display()))?;
        let script = Script::charger(octets).map_err(|e| e.to_string())?;
        let elements = script.parcourir();
        let index = elements.iter().enumerate().map(|(i, e)| (e.debut, i)).collect();
        let ouvrir = |n: &str| Archive::ouvrir(&lire(n)?).map_err(|e| e.to_string());
        let dat = ouvrir("p_girl.dat")?;
        let se = ouvrir("p_girl.se")?;
        let vc = ouvrir("p_girl.vc")?;
        let h = &script.entete;
        let g = h.init_g.clone();
        let s = h.init_s.clone();
        let nb_etiq = h.nb_etiquettes();
        let n64 = h.nb_table64().max(0) as usize;
        let ngal = h.nb_galerie().max(0) as usize;
        let mut jeu = Jeu {
            dossier: dossier.to_path_buf(),
            elements,
            index,
            dat,
            se,
            vc,
            cache: HashMap::new(),
            ordre_cache: Vec::new(),
            police,
            latine: None,
            reglages,
            journal: Journal::default(),
            alea: Alea(1),
            pc: 0,
            pos_texte: 0,
            g,
            s,
            r: [0; 10],
            pile: Vec::new(),
            lu: vec![0; nb_etiq],
            scenes_vues: vec![0; n64],
            galerie_vue: vec![0; ngal],
            saut: 0,
            saut_tout: false,
            texte_instant: false,
            regle_1af8: 0,
            plage_variante: 0,
            boutons_menu: [0; 3],
            voix_perso: -1,
            choix_auto: 0,
            politique: None,
            couverture: Vec::new(),
            mode: modes::Modes::default(),
            modes_en_auto: false,
            rang_cmd: Vec::new(),
            elem_cmd: Vec::new(),
            empreinte_commandes: 0,
            empreinte_script: 0,
            reprise: None,
            generation_reprise: 0,
            historique_total: 0,
            historique_reprise: 0,
            historique: Default::default(),
            son_boucle: -1,
            fond_courant: (false, 0),
            interligne: TEXTE_INTERLIGNE,
            systeme: Systeme::default(),
            attente: Attente::Rien,
            effet: None,
            ecran: Surface::new(LARGEUR, HAUTEUR, 0xff00_0000),
            image_fond: Rc::new(Surface::new(LARGEUR, HAUTEUR, 0xff00_0000)),
            fond_xy: (0, 0),
            persos: vec![Perso::libre(); 3],
            texte: Texte {
                visible: false,
                page_pleine: true,
                x: TEXTE_X0,
                y: TEXTE_Y0,
                couleur: 0xffffff,
                mot_cle: false,
                mots_cles: Vec::new(),
                prochain: 0,
                couche: Surface::new(LARGEUR, HAUTEUR, 0),
                masque: Surface::new(LARGEUR, HAUTEUR, 0),
                coupures: Vec::new(),
                coupures_pc: None,
                lignes: 0,
                nom: false,
                x_max_page: 0,
            },
            interface: None,
            fini: false,
            sortie: Surface::new(LARGEUR, HAUTEUR, 0xff00_0000),
            cartes: None,
            musique_index: -1,
            musique_drapeau: 0,
            liste1: effets::Liste1::default(),
            horloge_liste1: None,
            fond_anime: None,
            puce: None,
            puce_fin: false,
            img_effets: None,
            effet_durable: (-1, 0),
            video: None,
            script,
        };
        jeu.preparer_elements();
        jeu.pc = jeu.index_de(jeu.script.entete.debut_code).unwrap_or(0);
        // Au titre : LOAD actif, SAVE et TITLE inactifs (FUN_00401a20).
        jeu.boutons_menu = [0, 1, 0];
        // Planche d'interface : image 9 de p_girl.dat (FUN_00402c70 lit le
        // calendrier et les boutons dans la surface `+0xf0`).
        jeu.interface = jeu.charger_image(9);
        jeu.img_effets = jeu.charger_image(15);
        match lire("P_GIRL.EXE").and_then(|p| crate::exe::TableCartes::lire(&p)) {
            Ok(t) => jeu.cartes = Some(t),
            Err(e) => jeu.erreur(format!("table des cartes : {e}")),
        }
        Ok(jeu)
    }

    /// Police des caractères d'un octet (voir `police.rs`), alignée sur la
    /// ligne de base de la police des répliques.
    pub fn police_latine(&mut self, mut p: Police) {
        p.aligner_sur(&self.police);
        self.latine = Some(p);
    }

    /// Avance d'un caractère (1 ou 2 octets) dans la mise en page.
    fn avance_octets(&self, b: &[u8]) -> i32 {
        if b.len() == 2 {
            return self.police.avance(decoder_sjis(b)).clamp(0x14, 0x16);
        }
        if self.reglages.latin_proportionnel {
            self.latine.as_ref().unwrap_or(&self.police).avance(decoder_sjis(b))
        } else {
            AVANCE_SIMPLE
        }
    }

    /// Mise en page de tout le texte du script, sans l'exécuter (ordre du
    /// fichier ; une page se vide après une attente, un choix ou une voix à
    /// attente qui suit du texte, comme dans `outils/pg_texte.py`). Sert à
    /// comparer des polices et des modes sur un script traduit.
    pub fn mesurer_texte(&self) -> MesureTexte {
        use crate::mise_en_page::{BORD_DROIT, lignes};
        let mut m = MesureTexte::default();
        let (mut n, mut debut) = (0usize, 0usize);
        let fin_page = |m: &mut MesureTexte, n: &mut usize, debut: usize| {
            if *n > 0 {
                m.pages += 1;
                if *n == 5 {
                    m.resserrees += 1;
                }
                if *n > 4 {
                    m.trop_longues.push((debut, *n));
                }
            }
            *n = 0;
        };
        for e in &self.elements {
            match &e.elem {
                Elem::Texte { octets, .. } => {
                    if n == 0 {
                        debut = e.debut - self.script.entete.debut_code;
                    }
                    let x0 = if n == 0 { TEXTE_X0 } else { TEXTE_X0 + TEXTE_INTERLIGNE };
                    let (k, x) = lignes(octets, x0, TEXTE_X0 + TEXTE_INTERLIGNE, BORD_DROIT, &|b| self.avance_octets(b));
                    m.lignes += 1;
                    m.coupees += (k > 1) as usize;
                    if x > m.x_max {
                        m.x_max = x;
                        m.x_max_decalage = e.debut - self.script.entete.debut_code;
                    }
                    if x > BORD_DROIT {
                        m.au_dela += 1;
                        let i = self.index_de(e.debut).unwrap_or(0);
                        m.larges.push((e.debut - self.script.entete.debut_code, self.rang_cmd[i], x));
                    }
                    n += k;
                }
                Elem::Cmd(Cmd::Choix(ch)) => {
                    fin_page(&mut m, &mut n, debut);
                    for el in &ch.elements {
                        if let Some(t) = &el.texte {
                            let l = crate::mise_en_page::largeur(t, &|b| self.avance_octets(b));
                            if l > BORD_DROIT - 125 {
                                let i = self.index_de(e.debut).unwrap_or(0);
                                m.options_larges.push((e.debut - self.script.entete.debut_code, self.rang_cmd[i], l));
                            }
                        }
                    }
                }
                Elem::Cmd(Cmd::Attente { .. }) => fin_page(&mut m, &mut n, debut),
                Elem::Cmd(Cmd::Voix { a, .. }) if *a != 0 => fin_page(&mut m, &mut n, debut),
                _ => {}
            }
        }
        fin_page(&mut m, &mut n, debut);
        m
    }

    /// Le script chargé est-il en alphabet latin (traduction) ? Vrai quand
    /// ses lignes de texte ont plus de caractères d'un octet que de deux.
    pub fn script_latin(&self) -> bool {
        let (mut simples, mut doubles) = (0usize, 0usize);
        for e in &self.elements {
            if let Elem::Texte { octets, .. } = &e.elem {
                let mut i = 0;
                while i < octets.len() {
                    if crate::script::mbbtype(octets[i]) == 1 && i + 1 < octets.len() {
                        doubles += 1;
                        i += 2;
                    } else {
                        simples += 1;
                        i += 1;
                    }
                }
            }
        }
        simples > doubles
    }

    /// Erreur : affichée tout de suite et gardée pour le bilan.
    pub fn erreur(&mut self, m: String) {
        eprintln!("[moteur] erreur : {m}");
        self.journal.erreurs.push(m);
    }

    pub fn entete(&self) -> &crate::script::Entete {
        &self.script.entete
    }

    /// Registres r[0..9] (tests, journal).
    pub fn registres(&self) -> &[i32; 10] {
        &self.r
    }

    /// Variables g (tests, journal).
    pub fn variables_g(&self) -> &[i32] {
        &self.g
    }

    /// Profondeur de la pile d'appels.
    pub fn profondeur(&self) -> usize {
        self.pile.len()
    }

    /// Éléments du script dans l'ordre (parcours, couverture).
    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    /// Index d'un élément par son décalage absolu.
    pub fn index_absolu(&self, absolu: usize) -> Option<usize> {
        self.index_de(absolu)
    }

    /// Entrées de `table64` marquées vues (op 0x0c).
    pub fn scenes_vues(&self) -> usize {
        self.scenes_vues.iter().filter(|&&x| x != 0).count()
    }

    /// Décalage courant depuis le début du code.
    pub fn decalage(&self) -> usize {
        self.elements.get(self.pc).map(|e| e.debut).unwrap_or(self.script.entete.fin_code)
            - self.script.entete.debut_code
    }

    fn index_de(&self, absolu: usize) -> Option<usize> {
        self.index.get(&absolu).copied()
    }

    /// Générateur de `rand()` de la CRT Microsoft (FUN_0042aa6e), puis `% n`
    /// (FUN_00415b20).
    fn alea(&mut self, n: i32) -> i32 {
        self.alea.tirer(n)
    }

    pub fn charger_image(&mut self, n: i32) -> Option<Rc<Surface>> {
        if let Some(s) = self.cache.get(&n) {
            return Some(s.clone());
        }
        if n < 0 {
            return None;
        }
        // Surcharge : `images/NNNN.png` du correctif passe avant l'archive
        // (images de texte refaites pour une traduction).
        let surcharge = self.reglages.correctif.as_ref().map(|d| d.join("images").join(format!("{n:04}.png")));
        let lu = match surcharge.filter(|p| p.exists()) {
            Some(p) => std::fs::read(&p).map_err(|e| format!("{} : {e}", p.display())),
            None => self.dat.lire(n as usize).map_err(|e| e.to_string()),
        };
        let octets = match lu {
            Ok(o) => o,
            Err(e) => {
                self.erreur(e);
                return None;
            }
        };
        match image::decoder(&octets) {
            Ok(s) => {
                let s = Rc::new(s);
                self.cache.insert(n, s.clone());
                self.ordre_cache.push(n);
                if self.ordre_cache.len() > 48 {
                    let vieux = self.ordre_cache.remove(0);
                    if vieux != 9 {
                        self.cache.remove(&vieux);
                    }
                }
                Some(s)
            }
            Err(e) => {
                self.erreur(format!("image {n} : {e}"));
                None
            }
        }
    }

    // ----- Valeurs et variables (FUN_00412ba0, FUN_00412ab0) -----

    fn val(&self, v: Val) -> i32 {
        match v {
            Val::Imm(x) | Val::Imm25(x) => x,
            Val::Cg(x) | Val::Op(x) => x as i32,
            Val::G(i) => self.g.get(i as usize).copied().unwrap_or(0),
            Val::S(i) => self.s.get(i as usize).copied().unwrap_or(0),
            Val::R(i) => self.r.get(i as usize).copied().unwrap_or(0),
        }
    }

    fn ecrire(&mut self, v: Val, x: i32) {
        match v {
            Val::G(i) => {
                if let Some(c) = self.g.get_mut(i as usize) {
                    *c = x
                }
            }
            Val::S(i) => {
                if let Some(c) = self.s.get_mut(i as usize) {
                    *c = x
                }
            }
            Val::R(i) => {
                if let Some(c) = self.r.get_mut(i as usize) {
                    *c = x
                }
            }
            _ => {}
        }
    }

    /// Saut à l'étiquette n (FUN_00411a20) ; `marquer` : la marque comme lue
    /// (FUN_004130d0), ce que font les choix.
    fn sauter(&mut self, n: i32, marquer: bool) {
        let h = &self.script.entete;
        let absolu = if n < 0 || n as usize >= h.etiquettes.len() {
            h.debut_code
        } else {
            h.debut_code + h.etiquettes[n as usize].0 as usize
        };
        let suivi = n >= 0 && (n as usize) < h.etiquettes.len() && h.etiquettes[n as usize].1 != 0;
        self.aller_a(absolu);
        if marquer && suivi && (n as usize) < self.lu.len() {
            if self.lu[n as usize] == 0 && self.saut != 0 {
                self.saut = 0;
            }
            self.lu[n as usize] = 1;
        }
    }

    fn aller_a(&mut self, absolu: usize) {
        match self.index_de(absolu) {
            Some(i) => self.pc = i,
            None => {
                self.erreur(format!("saut hors d'un début d'élément : 0x{absolu:x}"));
                self.pc = self.elements.len();
            }
        }
        self.pos_texte = 0;
    }

    /// Point de reprise (FUN_00412f60) : copie de l'état qu'une sauvegarde
    /// enregistrera ; le jeu chargé reprend à cet endroit. Jamais sur une
    /// page de suite (ajout du moteur réécrit : la reprise tomberait au
    /// milieu d'une ligne du script).
    fn point_de_reprise(&mut self) {
        if matches!(self.attente, Attente::Suite) || self.pos_texte != 0 {
            return;
        }
        self.reprise = Some(self.instantane());
        self.generation_reprise += 1;
        self.historique_reprise = self.historique_total;
    }

    /// Éléments du script, index des décalages, couverture, rangs des
    /// commandes et empreintes (sauvegardes, voir reprise.rs).
    fn preparer_elements(&mut self) {
        self.elements = self.script.parcourir();
        self.index = self.elements.iter().enumerate().map(|(i, e)| (e.debut, i)).collect();
        self.couverture = vec![0; self.elements.len()];
        self.rang_cmd.clear();
        self.elem_cmd.clear();
        let mut h_cmd = crate::exe::Fnv::new();
        for (i, e) in self.elements.iter().enumerate() {
            self.rang_cmd.push(self.elem_cmd.len() as u32);
            if matches!(e.elem, Elem::Cmd(_)) {
                self.elem_cmd.push(i);
                h_cmd.ajouter(&self.script.octets[e.debut..e.fin]);
            }
        }
        self.empreinte_commandes = h_cmd.fin();
        self.empreinte_script = crate::exe::fnv1a64(&self.script.octets);
        self.texte.coupures_pc = None;
        self.texte.coupures.clear();
    }

    /// Tables de rangs de commande du script chargé.
    pub fn rangs(&self) -> crate::reprise::Rangs<'_> {
        crate::reprise::Rangs { rang_cmd: &self.rang_cmd, elem_cmd: &self.elem_cmd, nb_elements: self.elements.len() }
    }

    /// Dernier point de reprise, s'il y en a un (rien à l'écran titre).
    pub fn reprise(&self) -> Option<&crate::reprise::Reprise> {
        self.reprise.as_ref()
    }

    /// Point de reprise écrit en texte (corps d'un emplacement de
    /// sauvegarde), avec les empreintes du script.
    pub fn ecrire_reprise(&self, r: &crate::reprise::Reprise) -> String {
        let mut t = String::new();
        t.push_str(&format!("empreinte-commandes {:016x}\n", self.empreinte_commandes));
        t.push_str(&format!("empreinte-script {:016x}\n", self.empreinte_script));
        let dc = self.script.entete.debut_code;
        let oct = |e: usize| self.elements.get(e).map(|x| x.debut - dc).unwrap_or(self.script.entete.fin_code - dc);
        crate::reprise::ecrire(r, &self.rangs(), &oct, &mut t);
        t
    }

    /// Relit un point de reprise écrit par `ecrire_reprise`, pour ce script
    /// ou un autre de mêmes commandes (traduction). Un script dont les
    /// commandes diffèrent (autre version du correctif) est accepté par les
    /// ancres si elles tombent dans le script, avec `autre_script` (le
    /// joueur en est averti, relecture R8).
    pub fn lire_reprise(&self, texte: &str) -> Result<crate::reprise::Lecture, crate::reprise::Erreur> {
        use crate::reprise::{Erreur, champs};
        let mut cmd = None;
        let mut scr = None;
        for (k, v) in champs(texte) {
            match k {
                "empreinte-commandes" => cmd = u64::from_str_radix(v.trim(), 16).ok(),
                "empreinte-script" => scr = u64::from_str_radix(v.trim(), 16).ok(),
                _ => {}
            }
        }
        let Some(cmd) = cmd else {
            return Err(Erreur::new("empreinte des commandes absente ou illisible", "the save file is incomplete (script fingerprint missing)"));
        };
        let autre_script = cmd != self.empreinte_commandes;
        let meme = !autre_script && scr == Some(self.empreinte_script);
        let dc = self.script.entete.debut_code;
        let elem = |o: usize| self.index_de(dc + o);
        let bornes = crate::reprise::Bornes { nb_g: self.g.len(), sons: self.se.len(), musiques: self.script.entete.midi.len() };
        let (reprise, inexactes) = crate::reprise::lire(texte, &self.rangs(), meme, &elem, &bornes)?;
        Ok(crate::reprise::Lecture { reprise, inexactes, autre_script })
    }

    /// État courant sous forme de point de reprise (essais : après un
    /// chargement, il doit être égal au point chargé).
    pub fn etat_courant(&self) -> crate::reprise::Reprise {
        self.instantane()
    }

    /// Copie de l'état au point courant (voir `reprise.rs`).
    pub(crate) fn instantane(&self) -> crate::reprise::Reprise {
        let mut persos = [[-1i32; 7]; 3];
        for (k, p) in self.persos.iter().enumerate().take(3) {
            persos[k] = [p.id, p.sprite, p.planche, p.visage, p.f, p.g, p.h];
        }
        crate::reprise::Reprise {
            elem: self.pc,
            g: self.g.clone(),
            r: self.r,
            pile: self.pile.clone(),
            fond: self.fond_courant,
            fond_xy: self.fond_xy,
            persos,
            musique: (self.musique_index, self.musique_drapeau),
            son_boucle: self.son_boucle,
            effet_durable: self.effet_durable,
            plage_variante: self.plage_variante,
            regle_1af8: self.regle_1af8,
            texte_instant: self.texte_instant,
            boutons_menu: self.boutons_menu,
        }
    }

    /// Remet le jeu dans l'état d'un point de reprise (chargement d'une
    /// partie, FUN_004064f0) : remise à zéro de l'affichage et des sons
    /// (FUN_00404f40(0)), fond et personnages redessinés sans transition,
    /// musique et bruitage en boucle relancés, puis exécution au point de
    /// reprise.
    pub fn restaurer(&mut self, rep: &crate::reprise::Reprise, maintenant: u32, audio: &mut dyn Audio) {
        self.reinitialiser_affichage(audio);
        self.mode = modes::Modes::default();
        self.g = rep.g.clone();
        self.r = rep.r;
        self.pile = rep.pile.clone();
        self.regle_1af8 = rep.regle_1af8;
        self.texte_instant = rep.texte_instant;
        self.boutons_menu = rep.boutons_menu;
        // Fond.
        let (est_image, n) = rep.fond;
        self.fond_courant = rep.fond;
        self.image_fond = if est_image {
            self.charger_image(n).unwrap_or_else(|| Rc::new(Surface::new(LARGEUR, HAUTEUR, 0xff00_0000)))
        } else {
            Rc::new(Surface::new(LARGEUR, HAUTEUR, 0xff00_0000 | colorref(n as u32)))
        };
        self.fond_xy = rep.fond_xy;
        self.plage_variante = rep.plage_variante;
        self.ecran = Surface::new(LARGEUR, HAUTEUR, 0xff00_0000);
        self.dessiner_fond(rep.fond_xy);
        // Personnages (vtable +8 avec a = 0 : affichage immédiat).
        for (k, p) in rep.persos.iter().enumerate() {
            let [id, sprite, planche, visage, f, g, h] = *p;
            if id >= 0 {
                self.perso_montrer_a(Some(k), id, sprite, planche, visage, f, g, h, 0);
            }
        }
        self.redessiner_sur_place();
        // Effet durable (`+0x1af4`).
        match rep.effet_durable {
            (0x15, n) => self.fond_anime = Some(effets::FondAnime::new(n, self.image_fond.l)),
            (0x17, b) => self.liste1.neige(1, b, maintenant, effets::PERIODE_IMAGE, &mut self.alea),
            (0x18, a) => self.liste1.pluie(a),
            _ => {}
        }
        self.effet_durable = rep.effet_durable;
        // Musique et bruitage en boucle.
        let (idx, drapeau) = rep.musique;
        if idx >= 0 {
            self.musique(idx, drapeau, maintenant, 0, audio);
        }
        self.musique_index = idx;
        self.musique_drapeau = drapeau;
        if rep.son_boucle >= 0
            && let Some(pcm) = self.son(rep.son_boucle)
        {
            audio.jouer(Canal::Son, &pcm, true);
        }
        self.son_boucle = rep.son_boucle;
        self.pc = rep.elem.min(self.elements.len());
        self.pos_texte = 0;
        self.reprise = Some(rep.clone());
        self.historique_reprise = self.historique_total;
    }

    /// FUN_00404f40(0) : effets arrêtés, sons et musique coupés, fenêtre de
    /// texte cachée, page vide, saut arrêté, personnages retirés.
    pub(crate) fn reinitialiser_affichage(&mut self, audio: &mut dyn Audio) {
        audio.musique_arreter();
        audio.arreter(Canal::Voix);
        audio.arreter(Canal::Son);
        audio.musique_volume(self.cb_musique(self.reglages.volume_musique));
        self.effet = None;
        self.fond_anime = None;
        self.liste1 = effets::Liste1::default();
        self.horloge_liste1 = None;
        self.puce = None;
        self.puce_fin = false;
        self.effet_durable = (-1, 0);
        self.video = None;
        self.attente = Attente::Rien;
        self.saut = 0;
        self.vider_persos();
        self.nouvelle_page();
        self.texte.visible = false;
        self.texte.page_pleine = true;
        self.texte.coupures_pc = None;
        self.texte.coupures.clear();
        self.musique_index = -1;
        self.musique_drapeau = 0;
        self.son_boucle = -1;
        self.pos_texte = 0;
    }

    /// Fond et personnages redessinés sans transition.
    fn redessiner_sur_place(&mut self) {
        self.redessiner(0, 0);
    }

    /// Retour à l'écran titre (TITLE de la barre de menus, FUN_00401a20) :
    /// remise à zéro (FUN_00404f40(0)), pointeur au début du code + champ
    /// 0x74, r[0] = 0, LOAD actif, TITLE inactif.
    pub fn retour_titre(&mut self, audio: &mut dyn Audio) {
        self.reinitialiser_affichage(audio);
        self.mode = modes::Modes::default();
        self.ecran = Surface::new(LARGEUR, HAUTEUR, 0xff00_0000);
        self.image_fond = Rc::new(Surface::new(LARGEUR, HAUTEUR, 0xff00_0000));
        self.fond_courant = (false, 0);
        self.pile.clear();
        self.r[0] = 0;
        self.g = self.script.entete.init_g.clone();
        self.boutons_menu = [0, 1, 0];
        let h = &self.script.entete;
        let cible = h.debut_code + h.champ(0x74).max(0) as usize;
        self.aller_a(cible);
        self.reprise = None;
        self.fini = false;
        // L'original vide le LOG au retour au titre (relecture R6).
        self.historique.clear();
    }

    // ----- Boucle par image (FUN_00401c30) -----

    /// Fait avancer le jeu d'une image. `maintenant` en millisecondes.
    pub fn avancer(&mut self, maintenant: u32, entree: &Entree, audio: &mut dyn Audio) {
        if self.fini {
            return;
        }
        // Menus système d'abord : un menu ouvert met le jeu en pause, et
        // son horloge avec lui.
        let r = self.entree_systeme(maintenant, entree, audio);
        let (maintenant, pause) = self.horloge_jeu(maintenant);
        let Some(e) = r else { return };
        if pause {
            return;
        }
        let entree = &e;
        if self.video.is_some() {
            self.avancer_video(maintenant, entree, audio);
            return;
        }
        if self.mode.vue.is_some() {
            // État 8 (FUN_00401e00) : image de la galerie en plein écran.
            self.avancer_vue(maintenant, entree);
            return;
        }
        // Liste 0 (FUN_0040cb40(0)) : effet bloquant, puis le fond animé,
        // non bloquant.
        let mut bloque = false;
        if self.effet.is_some() {
            self.avancer_effet(maintenant);
            bloque = self.effet.is_some();
        }
        if let Some(f) = &mut self.fond_anime
            && let Some((dx, dy)) = f.avancer(maintenant)
        {
            let src = self.image_fond.clone();
            self.ecran.copier(0, 0, &src, dx, dy, LARGEUR, HAUTEUR);
        }
        if !bloque {
            self.animer_persos(maintenant, audio);
            self.avancer_attente(maintenant, entree, audio);
        }
        // Liste 1 (FUN_0040cb40(1)) et puce (FUN_0040d680) : une image
        // d'effets par période de 16 ms au moins (FUN_0040f720).
        let ms = match self.horloge_liste1 {
            Some(h) => maintenant.wrapping_sub(h),
            None => effets::PERIODE_IMAGE,
        };
        if ms >= effets::PERIODE_IMAGE {
            self.horloge_liste1 = Some(maintenant);
            if !self.liste1.vide() {
                self.liste1.image(maintenant, ms, &mut self.alea);
            }
        }
        if self.puce_fin {
            // Dessinée une dernière fois à l'image précédente (FUN_0040d680
            // puis FUN_0040d820).
            self.puce = None;
            self.puce_fin = false;
        } else if let Some((p, _)) = &mut self.puce {
            let (k, fin) = p.avancer(maintenant);
            p.image = k;
            self.puce_fin = fin;
        }
    }

    /// États d'attente de FUN_00401c30 (switch sur `+0x34`).
    fn avancer_attente(&mut self, maintenant: u32, entree: &Entree, audio: &mut dyn Audio) {
        let clic = entree.clic || self.reglages.auto;
        match self.attente.clone() {
            Attente::Rien => self.executer(maintenant, audio),
            Attente::Clic { fin, sautable, voix } => {
                let termine = if self.saut != 0 || self.saut_tout {
                    true
                } else if voix {
                    !audio.en_cours(Canal::Voix)
                } else {
                    let delai = matches!(fin, Some(t) if t < maintenant);
                    if delai || (sautable && clic && (fin.is_none() || !self.reglages.auto)) {
                        if !delai {
                            audio.arreter(Canal::Voix);
                        }
                        true
                    } else {
                        // Mode automatique : un délai s'écoule sans attendre.
                        self.reglages.auto && fin.is_some()
                    }
                };
                if termine {
                    // FUN_00411600 : retour à l'exécution, la page sera effacée.
                    self.attente = Attente::Rien;
                    self.texte.page_pleine = true;
                }
            }
            Attente::Son => {
                if !audio.en_cours(Canal::Son) || self.reglages.auto {
                    self.attente = Attente::Rien;
                }
            }
            Attente::Suite => {
                if clic || self.saut != 0 || self.saut_tout {
                    self.attente = Attente::Rien;
                    self.texte.page_pleine = true;
                }
            }
            Attente::Choix(mut c) => match self.gerer_choix(&mut c, maintenant, entree) {
                Some(r) => self.resoudre_choix(c, r, audio),
                None => self.attente = Attente::Choix(c),
            },
            Attente::FonduMusique { v, avant, derniere } => {
                // FUN_004084c0 : le volume perd la durée de l'image (ms) ;
                // fin quand SetVolume refuse la valeur, sous -3500 ou quand
                // la musique s'est arrêtée. Une étape par 16 ms au moins,
                // quelle que soit la fréquence de l'écran.
                let ms = maintenant.wrapping_sub(derniere);
                if ms < effets::PERIODE_IMAGE {
                    return;
                }
                let derniere = maintenant;
                let v = v - ms.min(1000) as i32;
                let cb = self.cb_musique(v);
                let accepte = crate::musique::volume_accepte(cb);
                if accepte {
                    audio.musique_volume(cb);
                }
                if accepte && v > -3501 && audio.musique_en_cours() {
                    self.attente = Attente::FonduMusique { v, avant, derniere };
                } else {
                    audio.musique_arreter();
                    audio.musique_volume(self.cb_musique(self.reglages.volume_musique));
                    self.attente = *avant;
                }
            }
        }
    }

    /// État 9 (FUN_00401da0) : fin de la vidéo à la fin du média ou, si
    /// `+0x1ad8` est mis, au clic ; l'état précédent est rétabli. Rien
    /// n'arrête la musique. En mode automatique, la vidéo s'arrête aussitôt.
    fn avancer_video(&mut self, maintenant: u32, entree: &Entree, audio: &mut dyn Audio) {
        let Some(v) = &mut self.video else { return };
        let t = maintenant.wrapping_sub(v.debut);
        // Clic gauche ou droit (l'original accepte les deux).
        let fin = self.reglages.auto || (v.sautable && (entree.clic || entree.clic_droit)) || v.video.finie(t);
        if fin {
            audio.arreter(Canal::Video);
            self.video = None;
        } else {
            v.video.avancer(t);
        }
    }

    // ----- Interpréteur (FUN_00411030) -----

    fn executer(&mut self, maintenant: u32, audio: &mut dyn Audio) {
        let mut garde = 0u32;
        while self.pc < self.elements.len() {
            garde += 1;
            if garde > 200_000 {
                self.erreur(format!("boucle sans fin à 0x{:06x}", self.decalage()));
                self.fini = true;
                return;
            }
            if self.pos_texte == 0 {
                self.couverture[self.pc] = self.couverture[self.pc].saturating_add(1);
            }
            let rendre = match self.elements[self.pc].elem.clone() {
                Elem::Ignore(c) => {
                    // L'interpréteur d'origine saute ces octets (FUN_00411030).
                    let off = self.decalage();
                    self.journal.non_geree(format!("octet ignoré 0x{c:02x}"), off);
                    self.pc += 1;
                    false
                }
                Elem::Erreur(op) => {
                    let off = self.decalage();
                    self.erreur(format!("commande 0x{op:02x} illisible à 0x{off:06x}"));
                    self.pc += 1;
                    false
                }
                Elem::Texte { octets, nul } => self.texte_pas(&octets, nul, maintenant),
                Elem::Cmd(c) => {
                    let off = self.decalage();
                    self.pc += 1;
                    *self.journal.executees.entry(c.op()).or_default() += 1;
                    self.commande(c, off, maintenant, audio)
                }
            };
            if rendre || !matches!(self.attente, Attente::Rien) || self.effet.is_some() || self.fini {
                return;
            }
        }
        if self.pc >= self.elements.len() {
            self.fini = true;
        }
    }

    /// Un caractère du texte (FUN_004126d0 puis FUN_004031e0). Rend vrai
    /// quand l'interpréteur doit rendre la main pour cette image.
    fn texte_pas(&mut self, octets: &[u8], nul: bool, maintenant: u32) -> bool {
        if self.texte.page_pleine {
            // Nouvelle page (vtable +0x20 = FUN_004036b0) et point de reprise.
            let suite = self.pos_texte != 0;
            self.nouvelle_page();
            self.interligne = if suite { TEXTE_INTERLIGNE } else { self.interligne_page() };
            self.point_de_reprise();
        }
        let p = self.pos_texte;
        if p >= octets.len() {
            return self.fin_texte(nul);
        }
        if self.texte.coupures_pc != Some(self.pc) {
            // Début de l'élément : coupures par mots s'il dépasse le bord
            // (ajout du moteur réécrit, l'original ne coupe pas).
            let x_suite = TEXTE_X0 + TEXTE_INTERLIGNE;
            let reste = &octets[p..];
            let c = crate::mise_en_page::coupures(
                reste,
                self.texte.x,
                x_suite,
                crate::mise_en_page::BORD_DROIT,
                &|b| self.avance_octets(b),
            );
            self.journal.coupures += c.len() as u64;
            self.texte.coupures = c.into_iter().map(|k| k + p).collect();
            self.texte.coupures_pc = Some(self.pc);
            if p == 0 {
                if self.texte.lignes == 0 && octets.starts_with(b"\x81\x79") {
                    self.texte.nom = true;
                }
                // Historique (LOG) : toutes les lignes, y compris celles sans
                // caractère double (l'original, FUN_00411860, ne range que
                // celles qui en ont un).
                self.historique.push_back((self.texte.lignes == 0, octets.to_vec()));
                self.historique_total += 1;
                while self.historique.len() > HISTORIQUE_MAX {
                    self.historique.pop_front();
                }
                self.texte.lignes += 1;
            }
        }
        let c = octets[p];
        let simple = crate::script::mbbtype(c) == 0;
        if simple && self.texte.coupures.contains(&p) {
            // Coupure par mots : l'espace n'est pas dessinée.
            self.pos_texte += 1;
            self.texte.x = TEXTE_X0 + TEXTE_INTERLIGNE;
            self.texte.y += self.interligne;
            self.texte.lignes += 1;
            if self.texte.y >= TEXTE_Y0 + TEXTE_HAUT_MAX {
                let off = self.decalage();
                let d = &mut self.journal.debordements;
                d.0 += 1;
                if d.1.len() < 20 {
                    d.1.push(off);
                }
                self.attente = Attente::Suite;
                self.texte.page_pleine = true;
                return true;
            }
            return false;
        }
        let delai = self.delai_texte();
        let (b, n) = if simple && c == b'$' && p + 1 < octets.len() { (octets[p + 1], 2) } else { (c, 1) };
        let marque = simple && (b == b'<' || b == b'>');
        if !marque && delai != 0 && maintenant < self.texte.prochain {
            // Même délai pour tous les caractères, d'un ou deux octets (l'original
            // n'attend que sur les doubles : un texte latin s'y afficherait d'un
            // coup et le réglage de vitesse serait sans effet).
            return true;
        }
        if simple {
            if b == b'<' {
                self.texte.mot_cle = true;
                self.texte.couleur = COULEUR_MOT_CLE;
                self.texte.mots_cles.push((self.texte.x, self.texte.y, 0, self.interligne));
            } else if b == b'>' {
                self.texte.mot_cle = false;
                self.texte.couleur = 0xffffff;
            } else {
                // Caractère d'un octet (FUN_00415e00). L'original avance de la
                // largeur mesurée par GDI (MS Gothic, chasse fixe : une
                // demi-largeur). Mode cellule : avance fixe de 11 pixels
                // (valeur choisie, voir AVANCE_SIMPLE) ; mode proportionnel :
                // avance propre de la police.
                let ch = decoder_sjis(&octets[p..p + 1]);
                let adv = self.dessiner_simple(ch);
                self.avancer_curseur(adv);
            }
            self.pos_texte += n;
        } else {
            let fin = (p + 2).min(octets.len());
            let ch = decoder_sjis(&octets[p..fin]);
            let adv = self.dessiner_car(ch).clamp(0x14, 0x16);
            self.avancer_curseur(adv);
            self.pos_texte = fin;
        }
        let rendre = !marque && delai != 0;
        if !marque {
            self.texte.prochain = maintenant + delai * 16;
        }
        if self.pos_texte >= octets.len() {
            self.journal.textes += 1;
            return self.fin_texte(nul) || rendre;
        }
        rendre
    }

    /// Avance le curseur du texte après un caractère et étend le rectangle
    /// du mot-clé en cours. L'original (0x40350d) ne l'étend que sur un
    /// caractère double : un mot-clé en ASCII n'y serait pas cliquable.
    fn avancer_curseur(&mut self, adv: i32) {
        self.texte.x += adv;
        self.texte.x_max_page = self.texte.x_max_page.max(self.texte.x);
        if self.texte.x > self.journal.x_max_texte {
            self.journal.x_max_texte = self.texte.x;
            self.journal.x_max_decalage = self.decalage();
        }
        if self.texte.mot_cle
            && let Some(k) = self.texte.mots_cles.last_mut()
        {
            k.2 = self.texte.x - k.0;
        }
    }

    /// Lignes affichées par la page qui commence à l'élément courant, dans
    /// l'ordre du fichier, jusqu'à la commande qui la termine (attente,
    /// choix, voix à attente) ou un saut.
    fn lignes_page_a_venir(&self) -> usize {
        use crate::mise_en_page::{BORD_DROIT, lignes};
        let mut n = 0;
        for e in &self.elements[self.pc.min(self.elements.len())..] {
            match &e.elem {
                Elem::Texte { octets, .. } => {
                    let x0 = if n == 0 { TEXTE_X0 } else { TEXTE_X0 + TEXTE_INTERLIGNE };
                    n += lignes(octets, x0, TEXTE_X0 + TEXTE_INTERLIGNE, BORD_DROIT, &|b| self.avance_octets(b)).0;
                }
                Elem::Cmd(c) if fin_de_page(c) => break,
                _ => {}
            }
        }
        n
    }

    /// Interligne de la page à venir : 23 jusqu'à 4 lignes ; une page de
    /// 5 lignes (script traduit) est resserrée à 18 pixels plutôt que coupée
    /// en deux, pour que ses mots-clés restent tous à l'écran.
    fn interligne_page(&self) -> i32 {
        interligne_pour(self.lignes_page_a_venir())
    }

    fn delai_texte(&self) -> u32 {
        if self.texte_instant || self.reglages.auto || self.saut != 0 || self.saut_tout { 0 } else { self.reglages.delai_texte }
    }

    /// Fin d'un élément de texte : un 00 termine la ligne (FUN_00411670).
    fn fin_texte(&mut self, nul: bool) -> bool {
        self.pc += 1;
        self.pos_texte = 0;
        self.texte.coupures_pc = None;
        self.texte.coupures.clear();
        if !nul {
            return false;
        }
        self.texte.x = TEXTE_X0 + TEXTE_INTERLIGNE;
        self.texte.y += self.interligne;
        if self.texte.y >= TEXTE_Y0 + TEXTE_HAUT_MAX {
            self.texte.page_pleine = true;
        }
        true
    }

    fn nouvelle_page(&mut self) {
        let t = &mut self.texte;
        t.page_pleine = false;
        t.visible = true;
        t.x = TEXTE_X0;
        t.y = TEXTE_Y0;
        t.mots_cles.clear();
        t.mot_cle = false;
        t.couleur = 0xffffff;
        t.lignes = 0;
        t.nom = false;
        t.x_max_page = 0;
        let (x, y, w, h) = FENETRE;
        t.couche.remplir(x, y, w, h, 0);
        t.masque.remplir(x, y, w, h, 0);
    }

    /// Caractère d'un octet : police latine s'il y en a une ; cellule fixe
    /// de 11 pixels, ou avance propre en mode proportionnel. Rend l'avance.
    fn dessiner_simple(&mut self, c: char) -> i32 {
        let (x, y, coul) = (self.texte.x, self.texte.y, colorref(self.texte.couleur));
        let marque = self.marque_mot_cle();
        let p = self.latine.as_ref().unwrap_or(&self.police);
        let t = &mut self.texte;
        if self.reglages.latin_proportionnel {
            if self.reglages.ombre {
                p.dessiner(&mut t.couche, x + 1, y + 1, c, 0x000000);
            }
            if let Some(m) = marque {
                p.dessiner(&mut t.masque, x, y, c, m);
            }
            p.dessiner(&mut t.couche, x, y, c, coul)
        } else {
            if self.reglages.ombre {
                p.dessiner_cellule(&mut t.couche, x + 1, y + 1, c, 0x000000, AVANCE_SIMPLE);
            }
            if let Some(m) = marque {
                p.dessiner_cellule(&mut t.masque, x, y, c, m, AVANCE_SIMPLE);
            }
            p.dessiner_cellule(&mut t.couche, x, y, c, coul, AVANCE_SIMPLE)
        }
    }

    fn dessiner_car(&mut self, c: char) -> i32 {
        let (x, y, coul) = (self.texte.x, self.texte.y, colorref(self.texte.couleur));
        if self.reglages.ombre {
            self.police.dessiner(&mut self.texte.couche, x + 1, y + 1, c, 0x000000);
        }
        if let Some(m) = self.marque_mot_cle() {
            self.police.dessiner(&mut self.texte.masque, x, y, c, m);
        }
        self.police.dessiner(&mut self.texte.couche, x, y, c, coul)
    }

    /// Valeur du masque pour la lettre en cours : rang du mot-clé ouvert + 1.
    fn marque_mot_cle(&self) -> Option<u32> {
        (self.texte.mot_cle && !self.texte.mots_cles.is_empty()).then_some(self.texte.mots_cles.len() as u32)
    }

    /// Exécute une commande ; rend vrai si le gestionnaire d'origine rend 1
    /// (fin du travail de l'interpréteur pour cette image).
    fn commande(&mut self, c: Cmd, off: usize, maintenant: u32, audio: &mut dyn Audio) -> bool {
        match c {
            Cmd::ReinitPartie => {
                // FUN_004038c0 : avant tout, s[1] = rang de complétion
                // (FUN_00405390), s[2] = % d'images vues (FUN_00411970),
                // s[3] = % de scènes vues (FUN_004119c0). L'écran titre lit
                // s[1] pour proposer ses entrées bonus.
                let pc_images = pourcentage_images(&self.galerie_vue);
                let fins = self.s.iter().skip(5).take(13).filter(|&&x| x != 0).count();
                let rang = rang_completion(pc_images, fins);
                let pc_scenes = pourcentage_scenes(&self.scenes_vues);
                for (i, v) in [(1, rang), (2, pc_images), (3, pc_scenes)] {
                    if let Some(c) = self.s.get_mut(i) {
                        *c = v;
                    }
                }
                // FUN_00411390 : g aux valeurs initiales ;
                // FUN_00412600 vide la pile d'appels.
                self.g = self.script.entete.init_g.clone();
                self.pile.clear();
                // FUN_00412600 remet aussi r[0] (mode des choix) à zéro.
                self.r[0] = 0;
                self.plage_variante = 0;
                false
            }
            Cmd::AppelSys(v) => {
                let n = self.val(v);
                if n != 0 && !self.appel_systeme(n) {
                    self.journal.non_geree(format!("appel_sys {n} (r[0] = {})", self.r[0]), off);
                }
                true
            }
            Cmd::Aller(v) => {
                let n = self.val(v);
                self.sauter(n, false);
                false
            }
            Cmd::MarqueLu(n) => {
                if n >= 0 && (n as usize) < self.lu.len() {
                    self.lu[n as usize] = 1;
                }
                false
            }
            Cmd::SaufSi { cible, mode, conds } => {
                let res: Vec<bool> = conds
                    .iter()
                    .map(|&(a, o, b)| comparer(self.val(a), self.val(o), self.val(b)))
                    .collect();
                let mode = self.val(mode);
                let saut = if mode > 0 {
                    match mode {
                        5 => res.iter().any(|&x| !x),
                        6 => !res.iter().any(|&x| x),
                        _ => false,
                    }
                } else {
                    !res.first().copied().unwrap_or(false)
                };
                if saut {
                    let n = self.val(cible);
                    self.sauter(n, false);
                }
                false
            }
            Cmd::Calcul { k, var, v, expr } => {
                let x = if k == 3 {
                    self.val(v.unwrap_or(Val::Imm(0)))
                } else {
                    let (a, o, b) = expr.unwrap_or((Val::Imm(0), Val::Imm(4), Val::Imm(0)));
                    calculer(self.val(a), self.val(o), self.val(b))
                };
                self.ecrire(var, x);
                false
            }
            Cmd::Appel { cible, args } => {
                for (i, a) in args.iter().enumerate() {
                    if i + 2 < 10 {
                        self.r[i + 2] = self.val(*a);
                    }
                }
                if self.pile.len() >= 10 {
                    self.erreur(format!("pile d'appel pleine à 0x{off:06x}"));
                    self.fini = true;
                    return true;
                }
                // Retour : l'élément qui suit la commande (pc déjà avancé).
                self.pile.push(self.pc);
                self.sauter(cible as i32, false);
                false
            }
            Cmd::Retour => {
                match self.pile.pop() {
                    Some(i) => {
                        self.pc = i.min(self.elements.len());
                        self.pos_texte = 0;
                    }
                    None => {
                        self.erreur(format!("retour sans appel à 0x{off:06x}"));
                        self.fini = true;
                    }
                }
                false
            }
            Cmd::TexteInstant(n) => {
                self.texte_instant = n != 0;
                if n != 0 {
                    self.saut = 0;
                }
                false
            }
            Cmd::BoutonMenu(id, actif) => {
                // FUN_00405410 : -10, -11, -12 activent trois boutons du
                // menu système (menu pas encore écrit : état seul).
                if (-12..=-10).contains(&id) {
                    self.boutons_menu[(-10 - id) as usize] = actif as i32;
                }
                false
            }
            Cmd::Regle1af8(v) => {
                self.regle_1af8 = self.val(v);
                false
            }
            Cmd::SautLu(v) => {
                self.saut = self.val(v);
                false
            }
            Cmd::SceneVue(n) => {
                if n >= 0 && (n as usize) < self.scenes_vues.len() {
                    self.scenes_vues[n as usize] = 1;
                }
                false
            }
            Cmd::SuiviB(_) => false,
            Cmd::FinRejeu(n) | Cmd::FinRejeuF(n) => {
                // FUN_00413450 : sans effet hors des modes (r[0] = 0) ;
                // sinon 0 = fondu au noir, autre = vtable 0 (FUN_00401a20).
                if self.r[0] == 0 {
                    return false;
                }
                let _ = off;
                self.fin_rejeu(n, maintenant, audio);
                true
            }
            Cmd::Musique { mode, v } => {
                // FUN_00413500 : 1 = jouer une fois, 2 = jouer en boucle,
                // 3 = fondu de sortie, autre = arrêt immédiat.
                let n = v.map(|v| self.val(v)).unwrap_or(-1);
                let (idx, drapeau) = match mode {
                    1 => (n, 0),
                    2 => (n, 1),
                    3 => (-1, 1),
                    _ => (-1, 0),
                };
                self.musique(idx, drapeau, maintenant, off, audio);
                self.musique_index = idx;
                self.musique_drapeau = drapeau;
                true
            }
            Cmd::Voix { n, a, b } => {
                self.voix_perso = b as i32;
                if let Some(pcm) = self.voix(n as i32) {
                    audio.jouer(Canal::Voix, &pcm, false);
                    if a != 0 {
                        self.attente = Attente::Clic { fin: None, sautable: true, voix: true };
                    }
                }
                true
            }
            Cmd::Son { n, a } => {
                self.son_boucle = if n >= 0 && a == 3 { n as i32 } else { -1 };
                if n < 0 {
                    audio.arreter(Canal::Son);
                } else if let Some(pcm) = self.son(n as i32) {
                    audio.jouer(Canal::Son, &pcm, a == 3);
                    if a == 1 {
                        self.attente = Attente::Son;
                    }
                }
                true
            }
            Cmd::Fond(v) => {
                self.cmd_fond(v, maintenant);
                true
            }
            Cmd::Attente { v, .. } => {
                // FUN_00411ac0 : 0 = clic ; > 0 = délai, le clic l'abrège ;
                // < 0 = délai que le clic n'abrège pas.
                let d = self.val(v);
                self.attente = match d {
                    0 => Attente::Clic { fin: None, sautable: true, voix: false },
                    d if d > 0 => Attente::Clic { fin: Some(maintenant + d as u32), sautable: true, voix: false },
                    d => Attente::Clic { fin: Some(maintenant + d.unsigned_abs()), sautable: false, voix: false },
                };
                true
            }
            Cmd::Choix(ch) => {
                self.cmd_choix(&ch, off, maintenant, None);
                true
            }
            Cmd::Perso { a, b, sprite, planche, visage, f, g, h } => {
                if a < 4 {
                    self.perso_montrer(b as i32, sprite as i32, planche as i32, visage as i32, f as i32, g as i32, h as i32, off);
                } else {
                    self.perso_retirer(b as i32);
                }
                self.redessiner(a as i32, maintenant);
                self.point_de_reprise();
                true
            }
            Cmd::FenetreTexte(n) => {
                // vtable +0x44 = FUN_00403b60 : fenêtre affichée ou non.
                self.texte.visible = n != 0;
                true
            }
            Cmd::Panoramique(v) => {
                let duree = self.duree_effet(v[0].max(0) as u32);
                let (de, a) = ((v[1] as i32, v[2] as i32), (v[3] as i32, v[4] as i32));
                self.fond_xy = a;
                if duree == 0 {
                    self.dessiner_fond(a);
                } else {
                    self.effet = Some(Effet::Panoramique { debut: maintenant, duree, de, a });
                    self.dessiner_fond(de);
                }
                true
            }
            Cmd::Carte { v, n } => {
                self.cmd_carte(self.val(v), n as i32, off, maintenant);
                true
            }
            Cmd::Effet { k, a, b } => {
                // FUN_00414250.
                let (a, b) = (a.unwrap_or(0) as i32, b.unwrap_or(0) as i32);
                match k {
                    0x13 => self.effet = Some(Effet::AttenteType(a)),
                    0x17 => {
                        self.liste1.neige(a, b, maintenant, effets::PERIODE_IMAGE, &mut self.alea);
                        self.effet_durable = (0x17, b);
                    }
                    0x18 => {
                        self.liste1.pluie(a);
                        self.effet_durable = (0x18, a);
                    }
                    _ => {}
                }
                true
            }
            Cmd::Effet0b { a, b, c } => {
                // FUN_004139d0 → FUN_0040d210 : secousse de la scène.
                let d = self.duree_effet(b.max(0) as u32);
                if d > 0 {
                    let copie = self.ecran.clone();
                    let s = effets::Secousse::new(copie, a as i32, d, c as i32, maintenant);
                    self.effet = Some(Effet::Secousse { s: Box::new(s), derniere: maintenant.wrapping_sub(16) });
                }
                true
            }
            Cmd::Effet15(n) => {
                // FUN_00414490 → FUN_0040d5b0 : fond animé en deux images.
                // Réglage d'une place existante (FUN_0040d8a0) : l'heure de
                // la prochaine bascule est gardée.
                match &mut self.fond_anime {
                    Some(f) => {
                        let l = self.image_fond.l;
                        let nouveau = effets::FondAnime::new(n as i32, l);
                        f.intervalle = nouveau.intervalle;
                        f.decalage = nouveau.decalage;
                    }
                    None => self.fond_anime = Some(effets::FondAnime::new(n as i32, self.image_fond.l)),
                }
                self.effet_durable = (0x15, n as i32);
                true
            }
            Cmd::Video { v, a } => {
                // FUN_004144f0 → FUN_00403d80 → FUN_00409680.
                let n = self.val(v);
                self.video_lancer(n, a != 0, maintenant, off, audio);
                true
            }
            Cmd::Puce { k, v } => {
                // FUN_00414540 → FUN_0040d760 (k = 0) ou FUN_0040d820.
                match v {
                    Some(v) if k == 0 => {
                        let [img, x, y, anim, duree, intervalle] = v.map(|x| self.val(x));
                        self.puce_montrer(img, x, y, anim, duree, intervalle, maintenant, off);
                    }
                    _ => {
                        self.puce = None;
                        self.puce_fin = false;
                    }
                }
                true
            }
            other => {
                let nom = other.nom();
                self.journal.non_geree(format!("{nom} ({:#04x})", other.op()), off);
                true
            }
        }
    }

    /// Carte (op 0x19 → appel virtuel +0x40 = FUN_004039a0) : cherche la
    /// carte dans la table de l'exécutable (FUN_00402e40) et fabrique un
    /// choix de type 3, sans délai, dont chaque élément est un lieu proposé :
    /// genre 3, cible = rang du lieu (0 à 11), coordonnées de 0x438608,
    /// rangée = rang du lieu ; la partie d'image reçoit la variante du moment
    /// (partie + FUN_00411920(1)). Le script met r[0] = 1 autour de la
    /// commande : le clic range alors rang + 1 dans r[5] (FUN_00403770).
    fn cmd_carte(&mut self, id: i32, partie: i32, off: usize, maintenant: u32) {
        let Some(table) = self.cartes.as_ref() else {
            self.journal.non_geree("carte : table des cartes absente".into(), off);
            return;
        };
        let Some((_, drapeaux)) = table.cartes.iter().find(|c| c.0 == id).cloned() else {
            // FUN_004039a0 affiche alors un message d'erreur et continue.
            self.erreur(format!("carte {id} absente de la table (0x{off:06x})"));
            return;
        };
        let lieux = table.lieux;
        let mut elements = Vec::new();
        for (k, &propose) in drapeaux.iter().enumerate() {
            if propose {
                elements.push(crate::script::ElementChoix {
                    genre: 3,
                    cible: Val::Imm(k as i32),
                    x: Some(Val::Imm(lieux[k].0)),
                    y: Some(Val::Imm(lieux[k].1)),
                    texte: None,
                    rangee: Some(k as i8),
                    taille: None,
                });
            }
        }
        let ch = Choix {
            nb: elements.len() as i8,
            genre: 3,
            delai: Val::Imm(0),
            cible_delai: Val::Imm(-1),
            partie: Some((partie + self.moment(1)) as i16),
            elements,
        };
        self.cmd_choix(&ch, off, maintenant, Some(id));
    }

    fn voix(&mut self, n: i32) -> Option<Pcm> {
        if self.reglages.auto {
            return None;
        }
        let o = self.vc.lire(n.max(0) as usize).ok()?;
        match son::decoder_mp3(o) {
            Ok(p) => Some(p),
            Err(e) => {
                self.erreur(format!("voix {n} : {e}"));
                None
            }
        }
    }

    fn son(&mut self, n: i32) -> Option<Pcm> {
        if self.reglages.auto {
            return None;
        }
        let o = self.se.lire(n as usize).ok()?;
        match son::decoder_wav(&o) {
            Ok(p) => Some(p),
            Err(e) => {
                self.erreur(format!("son {n} : {e}"));
                None
            }
        }
    }

    /// Fichier du dossier du jeu, sans tenir compte de la casse.
    fn fichier_jeu(&self, nom: &str) -> Option<PathBuf> {
        let p = self.dossier.join(nom);
        if p.exists() {
            return Some(p);
        }
        let bas = nom.to_lowercase();
        std::fs::read_dir(&self.dossier)
            .ok()?
            .flatten()
            .find(|e| e.file_name().to_string_lossy().to_lowercase() == bas)
            .map(|e| e.path())
    }

    /// FUN_00403b90 (appel virtuel +0x48) : changement de musique.
    /// - même morceau que l'actuel : rien (pas de reprise au début) ;
    /// - autre morceau : chargé et joué (FUN_004083a0), au volume réglé ;
    /// - aucun, drapeau 0 : arrêt immédiat ;
    /// - aucun, drapeau 1 : fondu de sortie si la musique joue (état 3).
    fn musique(&mut self, idx: i32, drapeau: i32, maintenant: u32, off: usize, audio: &mut dyn Audio) {
        if idx >= 0 {
            if idx == self.musique_index {
                return;
            }
            let Some(nom) = self.script.entete.midi.get(idx as usize).cloned() else {
                self.erreur(format!("musique {idx} absente de la liste de l'en-tête (0x{off:06x})"));
                return;
            };
            match self.fichier_jeu(&nom).map(std::fs::read) {
                Some(Ok(o)) => {
                    audio.musique_jouer(&o, drapeau != 0);
                    audio.musique_volume(self.cb_musique(self.reglages.volume_musique));
                }
                _ => self.erreur(format!("musique {nom} introuvable ou illisible")),
            }
        } else if drapeau == 0 {
            audio.musique_arreter();
        } else if audio.musique_en_cours() && !matches!(self.attente, Attente::FonduMusique { .. }) {
            let avant = Box::new(std::mem::replace(&mut self.attente, Attente::Rien));
            self.attente = Attente::FonduMusique { v: self.reglages.volume_musique, avant, derniere: maintenant };
        }
    }

    /// Vidéo `n` de la liste de l'en-tête (FUN_00409680) : image étirée à
    /// toute la fenêtre, son au volume de 100 (0 dB).
    fn video_lancer(&mut self, n: i32, sautable: bool, maintenant: u32, off: usize, audio: &mut dyn Audio) {
        let Some(nom) = self.script.entete.videos.get(n.max(0) as usize).cloned().filter(|_| n >= 0) else {
            // FUN_004144f0 rend 0 sans liste de vidéos.
            return;
        };
        let Some(chemin) = self.fichier_jeu(&nom) else {
            self.erreur(format!("vidéo {nom} introuvable (0x{off:06x})"));
            return;
        };
        if self.reglages.auto {
            // Mode automatique : la vidéo n'est pas jouée (elle serait
            // arrêtée à l'image suivante) ; le fichier doit exister.
            return;
        }
        match crate::video::Video::ouvrir(&chemin) {
            Ok(v) => {
                audio.jouer(Canal::Video, &v.son, false);
                self.video = Some(VideoActive { video: v, debut: maintenant, sautable });
            }
            Err(e) => self.erreur(format!("vidéo {nom} : {e}")),
        }
    }

    /// FUN_00414540 → FUN_0040d760 : puce `img` (descripteur de l'en-tête :
    /// clé, largeur et hauteur d'une image de la bande).
    #[allow(clippy::too_many_arguments)]
    fn puce_montrer(&mut self, img: i32, x: i32, y: i32, anim: i32, duree: i32, intervalle: i32, maintenant: u32, off: usize) {
        let k = img - self.script.entete.img_puces();
        let Some(&(cle, l, h)) = self.script.entete.puces.get(k.max(0) as usize).filter(|_| k >= 0) else {
            self.erreur(format!("puce {img} hors de la table de l'en-tête (0x{off:06x})"));
            return;
        };
        let Some(suite) = effets::suite_puce(anim) else {
            self.erreur(format!("puce : suite d'images {anim} inconnue (0x{off:06x})"));
            return;
        };
        let Some(surf) = self.charger_image(img) else { return };
        let p = effets::Puce::new(img, cle, l as i32, h as i32, x, y, suite, duree, intervalle, maintenant);
        self.puce = Some((p, surf));
        self.puce_fin = false;
    }

    /// Atténuation de la musique au volume `v`, avec le volume général et
    /// les coupures (FUN_004088c0).
    pub(crate) fn cb_musique(&self, v: i32) -> i32 {
        let r = &self.reglages;
        if r.muets[0] || r.muets[1] {
            return -10000;
        }
        crate::musique::attenuation_avec(r.volume_general, v)
    }

    /// Volumes de tous les canaux appliqués à la sortie son.
    pub fn appliquer_volumes(&self, audio: &mut dyn Audio) {
        let r = &self.reglages;
        if !matches!(self.attente, Attente::FonduMusique { .. }) {
            audio.musique_volume(self.cb_musique(r.volume_musique));
        }
        for (canal, v, m) in [(Canal::Voix, r.volume_voix, r.muets[2]), (Canal::Son, r.volume_son, r.muets[3])] {
            let g = if r.muets[0] || m { 0.0 } else { crate::musique::gain(crate::musique::attenuation_avec(r.volume_general, v)) };
            audio.volume(canal, g);
        }
    }

    /// FUN_00413060 : le réglage de vitesse ne vaut que si `+0x1af8` est
    /// mis (op 0x0a) et que le texte n'est pas instantané ; sinon 1.
    fn vitesse(&self) -> u32 {
        if self.regle_1af8 != 0 && !self.texte_instant { self.reglages.vitesse_effets } else { 1 }
    }

    /// FUN_0040d950 : durée × vitesse / 3.
    fn duree_effet(&self, d: u32) -> u32 {
        if self.reglages.auto {
            return 0;
        }
        d * self.vitesse() / 3
    }

    // ----- Fonds (op 0x13, FUN_00413600) -----

    fn cmd_fond(&mut self, v: [Val; 5], maintenant: u32) {
        // 0x41365d : le fond animé (type 0x15) est retiré ; s'il y en avait
        // un, `+0x1af4` revient à -1.
        if self.fond_anime.take().is_some() {
            self.effet_durable.0 = -1;
        }
        let v0 = v[0];
        let duree = self.val(v[1]);
        let mut effet = self.val(v[2]);
        let (x, y) = (self.val(v[3]), self.val(v[4]));
        self.fond_xy = (x, y);
        // FUN_00412b20 : nature non nulle = image (avec variante éventuelle).
        let est_image = !matches!(v0, Val::Imm(_) | Val::Imm25(_));
        let brut = self.val(v0);
        let n = self.variante_fond(est_image, brut);
        if effet < 0 {
            effet = self.alea(10);
        }
        self.fond_courant = (est_image, n);
        if est_image {
            let img = self.charger_image(n);
            // FUN_00412e70, appelée après le chargement qu'il ait réussi ou
            // non (0x4137a0) : l'image est marquée vue dans la galerie et
            // r[1] = image.
            let k = n - self.script.entete.galerie_debut();
            if k >= 0 && (k as usize) < self.galerie_vue.len() {
                self.galerie_vue[k as usize] = 1;
            }
            self.r[1] = n;
            match img {
                Some(s) => self.image_fond = s,
                None => {
                    // Image introuvable (FUN_00413600) : personnages retirés
                    // et point de reprise pris, comme dans l'original
                    // (relecture E1).
                    self.vider_persos();
                    self.point_de_reprise();
                    return;
                }
            }
        } else {
            self.image_fond = Rc::new(Surface::new(LARGEUR, HAUTEUR, 0xff00_0000 | colorref(brut as u32)));
        }
        let mut apres = Surface::new(LARGEUR, HAUTEUR, 0xff00_0000);
        apres.copier(0, 0, &self.image_fond, x, y, LARGEUR, HAUTEUR);
        let d = self.duree_effet(duree.max(0) as u32);
        // Table 0x413838 : effet 0 fondu, 1 rien d'affiché (l'image est
        // seulement chargée), 2-5 et 6-9 deux familles de volets, > 9 rien.
        if duree < 1 || d == 0 {
            if effet != 1 && effet <= 9 || duree < 1 {
                self.ecran = apres;
            }
        } else if effet == 1 || effet > 9 {
        } else {
            if effet != 0 {
                // Effets 2-9 (FUN_0040cd70, FUN_0040d0d0) : pas encore lus en
                // détail, rendus par un fondu ; aucun emploi dans le script.
                self.journal.non_geree(format!("fond : effet {effet} (rendu par un fondu)"), self.decalage());
            }
            self.effet = Some(Effet::Fondu { avant: self.ecran.clone(), apres, debut: maintenant, duree: d });
        }
        // Fin du gestionnaire : vtable +4 = FUN_00414a40, personnages retirés.
        self.vider_persos();
        // Point de reprise après le retrait des personnages : l'original
        // n'enregistre que ceux qui sont affichés ; pris avant, il rendait au
        // chargement les personnages de la scène précédente (relecture E1).
        self.point_de_reprise();
    }

    /// FUN_00412b20 + FUN_00411920(1).
    fn variante_fond(&mut self, est_image: bool, n: i32) -> i32 {
        self.plage_variante = 0;
        if !est_image {
            return n;
        }
        let [(a0, an), (b0, bn)] = self.script.entete.plages_variantes();
        if a0 >= 0 && a0 <= n && n < a0 + an {
            self.plage_variante = 2;
        }
        if b0 > 0 && self.plage_variante == 0 && b0 <= n && n < b0 + bn {
            self.plage_variante = 1;
        }
        n + self.moment(1)
    }

    /// FUN_00411920 : 1 le soir (g[2] = 5), 2 la nuit (6 ≤ g[2] ≤ 8). Pour
    /// les personnages (`fond = 0`), seulement après un fond de la plage A.
    fn moment(&self, fond: i32) -> i32 {
        let mut actif = self.plage_variante != 0;
        if fond == 0 && self.plage_variante == 1 {
            actif = false;
        }
        if !actif {
            return 0;
        }
        match self.g.get(2).copied().unwrap_or(0) {
            5 => 1,
            6..=8 => 2,
            _ => 0,
        }
    }

    fn dessiner_fond(&mut self, xy: (i32, i32)) {
        let src = self.image_fond.clone();
        self.ecran.copier(0, 0, &src, xy.0, xy.1, LARGEUR, HAUTEUR);
    }

    fn avancer_effet(&mut self, maintenant: u32) {
        let Some(e) = self.effet.take() else { return };
        match e {
            Effet::Fondu { avant, apres, debut, duree } => {
                let t = maintenant.saturating_sub(debut);
                if t >= duree {
                    self.ecran = apres;
                } else {
                    let mut s = Surface::new(LARGEUR, HAUTEUR, 0);
                    s.melanger(&avant, &apres, t * 256 / duree);
                    self.ecran = s;
                    self.effet = Some(Effet::Fondu { avant, apres, debut, duree });
                }
            }
            Effet::Secousse { mut s, derniere } => {
                if maintenant.wrapping_sub(derniere) < effets::PERIODE_IMAGE {
                    self.effet = Some(Effet::Secousse { s, derniere });
                } else if !s.image(maintenant, &mut self.ecran, &mut self.alea) {
                    self.effet = Some(Effet::Secousse { s, derniere: maintenant });
                }
            }
            Effet::AttenteType(genre) => {
                // FUN_0040e710 : libérée dès qu'aucune place des deux listes
                // n'a ce type. Seuls les types que le script attend sont
                // suivis : 0 (fondu de fond) et 0x17 (flocons).
                if self.liste1.a_type(genre) {
                    self.effet = Some(Effet::AttenteType(genre));
                }
            }
            Effet::Page(d) => {
                if let Some(d) = self.avancer_page(d, maintenant) {
                    self.effet = Some(Effet::Page(d));
                }
            }
            Effet::Panoramique { debut, duree, de, a } => {
                let t = maintenant.saturating_sub(debut).min(duree) as i64;
                let lerp = |p: i32, q: i32| (p as i64 + (q - p) as i64 * t / duree.max(1) as i64) as i32;
                self.dessiner_fond((lerp(de.0, a.0), lerp(de.1, a.1)));
                if (t as u32) < duree {
                    self.effet = Some(Effet::Panoramique { debut, duree, de, a });
                }
            }
        }
    }

    // ----- Personnages (op 0x1b) -----

    fn vider_persos(&mut self) {
        for p in self.persos.iter_mut() {
            *p = Perso::libre();
        }
    }

    /// FUN_00414d80 : emplacement du personnage `id`, sinon le premier libre.
    fn emplacement(&self, id: i32, visage: i32) -> Option<usize> {
        let mut libre = None;
        for (i, p) in self.persos.iter().enumerate() {
            if p.id == id && visage >= 0 {
                return Some(i);
            }
            if p.id == -1 && libre.is_none() {
                libre = Some(i);
            }
        }
        libre
    }

    /// FUN_00414a90, FUN_00414bc0, FUN_00414d10.
    #[allow(clippy::too_many_arguments)]
    fn perso_montrer(&mut self, id: i32, sprite: i32, planche: i32, visage: i32, f: i32, g: i32, h: i32, off: usize) {
        self.perso_montrer_a(None, id, sprite, planche, visage, f, g, h, off);
    }

    /// Comme `perso_montrer`, dans l'emplacement `place` s'il est donné
    /// (chargement d'une partie : chacun reprend son emplacement).
    #[allow(clippy::too_many_arguments)]
    fn perso_montrer_a(&mut self, place: Option<usize>, id: i32, sprite: i32, planche: i32, visage: i32, f: i32, g: i32, h: i32, off: usize) {
        let Some(i) = place.or_else(|| self.emplacement(id, visage)) else { return };
        let k = planche - self.script.entete.img_anims();
        let Some(desc) = self.script.entete.anims.get(k.max(0) as usize).copied().filter(|_| k >= 0) else {
            self.erreur(format!("planche {planche} hors de la table des animations à 0x{off:06x}"));
            return;
        };
        let teinte = self.moment(0);
        let mut p = self.persos[i].clone();
        p.sprite_prec = p.sprite;
        p.planche_prec = p.planche;
        p.sprite = sprite;
        p.planche = planche;
        p.f = f;
        p.id = id;
        p.visage = visage;
        p.g = g;
        p.h = h;
        p.desc = desc;
        p.yeux_x = desc[3] * visage;
        p.bouche_x = desc[7] * visage;
        p.bouche_y = desc[4] * 3;
        if sprite < 0 {
            p.corps = None;
        } else if p.sprite_prec != sprite || p.teinte_corps != teinte || p.corps.is_none() {
            p.corps = self.charger_image(sprite).map(|s| {
                if teinte > 0 {
                    let mut t = (*s).clone();
                    let (l, hh) = (t.l, t.h);
                    t.rapprocher(0x20, colorref(TEINTES[teinte as usize]), None, 0, 0, l, hh);
                    Rc::new(t)
                } else {
                    s
                }
            });
            p.teinte_corps = teinte;
        }
        if p.planche_prec != planche || p.teinte_planche != teinte || p.feuille.is_none() {
            p.feuille = self.charger_image(planche).map(|s| {
                if teinte > 0 {
                    let mut t = (*s).clone();
                    let cle = cle_de(desc[0], &t);
                    let (l, hh) = (t.l, t.h);
                    t.rapprocher(0x20, colorref(TEINTES[teinte as usize]), cle, 0, 0, l, hh);
                    Rc::new(t)
                } else {
                    s
                }
            });
            p.teinte_planche = teinte;
        }
        match &p.corps {
            None => {
                p.x = 0;
                p.y = 0;
            }
            Some(c) => {
                p.x = match h {
                    0 => (LARGEUR - c.l) / 2,
                    1 => 0,
                    2 => LARGEUR - c.l,
                    _ => LARGEUR,
                };
                p.y = HAUTEUR - c.h;
            }
        }
        p.cligne_nb = 0;
        p.parle = false;
        p.cligne_prochain = 0;
        p.bouche_prochain = 0;
        p.cligne_image = 0;
        p.bouche_image = 0;
        self.persos[i] = p;
    }

    /// FUN_004151b0 : b < 0 retire tout le monde.
    fn perso_retirer(&mut self, id: i32) {
        if id < 0 {
            self.vider_persos();
        } else if let Some(i) = self.persos.iter().position(|p| p.id == id) {
            self.persos[i] = Perso::libre();
        }
    }

    /// FUN_00403030 : fond + personnages, puis transition selon `a`
    /// (0, 3, 4 : immédiat ; 1, 5 : fondu de 3000 ; 2, 6 : volets, rendus par
    /// un fondu — aucun emploi dans le script).
    fn redessiner(&mut self, a: i32, maintenant: u32) {
        // L'original recopie le fond depuis (0, 0) (FUN_00403030), même
        // après un fond décalé ou un panoramique ; aucun cas dans ce script.
        let mut s = Surface::new(LARGEUR, HAUTEUR, 0xff00_0000);
        s.copier(0, 0, &self.image_fond.clone(), 0, 0, LARGEUR, HAUTEUR);
        for p in &self.persos {
            if p.id != -1 && p.visage >= 0 {
                dessiner_perso(&mut s, p);
            }
        }
        let d = self.duree_effet(3000);
        if a == 2 || a == 6 {
            // Volets de FUN_00403030 : non lus (voir la fiche moteur).
            let off = self.decalage();
            self.journal.non_geree(format!("perso : transition {a} (rendue par un fondu)"), off);
        }
        match a {
            1 | 5 | 2 | 6 if d > 0 => {
                self.effet = Some(Effet::Fondu { avant: self.ecran.clone(), apres: s, debut: maintenant, duree: d });
            }
            _ => self.ecran = s,
        }
    }

    /// Clignement (FUN_00414e70) et mouvement des lèvres (FUN_00415050).
    fn animer_persos(&mut self, maintenant: u32, audio: &dyn Audio) {
        // FUN_004031c0 → FUN_00408ed0 : niveau de la voix au point de lecture.
        let parle_niveau = audio.niveau_voix(0x90);
        for i in 0..self.persos.len() {
            if self.persos[i].id == -1 || self.persos[i].feuille.is_none() {
                continue;
            }
            if self.persos[i].f == 0 {
                let mut p = self.persos[i].clone();
                if p.cligne_nb < 1 {
                    if p.cligne_prochain < maintenant && self.alea(0x32) == 0 {
                        p.cligne_nb = self.alea(2) + 1;
                        p.cligne_prochain = maintenant;
                        p.cligne_image = 0;
                        p.cligne_intervalle = ((self.alea(3) + 1) * 0x20) as u32;
                    }
                } else if p.cligne_prochain < maintenant {
                    p.cligne_image = (p.cligne_image + 1) & 3;
                    let rangee = TABLES_ANIM[0][p.cligne_image];
                    dessiner_yeux(&mut self.ecran, &p, rangee);
                    p.cligne_prochain = maintenant + p.cligne_intervalle;
                    if p.cligne_image == 0 {
                        p.cligne_nb -= 1;
                        if p.cligne_nb == 0 {
                            p.cligne_prochain = maintenant + 3000;
                        }
                    }
                }
                self.persos[i] = p;
            }
            if self.persos[i].g == 4 && self.persos[i].id == self.voix_perso {
                let mut p = self.persos[i].clone();
                if parle_niveau > 0 {
                    if p.bouche_prochain < maintenant {
                        if p.bouche_image == 0 {
                            p.bouche_table = self.alea(2) as usize;
                        }
                        p.bouche_image = (p.bouche_image + 1) & 3;
                        let rangee = TABLES_ANIM[p.bouche_table][p.bouche_image];
                        dessiner_bouche(&mut self.ecran, &p, rangee);
                        p.bouche_prochain = maintenant + 0x60;
                    }
                    p.parle = true;
                    p.parle_compte = 0;
                } else if p.parle && (parle_niveau != 0 || {
                    // Silence : bouche fermée après 3 images ; voix finie
                    // (niveau -1) : tout de suite.
                    p.parle_compte += 1;
                    p.parle_compte > 2
                }) {
                    dessiner_bouche(&mut self.ecran, &p, 0);
                    p.parle = false;
                    p.bouche_image = 0;
                    p.bouche_prochain = 0;
                }
                self.persos[i] = p;
            }
        }
    }

    // ----- Choix (op 0x18, FUN_00413af0 ; FUN_00411200 à chaque image) -----

    fn cmd_choix(&mut self, ch: &Choix, off: usize, maintenant: u32, carte: Option<i32>) {
        let mut zones = Vec::new();
        let mut normale = Surface::new(LARGEUR, HAUTEUR, 0);
        let mut survol = Surface::new(LARGEUR, HAUTEUR, 0);
        let partie = ch.partie.and_then(|p| {
            let k = p as i32 - self.script.entete.img_parties();
            let rec = *self.script.entete.parties.get(k.max(0) as usize)?;
            let img = self.charger_image(p as i32)?;
            let (w, h) = (if rec.2 > 0 { rec.2 as i32 } else { img.l }, if rec.3 > 0 { rec.3 as i32 } else { img.h });
            Some((img, w, h, rec.1))
        });
        let (mut prec_x, mut prec_y, mut droite, mut bas) = (0, 0, 0, 0);
        let mut nb_mots = 0usize;
        for e in &ch.elements {
            let cible = self.val(e.cible);
            let (mut x, mut y, w, h) = match e.genre {
                0 => {
                    let k = self.texte.mots_cles.get(nb_mots).copied();
                    nb_mots += 1;
                    match k {
                        Some(r) => r,
                        None => {
                            self.erreur(format!("choix à 0x{off:06x} : mot-clé {nb_mots} absent"));
                            (0, 0, 0, 0)
                        }
                    }
                }
                3 => match &partie {
                    Some((_, w, h, _)) => (self.val(e.x.unwrap()), self.val(e.y.unwrap()), *w, *h),
                    None => (0, 0, 0, 0),
                },
                4 => {
                    let (w, h) = e.taille.unwrap();
                    (self.val(e.x.unwrap()), self.val(e.y.unwrap()), self.val(w), self.val(h))
                }
                _ => {
                    self.journal.non_geree(format!("choix : élément de genre {}", e.genre), off);
                    (self.val(e.x.unwrap_or(Val::Imm(0))), self.val(e.y.unwrap_or(Val::Imm(0))), 0, 0)
                }
            };
            if e.genre != 0 {
                // FUN_00413040 et suite : positions spéciales.
                if x == 0x100000 {
                    x = (LARGEUR - w) / 2;
                }
                if y == 0x100000 {
                    y = (HAUTEUR - h) / 2;
                }
                x = match x {
                    0x40000 => droite,
                    0x80000 => prec_x,
                    0x200000 => self.texte.x,
                    _ => x,
                };
                y = match y {
                    0x40000 => bas,
                    0x80000 => prec_y,
                    0x200000 => self.texte.y,
                    _ => y,
                };
            }
            prec_x = x;
            prec_y = y;
            droite = x + w;
            bas = y + h;
            if e.genre == 3
                && let Some((img, w, h, mode)) = &partie
            {
                let rangee = e.rangee.unwrap_or(0) as i32;
                let cle = cle_de(*mode, img);
                poser(&mut normale, cle, x, y, img, 0, rangee * h, *w, *h);
                poser(&mut survol, cle, x, y, img, *w, rangee * h, *w, *h);
            }
            zones.push(Zone { cible, rect: (x, y, w, h) });
        }
        let sur_texte = ch.genre == 0;
        let mut lettres = Vec::new();
        if sur_texte {
            // Genre 0 : copie de la couche de texte ; le mot-clé survolé
            // passe en rouge (FUN_0040bfd0).
            normale = self.texte.couche.clone();
            survol = Surface::new(0, 0, 0);
            lettres = (0..zones.len())
                .map(|k| lettres_mot_cle(&self.texte.couche, &self.texte.masque, k as u32 + 1, colorref(COULEUR_MOT_CLE)))
                .collect();
        } else if ch.genre != 4 {
            // FUN_00411740(1) : la fenêtre de texte est cachée.
            self.texte.visible = false;
            self.texte.page_pleine = true;
        }
        let delai = self.val(ch.delai);
        let c = ChoixActif {
            zones,
            normale,
            survol,
            lettres,
            survole: None,
            delai,
            echeance: maintenant.wrapping_add(delai.max(0) as u32),
            cible_delai: self.val(ch.cible_delai),
            sur_texte,
            decalage: off,
            carte,
        };
        self.attente = Attente::Choix(Box::new(c));
    }

    fn gerer_choix(&mut self, c: &mut ChoixActif, maintenant: u32, e: &Entree) -> Option<FinChoix> {
        // Listes des modes du titre (essais avec `modes_en_auto`) : elles
        // attendent un vrai clic, même en mode automatique.
        if self.reglages.auto && !self.liste_en_attente() {
            if c.zones.is_empty() {
                return Some(FinChoix::Delai);
            }
            // Politique fournie (parcours exploratoire) : pour tous les
            // choix. Sinon : premier élément des menus en images hors carte
            // (titre), à tour de rôle pour les mots-clés et les cartes —
            // certains menus du script bouclent tant que le joueur reprend
            // la même réponse.
            if !c.sur_texte && self.r[0] != 1 && self.politique.is_none() {
                return Some(FinChoix::Clic(0));
            }
            let off = c.decalage;
            let n = c.zones.len();
            let i = match self.politique.as_mut() {
                Some(f) => f(off, n) % n,
                None => {
                    self.choix_auto = self.choix_auto.wrapping_add(1);
                    (self.choix_auto as usize - 1) % n
                }
            };
            return Some(FinChoix::Clic(i));
        }
        let (mx, my) = e.souris;
        c.survole = c.zones.iter().position(|z| {
            let (x, y, w, h) = z.rect;
            mx >= x && mx < x + w && my >= y && my < y + h
        });
        // Au doigt, pas de survol : l'option n'est surlignée que sous le
        // doigt posé (sinon la dernière touchée le resterait).
        if self.systeme.tactile && !e.bouton && !e.clic {
            c.survole = None;
        }
        if e.clic
            && let Some(i) = c.survole
        {
            return Some(FinChoix::Clic(i));
        }
        if c.delai != 0 {
            if c.echeance < maintenant {
                return Some(FinChoix::Delai);
            }
            if e.mouvement || e.clic {
                c.echeance = maintenant + c.delai as u32;
            }
        }
        None
    }

    /// Fin d'un choix. Délai écoulé (FUN_00411200) : saut marqué lu par
    /// l'appel virtuel +0x1c (FUN_00403660). Clic (FUN_00403770) : selon
    /// r[0], table 0x4038a4 — 0 saut marqué lu ; 1 r[5] = cible + 1, sans
    /// saut (cartes) ; 2 et 5 FUN_00402700 ; 3 FUN_004028d0 ou saut ;
    /// 4 rien. Toute fin passe par FUN_00402e00 → FUN_00411740 : page
    /// pleine, retour à l'exécution.
    fn resoudre_choix(&mut self, c: Box<ChoixActif>, fin: FinChoix, audio: &mut dyn Audio) {
        let cible = match fin {
            FinChoix::Delai => {
                self.fin_choix_saut(c.cible_delai, audio);
                return;
            }
            FinChoix::Clic(i) => c.zones[i].cible,
        };
        match self.r[0] {
            0 => self.fin_choix_saut(cible, audio),
            1 => {
                self.r[5] = cible + 1;
                if let Some(id) = c.carte {
                    self.journal.lieux.insert((id, cible));
                }
                self.texte.page_pleine = true;
                self.attente = Attente::Rien;
            }
            4 => self.attente = Attente::Choix(c),
            2 | 3 | 5 => {
                // Modes du titre (FUN_00402700, FUN_004028d0 ; `modes.rs`).
                let t = self.systeme.maintenant;
                self.clic_mode(c, cible, t, audio);
            }
            m => {
                self.journal.non_geree(format!("choix en mode r[0] = {m}"), c.decalage);
                self.fin_choix_saut(cible, audio);
            }
        }
    }

    fn fin_choix_saut(&mut self, cible: i32, audio: &mut dyn Audio) {
        self.attente = Attente::Rien;
        self.sauter(cible, true);
        self.texte.page_pleine = true;
        audio.arreter(Canal::Voix);
    }

    // ----- Image finale (FUN_00402b90, FUN_00402c70, FUN_00411200) -----

    /// Compose l'image à afficher (640×480).
    pub fn composer(&mut self) -> &Surface {
        if self.composer_vue() {
            self.composer_systeme();
            return &self.sortie;
        }
        if let Some(v) = &self.video {
            self.sortie.px.copy_from_slice(&v.video.image.px);
            self.composer_systeme();
            return &self.sortie;
        }
        self.sortie.px.copy_from_slice(&self.ecran.px);
        // FUN_0040cb40(1) puis FUN_0040d680 : neige, pluie et puce sur
        // l'image affichée.
        if let Some(img) = &self.img_effets {
            self.liste1.dessiner(&mut self.sortie, img);
        }
        if let Some((p, surf)) = &self.puce {
            // FUN_0040a250 : image k de la bande, clé du descripteur.
            let cle = cle_de(p.cle, surf);
            poser(&mut self.sortie, cle, p.x, p.y, surf, p.image * p.l, 0, p.l, p.h);
        }
        let choix = match &self.attente {
            Attente::Choix(c) => Some(c.clone()),
            _ => None,
        };
        let cache = self.systeme.texte_cache;
        if !cache && (self.texte.visible || choix.as_ref().map(|c| c.sur_texte).unwrap_or(false)) {
            let (x, y, w, h) = FENETRE;
            // FUN_00402b90 repart de la scène : neige et puce ne passent
            // pas sous la fenêtre de texte.
            self.sortie.copier(x, y, &self.ecran, x, y, w, h);
            self.sortie.rapprocher(0x40, 0, None, x, y, w, h);
            // Ordre de FUN_00402b90 : couche de texte, puis calendrier et
            // boutons (FUN_00402c70), qui passent donc par-dessus le texte.
            match &choix {
                Some(c) if c.sur_texte => {
                    let mut couche = c.normale.clone();
                    if let Some(l) = c.survole.and_then(|i| c.lettres.get(i)) {
                        recolorer(&mut couche, l, colorref(COULEUR_SURVOL));
                    }
                    self.sortie.poser_couche(&couche);
                }
                _ => {
                    let couche = std::mem::replace(&mut self.texte.couche, Surface::new(0, 0, 0));
                    self.sortie.poser_couche(&couche);
                    self.texte.couche = couche;
                }
            }
            if let Some(ui) = self.interface.clone() {
                // Calendrier (jour g[0]) et moment de la journée (g[2]).
                let jour = self.g.first().copied().unwrap_or(0);
                self.sortie.copier(0, 0x17c, &ui, (jour % 6) * 0x66, (jour / 6) * 0x38 + 0x51, 0x66, 0x38);
                let m = self.g.get(2).copied().unwrap_or(1) - 1;
                self.sortie.copier(0, 0x1b4, &ui, (m % 6) * 0x66, (m / 6) * 0x2c + 0x169, 0x66, 0x2c);
                // Boutons LOG et SKIP (FUN_00402d40, FUN_00402d80).
                self.sortie.copier(0x260, 0x17c, &ui, 0xcc, 0x195, 0x20, 0x32);
                let sx = if self.saut != 0 { 300 } else { 0x10c };
                self.sortie.copier(0x260, 0x1ae, &ui, sx, 0x195, 0x20, 0x32);
            }
        }
        if let Some(c) = &choix
            && !c.sur_texte
        {
            let mut couche = c.normale.clone();
            if let Some(i) = c.survole {
                let (x, y, w, h) = c.zones[i].rect;
                couche.copier(x, y, &c.survol, x, y, w, h);
            }
            self.sortie.poser_couche(&couche);
        }
        self.composer_systeme();
        &self.sortie
    }

    /// Résumé lisible de l'état (mode sans fenêtre, journal).
    pub fn etat(&self) -> String {
        format!(
            "0x{:06x} attente {} pile {} g[0]={} g[2]={}",
            self.decalage(),
            match &self.attente {
                Attente::Rien => "aucune",
                Attente::Clic { .. } => "clic",
                Attente::Son => "son",
                Attente::Suite => "suite de page",
                Attente::Choix(_) => "choix",
                Attente::FonduMusique { .. } => "fondu de la musique",
            },
            self.pile.len(),
            self.g.first().copied().unwrap_or(0),
            self.g.get(2).copied().unwrap_or(0)
        )
    }

    /// Centre de l'élément à cliquer pour un clic automatique : le premier
    /// d'un menu en images, à tour de rôle pour les mots-clés (certains
    /// menus du script bouclent tant qu'on reprend la même réponse).
    pub fn zone_auto(&mut self) -> Option<(i32, i32)> {
        let Attente::Choix(c) = &self.attente else { return None };
        if c.zones.is_empty() {
            return None;
        }
        let i = if c.sur_texte {
            self.choix_auto = self.choix_auto.wrapping_add(1);
            (self.choix_auto as usize - 1) % c.zones.len()
        } else {
            0
        };
        let z = &c.zones[i];
        Some((z.rect.0 + z.rect.2 / 2, z.rect.1 + z.rect.3 / 2))
    }

    /// Une carte (op 0x19) attend le choix d'un lieu.
    pub fn en_carte(&self) -> bool {
        matches!(&self.attente, Attente::Choix(c) if c.carte.is_some())
    }

    /// Le choix affiché est un menu en images (écran titre), pas des mots-clés.
    pub fn en_menu_image(&self) -> bool {
        matches!(&self.attente, Attente::Choix(c) if !c.sur_texte)
    }

    pub fn persos_visibles(&self) -> usize {
        self.persos.iter().filter(|p| p.id != -1 && p.corps.is_some()).count()
    }

    pub fn mots_cles_page(&self) -> usize {
        self.texte.mots_cles.len()
    }

    /// Lignes de la page de texte, nom compris.
    pub fn lignes_page(&self) -> i32 {
        self.texte.lignes
    }

    /// La page commence par un nom de locuteur `【…】`.
    pub fn nom_page(&self) -> bool {
        self.texte.nom
    }

    /// Abscisse de fin du dernier caractère le plus à droite de la page
    /// (avance comprise).
    pub fn x_max_page(&self) -> i32 {
        self.texte.x_max_page
    }

    /// Rectangles des mots-clés de la page (x, y, l, h).
    pub fn rectangles_mots_cles(&self) -> Vec<(i32, i32, i32, i32)> {
        self.texte.mots_cles.clone()
    }

    /// Encre réelle de la couche de texte (pixels non transparents, ombre
    /// comprise) : (x min, y min, x max, y max), bornes incluses.
    pub fn encre_texte(&self) -> Option<(i32, i32, i32, i32)> {
        let c = &self.texte.couche;
        let mut b: Option<(i32, i32, i32, i32)> = None;
        for y in 0..c.h {
            for x in 0..c.l {
                if c.px[(y * c.l + x) as usize] >> 24 != 0 {
                    b = Some(match b {
                        None => (x, y, x, y),
                        Some((a, bb, cc, d)) => (a.min(x), bb.min(y), cc.max(x), d.max(y)),
                    });
                }
            }
        }
        b
    }

    /// Commence l'exécution à l'étiquette n (essais, captures d'une scène),
    /// comme un `appel` depuis le début du code : le `retour` final de la
    /// scène ramène à l'écran titre.
    pub fn partir_de_etiquette(&mut self, n: i32) {
        let debut = self.index_de(self.script.entete.debut_code).unwrap_or(0);
        self.pile.push(debut);
        self.sauter(n, false);
    }

    pub fn effet_en_cours(&self) -> bool {
        self.effet.is_some()
    }

    pub fn video_en_cours(&self) -> bool {
        self.video.is_some()
    }

    /// Flocons visibles (captures, tests).
    pub fn flocons(&self) -> usize {
        self.liste1.nb_flocons()
    }

    pub fn pluie_active(&self) -> bool {
        self.liste1.a_type(0x18)
    }

    pub fn puce_visible(&self) -> bool {
        self.puce.is_some()
    }

    /// Morceau de musique courant et drapeau de répétition.
    pub fn musique_courante(&self) -> (i32, i32) {
        (self.musique_index, self.musique_drapeau)
    }

    pub fn en_choix(&self) -> bool {
        matches!(self.attente, Attente::Choix(_))
    }

    pub fn attend_clic(&self) -> bool {
        matches!(self.attente, Attente::Clic { fin: None, voix: false, .. } | Attente::Suite)
    }
}

/// Clé de transparence d'une image : 0x400000 = couleur du pixel (0, 0),
/// 0x800000 = aucune (FUN_0040a250), sinon une COLORREF.
fn cle_de(mode: i32, img: &Surface) -> Option<u32> {
    match mode {
        0x80_0000 => None,
        0x40_0000 => Some(img.px.first().copied().unwrap_or(0) & 0xff_ffff),
        c => Some(colorref(c as u32)),
    }
}

#[allow(clippy::too_many_arguments)]
fn poser(dst: &mut Surface, cle: Option<u32>, x: i32, y: i32, src: &Surface, sx: i32, sy: i32, w: i32, h: i32) {
    match cle {
        Some(k) => dst.copier_cle(k, x, y, src, sx, sy, w, h),
        None => {
            dst.copier(x, y, src, sx, sy, w, h);
            // Couche ARGB : pixels copiés rendus opaques.
            for j in y.max(0)..(y + h).min(dst.h) {
                for i in x.max(0)..(x + w).min(dst.l) {
                    let k = (j * dst.l + i) as usize;
                    dst.px[k] |= 0xff00_0000;
                }
            }
        }
    }
}

/// Pixels des lettres du mot-clé marqué `marque` dans le masque et encore
/// visibles dans la couche : de la couleur des mots-clés (là où l'ombre
/// d'une lettre suivante, noire, ou une lettre blanche voisine les recouvre,
/// le pixel n'en fait plus partie).
fn lettres_mot_cle(couche: &Surface, masque: &Surface, marque: u32, couleur: u32) -> Vec<u32> {
    let (x, y, w, h) = FENETRE;
    let mut v = Vec::new();
    for j in y.max(0)..(y + h).min(couche.h) {
        for i in x.max(0)..(x + w).min(couche.l) {
            let k = (j * couche.l + i) as usize;
            let (m, p) = (masque.px[k], couche.px[k]);
            if m >> 24 != 0 && m & 0xff_ffff == marque && p >> 24 != 0 && p & 0xff_ffff == couleur & 0xff_ffff {
                v.push(k as u32);
            }
        }
    }
    v
}

/// Mot-clé survolé (FUN_0040bfd0, niveau 0x80 = couleur pleine) : ses
/// lettres prennent la couleur `c`, chaque pixel garde sa couverture (alpha)
/// ; l'ombre et le reste de la page ne changent pas. Écart volontaire :
/// l'original recolore tout ce qui n'est pas transparent dans le rectangle du
/// mot (hauteur de l'interligne), ombre comprise. Avec MS Gothic les lettres
/// y tiennent ; avec des lettres lissées l'ombre rougie faisait du mot une
/// tache, et les jambages d'Arimo (g, p, y) dépassent le rectangle d'un ou
/// deux pixels, pris en haut par la ligne du dessus et laissés cyan en bas.
fn recolorer(s: &mut Surface, lettres: &[u32], c: u32) {
    for &k in lettres {
        if let Some(p) = s.px.get_mut(k as usize) {
            *p = (*p & 0xff00_0000) | (c & 0xff_ffff);
        }
    }
}

#[cfg(test)]
mod essais_recolorer {
    use super::*;

    /// Seuls les pixels du mot marqué et de la couleur des mots-clés passent
    /// au rouge, couverture gardée : ombre, autre mot-clé, lettre blanche
    /// posée sur le mot et vide ne changent pas.
    #[test]
    fn seules_les_lettres_du_mot() {
        let (_, y0, _, _) = FENETRE;
        let mut couche = Surface::new(LARGEUR, HAUTEUR, 0);
        let mut masque = Surface::new(LARGEUR, HAUTEUR, 0);
        let k = |i: i32| (y0 * LARGEUR + i) as usize;
        let cyan = 0x0000_ffff;
        couche.px[k(0)] = 0x8000_0000 | cyan; // lettre du mot 1, lissée
        masque.px[k(0)] = 0x8000_0001;
        couche.px[k(1)] = 0xc000_0000; // ombre posée sur une lettre du mot 1
        masque.px[k(1)] = 0xff00_0001;
        couche.px[k(2)] = 0xff00_0000 | cyan; // lettre du mot 2
        masque.px[k(2)] = 0xff00_0002;
        couche.px[k(3)] = 0xff_ffffff; // lettre blanche posée sur le mot 1
        masque.px[k(3)] = 0x4000_0001;
        let l = lettres_mot_cle(&couche, &masque, 1, cyan);
        assert_eq!(l, vec![k(0) as u32]);
        let avant = couche.clone();
        recolorer(&mut couche, &l, 0xff_0000);
        assert_eq!(couche.px[k(0)], 0x80ff_0000);
        for i in 1..5 {
            assert_eq!(couche.px[k(i)], avant.px[k(i)]);
        }
    }
}

/// Décalage de rangée des yeux et de la bouche selon f et g (FUN_00414dd0).
fn decalage_rangee(mode: i32, h: i32) -> i32 {
    match mode {
        1 | 6 => 2 * h,
        3 | 7 => h,
        _ => 0,
    }
}

/// FUN_004148c0 : corps (alpha), yeux et bouche (planche, clé desc[0]).
fn dessiner_perso(dst: &mut Surface, p: &Perso) {
    if let Some(c) = &p.corps {
        dst.fondre_alpha(p.x, p.y, c, 0, 0, c.l, c.h);
    }
    dessiner_yeux(dst, p, 0);
    dessiner_bouche(dst, p, 0);
}

fn dessiner_yeux(dst: &mut Surface, p: &Perso, rangee: i32) {
    let Some(f) = &p.feuille else { return };
    let d = p.desc;
    let sy = rangee * d[4] + decalage_rangee(p.f, d[4]);
    poser_opaque(dst, cle_de(d[0], f), p.x + d[1], p.y + d[2], f, p.yeux_x, sy, d[3], d[4]);
}

fn dessiner_bouche(dst: &mut Surface, p: &Perso, rangee: i32) {
    let Some(f) = &p.feuille else { return };
    let d = p.desc;
    let sy = p.bouche_y + rangee * d[8] + decalage_rangee(p.g, d[8]);
    poser_opaque(dst, cle_de(d[0], f), p.x + d[5], p.y + d[6], f, p.bouche_x, sy, d[7], d[8]);
}

#[allow(clippy::too_many_arguments)]
fn poser_opaque(dst: &mut Surface, cle: Option<u32>, x: i32, y: i32, src: &Surface, sx: i32, sy: i32, w: i32, h: i32) {
    match cle {
        Some(k) => dst.copier_cle(k, x, y, src, sx, sy, w, h),
        None => dst.copier(x, y, src, sx, sy, w, h),
    }
}

/// Comparaisons (FUN_004127d0) : 9 >, 10 >=, 11 <, 12 <=, 13 ==, 14 !=.
fn comparer(a: i32, op: i32, b: i32) -> bool {
    match op {
        9 => a > b,
        10 => a >= b,
        11 => a < b,
        12 => a <= b,
        13 => a == b,
        14 => a != b,
        _ => false,
    }
}

/// Calcul (FUN_00412720).
fn calculer(a: i32, op: i32, b: i32) -> i32 {
    match op {
        0 => a.wrapping_add(b),
        1 => a.wrapping_sub(b),
        2 => a.wrapping_mul(b),
        3 => {
            if b == 0 {
                0
            } else {
                a.wrapping_div(b)
            }
        }
        5 => a & b,
        6 => a | b,
        7 => a ^ b,
        8 => !b,
        _ => tronc(b),
    }
}

/// Un caractère Shift-JIS (page 932) vers Unicode.
pub fn decoder_sjis(b: &[u8]) -> char {
    let (s, _, _) = encoding_rs::SHIFT_JIS.decode(b);
    s.chars().next().unwrap_or('?')
}

/// FUN_00411970 : pourcentage des images de la galerie vues, arrondi vers
/// le bas, mais 1 dès qu'une image est vue.
pub fn pourcentage_images(vues: &[u8]) -> i32 {
    let n = vues.len() as i32;
    if n <= 0 {
        return 0;
    }
    let k = vues.iter().filter(|&&x| x != 0).count() as i32;
    let p = k * 100 / n;
    if p == 0 && k > 0 { 1 } else { p }
}

/// FUN_004119c0 : pourcentage des entrées de `table64` vues.
pub fn pourcentage_scenes(vues: &[u8]) -> i32 {
    let n = vues.len() as i32;
    if n <= 0 {
        return 0;
    }
    vues.iter().filter(|&&x| x != 0).count() as i32 * 100 / n
}

/// FUN_00405390 : rang de complétion d'après le pourcentage d'images vues
/// et le nombre de drapeaux de fin s[5..18] posés.
pub fn rang_completion(pc_images: i32, fins: usize) -> i32 {
    match pc_images {
        p if p >= 100 && fins >= 13 => 5,
        p if p >= 91 => 4,
        p if p >= 71 => 3,
        p if p >= 51 => 2,
        p if p >= 25 => 1,
        _ => 0,
    }
}
