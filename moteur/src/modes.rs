//! Modes du titre : galerie (EVENT GRAPHIC MODE), relecture des scènes
//! (SCENE REPLAY MODE) et salle de musique (MUSIC MODE), d'après
//! `P_GIRL.EXE` 1.01 (décompilation Ghidra, fiche du moteur).
//!
//! Le script prépare chaque mode puis appelle `appel_sys 1` (table 0x44ac48
//! → FUN_004021f0) avec r[0] = 2 (galerie), 3 (scènes) ou 5 (musique) :
//!
//! - FUN_00402240 : liste affichée, aucune scène lancée, état 0, puis
//!   FUN_00404f40(1) (effets arrêtés, personnages retirés, fenêtre de texte
//!   cachée, état durable remis à zéro sans couper la musique) ;
//! - galerie (FUN_00402270) et scènes (FUN_00402390) : pages de 25
//!   vignettes, dessinées une par image par un effet bloquant (types 0xe et
//!   0xf de la liste 0, rappels FUN_00403dc0 et FUN_004040d0). Vignette
//!   80 × 60 en (36 + 88 c, 36 + 68 l) ; image « pas vue » prise dans la
//!   partie 0 en (0xe0, 0x280). Vignettes : images `galerie + nb + i`
//!   (galerie) et `galerie + 2 nb + i` (scènes), moitié gauche normale,
//!   moitié droite survolée. Puis NEXT (-2), PREV (-1), RETURN (-3) en
//!   (487, 232 / 280 / 328), 112 × 40, et le numéro de page en (487, 36),
//!   source (0x180, 40 × page). Le tout devient un choix de type 4 fabriqué
//!   (FUN_00411b30, exécuté par le gestionnaire de l'op 0x18) ;
//! - musique (FUN_004024b0) : 16 titres 192 × 40 de la partie 0 (source
//!   (0, 40 i), survol (0xc0, 40 i)) en deux colonnes (x = 48 puis 252,
//!   y = 48 + 40 i), STOP (-4) en (487, 280), RETURN (-3) en (487, 328) ;
//!   dessinés d'un coup.
//!
//! Clic (FUN_00403770 → FUN_00402700 / FUN_004028d0) : -4 arrête la
//! musique, -3 quitte (vtable 0 = FUN_00401a20), -2 / -1 changent de page
//! (fond rétabli puis page redessinée) ; sinon galerie : l'image est
//! affichée en plein écran (état 8, FUN_00401e00, défilement de 4 px par
//! image des images plus larges ou plus hautes que l'écran, sauf la plage
//! d'images doubles 0x6c..0x6c + 0x70), un clic ramène à la liste
//! (FUN_004029d0) ; musique : le morceau est joué en boucle depuis le début
//! (FUN_00404f10) ; scènes : le pointeur du script passe au début du code
//! plus l'entrée de `table64` (FUN_004028d0), sans rien changer d'autre (ni g,
//! ni registres, ni pile). Le script de la scène teste r[0] == 3 et pose
//! jour, moment et musique ; `fin_rejeu 0` fond l'écran au noir, puis
//! `fin_rejeu 1` (vtable 0) ramène à la liste des scènes avec l'image 21.
//! Clic droit sur une liste, RETURN ou TITLE : retour à l'écran titre
//! (début du code + champ 0x74, r[0] = 0) ; TITLE pendant une image de la
//! galerie ou une scène rejouée ramène à la liste (FUN_00401a20).

use std::rc::Rc;

use super::{Attente, Audio, Canal, ChoixActif, Effet, Entree, HAUTEUR, Jeu, LARGEUR, Zone, effets};
use crate::image::Surface;

/// Vignettes par page (0x19).
const PAR_PAGE: i32 = 25;
/// Première vignette, pas entre deux colonnes et deux lignes, borne droite
/// (FUN_00403dc0 : x + 0x58 ; si x + 0x50 > 0x1dc, retour à 0x24 et
/// y + 0x44).
const VIGNETTE_X0: i32 = 0x24;
const VIGNETTE_PAS_X: i32 = 0x58;
const VIGNETTE_PAS_Y: i32 = 0x44;
const VIGNETTE_BORD: i32 = 0x1dc;
const VIGNETTE_L: i32 = 0x50;
const VIGNETTE_H: i32 = 0x3c;
/// Boutons de la partie 0 (FUN_00402a80) : 112 × 40, survol à +0x70.
const BOUTON_L: i32 = 0x70;
const BOUTON_H: i32 = 0x28;
const BOUTON_X: i32 = 0x1e7;
pub(crate) const STOP: i32 = -4;
pub(crate) const RETOUR: i32 = -3;
pub(crate) const SUIVANTE: i32 = -2;
pub(crate) const PRECEDENTE: i32 = -1;
/// Image de fond de la liste des scènes, rechargée à la fin d'une scène
/// rejouée (FUN_00401a20 : FUN_00409d00(…, 0x15)).
const FOND_SCENES: i32 = 0x15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Liste {
    Galerie,
    Scenes,
}

/// Page en cours de dessin (effet 0xe ou 0xf de la liste 0, bloquant) :
/// une vignette par image de 16 ms.
#[derive(Clone, Debug)]
pub(crate) struct DessinPage {
    liste: Liste,
    i: i32,
    fin: i32,
    x: i32,
    y: i32,
    zones: Vec<Zone>,
    normale: Surface,
    survol: Surface,
    derniere: Option<u32>,
}

/// Image de la galerie en plein écran (état 8, FUN_00401e00).
#[derive(Clone, Debug)]
pub(crate) struct Vue {
    pub(crate) image: i32,
    img: Rc<Surface>,
    /// Position de la source (`+0x33c`, `+0x344`).
    pub(crate) x: i32,
    pub(crate) y: i32,
    /// `+0x350` : défilement automatique, 1 vers la droite, 2 vers le bas,
    /// 0 arrêté (la souris a bougé).
    pub(crate) auto: i32,
    /// Image de la plage 0x6c..0x6c + 0x70 (fonds animés deux fois plus
    /// larges) : jamais défilée.
    double: bool,
    derniere: Option<u32>,
}

/// État des modes du titre (champs `param_1[1..3]`, `[0xc9..0xd4]` de
/// l'original).
#[derive(Clone, Debug, Default)]
pub(crate) struct Modes {
    /// `param_1[1]` : un mode a été ouvert depuis le titre.
    pub(crate) actif: bool,
    /// `param_1[2]` : la liste (ou la salle de musique) est affichée.
    pub(crate) liste: bool,
    /// `param_1[3]` : une scène rejouée est en cours (ses choix sautent
    /// normalement).
    pub(crate) rejeu: bool,
    pub(crate) page_galerie: i32,
    der_galerie: i32,
    pub(crate) page_scenes: i32,
    der_scenes: i32,
    pub(crate) vue: Option<Vue>,
    /// Scène lancée en dernier (rang dans `table64`), pour les essais.
    pub(crate) scene: Option<usize>,
    /// Morceau lancé en dernier dans la salle de musique.
    pub(crate) morceau: Option<i32>,
    /// Profondeur de la pile d'appels au lancement de la scène rejouée,
    /// rétablie au retour à la liste (écart volontaire, voir
    /// `mode_retour`).
    pub(crate) profondeur: usize,
}

impl Jeu {
    // ----- Entrée dans un mode (appel_sys 1, FUN_004021f0) -----

    /// `appel_sys 1` : rend faux si r[0] ne désigne aucun mode.
    pub(crate) fn mode_entrer(&mut self) -> bool {
        let r0 = self.r[0];
        if !matches!(r0, 2 | 3 | 5) {
            return false;
        }
        self.mode.actif = true;
        self.mode.vue = None;
        self.mode_liste_affichee();
        match r0 {
            2 => self.page_galerie(-1),
            3 => self.page_scenes(-1),
            _ => self.page_musique(),
        }
        true
    }

    /// FUN_00402240 : liste affichée, pas de scène, état 0, puis
    /// FUN_00404f40(1).
    fn mode_liste_affichee(&mut self) {
        self.mode.liste = true;
        self.mode.rejeu = false;
        self.attente = Attente::Rien;
        // Aucun point de reprise sur une liste : celui d'une scène rejouée
        // avant ne doit plus servir (changement de police, relecture E1).
        self.reprise = None;
        self.mode_reinit_affichage();
    }

    /// FUN_00404f40(1) : effets arrêtés (FUN_0040cbf0), éléments de choix
    /// remis à zéro (FUN_00411400), personnages retirés (vtable +4),
    /// fenêtre de texte cachée et page pleine (FUN_00411740(1)), couleur du
    /// texte rétablie, état durable remis à zéro (FUN_00411c60 : musique
    /// -1, bruitage en boucle -1, effet durable -1), saut arrêté. Avec 1,
    /// ni la musique ni les sons ne sont coupés.
    fn mode_reinit_affichage(&mut self) {
        self.effet = None;
        self.fond_anime = None;
        self.liste1 = effets::Liste1::default();
        self.horloge_liste1 = None;
        self.puce = None;
        self.puce_fin = false;
        self.vider_persos();
        self.nouvelle_page();
        self.texte.visible = false;
        self.texte.page_pleine = true;
        self.texte.couleur = 0xffffff;
        self.texte.mot_cle = false;
        self.texte.coupures_pc = None;
        self.texte.coupures.clear();
        self.pos_texte = 0;
        self.musique_index = -1;
        self.musique_drapeau = 0;
        self.son_boucle = -1;
        self.effet_durable = (-1, 0);
        self.saut = 0;
    }

    /// Partie 0 de l'en-tête (FUN_004118f0(0) → FUN_00412a40) : planche des
    /// titres de musique, boutons, numéros de page et vignette « pas vue ».
    fn partie0(&mut self) -> Rc<Surface> {
        let n = self.script.entete.img_parties();
        self.charger_image(n).unwrap_or_else(|| Rc::new(Surface::new(1, 1, 0)))
    }

    // ----- Pages de vignettes (FUN_00402270, FUN_00402390) -----

    /// Galerie, page `p` (p < 0 : première ouverture, page 0).
    pub(crate) fn page_galerie(&mut self, p: i32) {
        let nb = self.script.entete.nb_galerie().max(0);
        let p = if p < 0 {
            self.mode.der_galerie = nb / PAR_PAGE;
            0
        } else {
            p
        };
        self.mode.page_galerie = p;
        self.commencer_page(Liste::Galerie, p, nb);
    }

    /// Relecture des scènes, page `p`.
    pub(crate) fn page_scenes(&mut self, p: i32) {
        let nb = self.script.entete.nb_table64().max(0);
        let p = if p < 0 {
            self.mode.der_scenes = nb / PAR_PAGE;
            0
        } else {
            p
        };
        self.mode.page_scenes = p;
        self.commencer_page(Liste::Scenes, p, nb);
    }

    /// Fin commune de FUN_00402270 / FUN_00402390 : couches du choix et
    /// couche du texte vidées, effet de dessin créé (FUN_0040d2a0).
    fn commencer_page(&mut self, liste: Liste, p: i32, nb: i32) {
        // État rétabli (`+0x24` du gestionnaire de choix) : le choix de la
        // page précédente est abandonné.
        self.attente = Attente::Rien;
        self.texte.couche = Surface::new(LARGEUR, HAUTEUR, 0);
        self.texte.masque = Surface::new(LARGEUR, HAUTEUR, 0);
        let debut = p * PAR_PAGE;
        let fin = (debut + PAR_PAGE).min(nb);
        self.effet = Some(Effet::Page(Box::new(DessinPage {
            liste,
            i: debut,
            fin,
            x: VIGNETTE_X0,
            y: VIGNETTE_X0,
            zones: Vec::new(),
            normale: Surface::new(LARGEUR, HAUTEUR, 0),
            survol: Surface::new(LARGEUR, HAUTEUR, 0),
            derniere: None,
        })));
        self.mode.liste = true;
    }

    /// Une image de l'effet de dessin (FUN_00403dc0 / FUN_004040d0) : une
    /// vignette par période de 16 ms ; la dernière ajoute les boutons et
    /// lance le choix. Rend l'effet s'il n'est pas fini.
    pub(super) fn avancer_page(&mut self, mut d: Box<DessinPage>, maintenant: u32) -> Option<Box<DessinPage>> {
        if let Some(t) = d.derniere
            && maintenant.wrapping_sub(t) < effets::PERIODE_IMAGE
        {
            return Some(d);
        }
        d.derniere = Some(maintenant);
        let p0 = self.partie0();
        let h = &self.script.entete;
        let (g0, ng) = (h.galerie_debut(), h.nb_galerie());
        let i = d.i;
        let (vue, vignette, cible) = match d.liste {
            Liste::Galerie => (self.galerie_vue.get(i as usize).copied().unwrap_or(0) != 0, g0 + ng + i, g0 + i),
            Liste::Scenes => (
                self.scenes_vues.get(i as usize).copied().unwrap_or(0) != 0,
                g0 + 2 * ng + i,
                h.table64.get(i as usize).copied().unwrap_or(0),
            ),
        };
        let (x, y) = (d.x, d.y);
        if !vue {
            self.ecran.copier(x, y, &p0, 0xe0, 0x280, VIGNETTE_L, VIGNETTE_H);
        } else if let Some(v) = self.charger_image(vignette) {
            d.normale.copier(x, y, &v, 0, 0, VIGNETTE_L, VIGNETTE_H);
            d.survol.copier(x, y, &v, VIGNETTE_L, 0, VIGNETTE_L, VIGNETTE_H);
            self.ecran.copier(x, y, &v, 0, 0, VIGNETTE_L, VIGNETTE_H);
            d.zones.push(Zone { cible, rect: (x, y, VIGNETTE_L, VIGNETTE_H) });
        }
        d.x += VIGNETTE_PAS_X;
        if d.x + VIGNETTE_L > VIGNETTE_BORD {
            d.x = VIGNETTE_X0;
            d.y += VIGNETTE_PAS_Y;
        }
        d.i += 1;
        if d.i < d.fin {
            return Some(d);
        }
        let (page, der) = match d.liste {
            Liste::Galerie => (self.mode.page_galerie, self.mode.der_galerie),
            Liste::Scenes => (self.mode.page_scenes, self.mode.der_scenes),
        };
        let DessinPage { mut zones, mut normale, mut survol, .. } = *d;
        if page < der {
            self.bouton(&mut zones, &mut normale, &mut survol, &p0, SUIVANTE, 0xe8);
        }
        if page > 0 {
            self.bouton(&mut zones, &mut normale, &mut survol, &p0, PRECEDENTE, 0x118);
        }
        self.bouton(&mut zones, &mut normale, &mut survol, &p0, RETOUR, 0x148);
        self.lancer_choix_mode(zones, normale, survol, maintenant);
        // Numéro de page, après le choix (0x404080).
        self.ecran.copier(BOUTON_X, 0x24, &p0, 0x180, page * BOUTON_H, BOUTON_L, BOUTON_H);
        None
    }

    /// FUN_00402a80 : bouton `id` de la partie 0 (STOP, RETURN, NEXT, PREV)
    /// en (487, y), ajouté au choix et dessiné sur la scène.
    fn bouton(&mut self, zones: &mut Vec<Zone>, normale: &mut Surface, survol: &mut Surface, p0: &Surface, id: i32, y: i32) {
        let sy = match id {
            STOP => 0x280,
            RETOUR => 0x2a8,
            SUIVANTE => 0x2d0,
            _ => 0x2f8,
        };
        normale.copier(BOUTON_X, y, p0, 0, sy, BOUTON_L, BOUTON_H);
        survol.copier(BOUTON_X, y, p0, BOUTON_L, sy, BOUTON_L, BOUTON_H);
        self.ecran.copier(BOUTON_X, y, p0, 0, sy, BOUTON_L, BOUTON_H);
        zones.push(Zone { cible: id, rect: (BOUTON_X, y, BOUTON_L, BOUTON_H) });
    }

    /// Choix de type 4 fabriqué (FUN_00411b30 + gestionnaire de l'op 0x18) :
    /// sans délai, fenêtre de texte laissée telle quelle.
    fn lancer_choix_mode(&mut self, zones: Vec<Zone>, normale: Surface, survol: Surface, maintenant: u32) {
        let c = ChoixActif {
            zones,
            normale,
            survol,
            lettres: Vec::new(),
            survole: None,
            delai: 0,
            echeance: maintenant,
            cible_delai: -1,
            sur_texte: false,
            decalage: self.decalage(),
            carte: None,
        };
        self.attente = Attente::Choix(Box::new(c));
    }

    // ----- Salle de musique (FUN_004024b0) -----

    fn page_musique(&mut self) {
        let p0 = self.partie0();
        self.texte.couche = Surface::new(LARGEUR, HAUTEUR, 0);
        self.texte.masque = Surface::new(LARGEUR, HAUTEUR, 0);
        let mut normale = Surface::new(LARGEUR, HAUTEUR, 0);
        let mut survol = Surface::new(LARGEUR, HAUTEUR, 0);
        let mut zones = Vec::new();
        let (mut x, mut y) = (0x30, 0x30);
        for i in 0..16 {
            let sy = i * 0x28;
            normale.copier(x, y, &p0, 0, sy, 0xc0, 0x28);
            survol.copier(x, y, &p0, 0xc0, sy, 0xc0, 0x28);
            self.ecran.copier(x, y, &p0, 0, sy, 0xc0, 0x28);
            zones.push(Zone { cible: i, rect: (x, y, 0xc0, 0x28) });
            y += 0x28;
            if i == 7 {
                x = 0xfc;
                y = 0x30;
            }
        }
        self.bouton(&mut zones, &mut normale, &mut survol, &p0, STOP, 0x118);
        self.bouton(&mut zones, &mut normale, &mut survol, &p0, RETOUR, 0x148);
        let t = self.systeme.maintenant;
        self.lancer_choix_mode(zones, normale, survol, t);
    }

    // ----- Clic dans un mode (FUN_00403770) -----

    /// Clic sur l'élément `cible` d'un choix en mode r[0] = 2, 3 ou 5. Rend
    /// le choix s'il reste affiché.
    pub(super) fn clic_mode(&mut self, c: Box<ChoixActif>, cible: i32, maintenant: u32, audio: &mut dyn Audio) {
        let r0 = self.r[0];
        if r0 == 3 && self.mode.rejeu {
            // Choix d'une scène rejouée : saut normal (case 0).
            self.fin_choix_saut(cible, audio);
            return;
        }
        match cible {
            STOP if r0 != 3 => {
                // FUN_00408670 : arrêt immédiat.
                audio.musique_arreter();
                self.attente = Attente::Choix(c);
            }
            RETOUR => {
                self.attente = Attente::Choix(c);
                self.mode_retour(audio);
            }
            SUIVANTE | PRECEDENTE => {
                // Fond rétabli (surface +0xc8), puis page voisine.
                let (page, der) = if r0 == 3 { (self.mode.page_scenes, self.mode.der_scenes) } else { (self.mode.page_galerie, self.mode.der_galerie) };
                let p = if cible == SUIVANTE { if page < der { page + 1 } else { page } } else if page > 0 { page - 1 } else { page };
                if p != page {
                    let xy = self.fond_xy;
                    self.dessiner_fond(xy);
                }
                if r0 == 3 {
                    self.page_scenes(p);
                } else {
                    self.page_galerie(p);
                }
            }
            _ if r0 == 2 => {
                self.attente = Attente::Choix(c);
                self.galerie_montrer(cible, maintenant);
            }
            _ if r0 == 5 => {
                self.attente = Attente::Choix(c);
                self.musique_salle(cible, audio);
            }
            _ if r0 == 3 => {
                if !self.scene_lancer(cible) {
                    self.attente = Attente::Choix(c);
                }
            }
            _ => self.attente = Attente::Choix(c),
        }
    }

    /// FUN_00404f10(n, 1) : le morceau n de la liste MIDI, en boucle, depuis
    /// le début même s'il jouait déjà (le numéro de morceau courant n'est
    /// pas tenu, contrairement à l'op 0x10).
    fn musique_salle(&mut self, n: i32, audio: &mut dyn Audio) {
        let Some(nom) = self.script.entete.midi.get(n.max(0) as usize).cloned().filter(|_| n >= 0) else {
            return;
        };
        match self.fichier_jeu(&nom).map(std::fs::read) {
            Some(Ok(o)) => {
                audio.musique_jouer(&o, true);
                audio.musique_volume(self.cb_musique(self.reglages.volume_musique));
                self.mode.morceau = Some(n);
            }
            _ => self.erreur(format!("musique {nom} introuvable ou illisible")),
        }
    }

    /// FUN_00402700, galerie : l'image `n` en plein écran (état 8).
    fn galerie_montrer(&mut self, n: i32, maintenant: u32) {
        let Some(img) = self.charger_image(n) else { return };
        let h = &self.script.entete;
        let (d0, dn) = (h.champ(0x6c), h.champ(0x70));
        let double = d0 >= 0 && dn >= 1 && n >= d0 && n < d0 + dn;
        let auto = if double {
            0
        } else if LARGEUR < img.l {
            1
        } else if HAUTEUR < img.h {
            2
        } else {
            0
        };
        self.mode.liste = false;
        let _ = maintenant;
        self.mode.vue = Some(Vue { image: n, img, x: 0, y: 0, auto, double, derniere: None });
    }

    /// FUN_004028d0 : la scène commence à `debut du code + decalage`, rien
    /// d'autre n'est préparé (r[0] vaut 3, g, registres et pile restent
    /// ce qu'ils sont). Ajouts du moteur réécrit : la cible doit être une
    /// entrée de `table64` du script chargé (sinon rien ne se passe et la
    /// liste reste affichée : un décalage d'un autre script ferait sortir
    /// du code, relecture E1) ; la profondeur de la pile est notée pour le
    /// retour à la liste (relecture E2) ; le point de reprise est effacé
    /// (seul un point pris dans la scène même peut servir). Rend faux si la
    /// scène n'est pas lancée.
    fn scene_lancer(&mut self, decalage: i32) -> bool {
        let Some(k) = self.script.entete.table64.iter().position(|&o| o == decalage) else {
            self.journal.non_geree(format!("scène hors de la table : 0x{decalage:x}"), self.decalage());
            return false;
        };
        let cible = self.script.entete.debut_code + decalage.max(0) as usize;
        if self.index_absolu(cible).is_none() {
            self.journal.non_geree(format!("scène hors d'un début d'élément : 0x{decalage:x}"), self.decalage());
            return false;
        }
        self.mode.scene = Some(k);
        self.mode.profondeur = self.pile.len();
        self.reprise = None;
        self.aller_a(cible);
        self.attente = Attente::Rien;
        self.mode.liste = false;
        self.mode.rejeu = true;
        true
    }

    // ----- Image de la galerie en plein écran (état 8, FUN_00401e00) -----

    /// Une image de l'état 8 : clic (gauche ou droit) = retour à la liste ;
    /// défilement des images plus grandes que l'écran.
    pub(crate) fn avancer_vue(&mut self, maintenant: u32, e: &Entree) {
        let tactile = self.systeme.tactile;
        let Some(v) = &mut self.mode.vue else { return };
        if e.clic || e.clic_droit {
            // FUN_004029d0 : retour à la liste, survol effacé.
            self.mode.vue = None;
            self.mode.liste = true;
            if let Attente::Choix(c) = &mut self.attente {
                c.survole = None;
            }
            return;
        }
        let (w, h) = (v.img.l, v.img.h);
        // Ajout du moteur réécrit : la molette (glisser au doigt) fait
        // défiler une image trop grande, 30 px par cran.
        if e.molette != 0 && !v.double {
            v.auto = 0;
            let d = -e.molette * 30;
            if w > LARGEUR {
                v.x = (v.x + d).clamp(0, LARGEUR.min(w - LARGEUR));
            } else if h > HAUTEUR {
                v.y = (v.y + d).clamp(0, HAUTEUR.min(h - HAUTEUR));
            }
        }
        // Un pas de 4 px par image de 16 ms (FUN_0040f720 : 16 ms au moins
        // par image), quelle que soit la fréquence de l'écran.
        let Some(t0) = v.derniere else {
            v.derniere = Some(maintenant);
            return;
        };
        let pas = maintenant.wrapping_sub(t0) / effets::PERIODE_IMAGE;
        if pas == 0 {
            return;
        }
        v.derniere = Some(t0.wrapping_add(pas * effets::PERIODE_IMAGE));
        if v.double {
            return;
        }
        let (mx, my) = e.souris;
        // Au doigt, la « souris » reste où le doigt s'est levé : seul le
        // défilement automatique compte.
        let bords = !tactile;
        for _ in 0..pas.min(60) {
            if w > LARGEUR {
                if bords && mx < 0x50 && v.auto == 0 {
                    v.x = (v.x - 4).max(0);
                } else if (bords && LARGEUR - 0x50 < mx) || v.auto == 1 {
                    v.x = (v.x + 4).min(LARGEUR);
                }
            } else if h > HAUTEUR {
                if bords && my < 0x50 && v.auto == 0 {
                    v.y = (v.y - 4).max(0);
                } else if (bords && HAUTEUR - 0x50 < my) || v.auto == 2 {
                    v.y = (v.y + 4).min(HAUTEUR);
                }
            }
        }
        // FUN_00415d90 : la souris a bougé, le défilement automatique cesse.
        if e.mouvement {
            v.auto = 0;
        }
    }

    // ----- Fin de rejeu et retour (op 0x0d, vtable 0 = FUN_00401a20) -----

    /// `fin_rejeu n` en mode r[0] ≠ 0 : n = 0 fond l'écran au noir (le fond
    /// devient noir, fondu de 3000 ms mis à l'échelle) ; sinon vtable 0.
    pub(crate) fn fin_rejeu(&mut self, n: i8, maintenant: u32, audio: &mut dyn Audio) {
        if n == 0 {
            let noir = Surface::new(LARGEUR, HAUTEUR, 0xff00_0000);
            self.image_fond = Rc::new(noir.clone());
            let d = self.duree_effet(3000);
            if d == 0 {
                self.ecran = noir;
            } else {
                self.effet = Some(Effet::Fondu { avant: self.ecran.clone(), apres: noir, debut: maintenant, duree: d });
            }
        } else {
            self.mode_retour(audio);
        }
    }

    /// Vtable 0 (FUN_00401a20) : TITLE, RETURN, clic droit sur une liste,
    /// `fin_rejeu 1`. Liste affichée (ou aucun mode) : retour au titre.
    /// Image de la galerie : retour à la liste. Scène rejouée : liste des
    /// scènes, image 21, musique, voix et bruitages coupés.
    pub(crate) fn mode_retour(&mut self, audio: &mut dyn Audio) {
        if !self.mode.actif || self.mode.liste {
            self.retour_titre(audio);
            return;
        }
        match self.r[0] {
            2 => {
                self.mode.vue = None;
                self.mode.liste = true;
                if let Attente::Choix(c) = &mut self.attente {
                    c.survole = None;
                }
            }
            3 => {
                // Écart volontaire avec l'original : une scène quittée par
                // TITLE ou Retour au milieu d'un sous-programme y laissait
                // son adresse de retour ; après 9 interruptions de ce genre
                // dans une même visite de la liste, « pile d'appel pleine »
                // (relecture E2). La pile revient à sa profondeur du
                // lancement (une scène finie normalement l'a déjà).
                let p = self.mode.profondeur;
                self.pile.truncate(p);
                let img = self.charger_image(FOND_SCENES).unwrap_or_else(|| Rc::new(Surface::new(LARGEUR, HAUTEUR, 0xff00_0000)));
                self.image_fond = img;
                self.fond_courant = (true, FOND_SCENES);
                self.fond_xy = (0, 0);
                self.dessiner_fond((0, 0));
                audio.musique_arreter();
                audio.arreter(Canal::Voix);
                audio.arreter(Canal::Son);
                self.video = None;
                audio.arreter(Canal::Video);
                self.mode_liste_affichee();
                let p = self.mode.page_scenes;
                self.page_scenes(p);
            }
            _ => {
                // Ajout du moteur réécrit : l'original ne fait rien ici
                // (r[0] changé pendant une scène), ce qui laisserait le
                // joueur sans issue ; retour au titre.
                self.retour_titre(audio);
            }
        }
    }

    // ----- Changement de script dans un mode (OPTION, police latine) -----

    /// Suite de `changer_script` quand un mode du titre est ouvert
    /// (relecture E1). Le jeu n'est pas repris au dernier point de reprise
    /// d'une partie (il n'y en a pas dans un mode, et le restaurer ferait
    /// sortir du mode) : le mode reste tel quel et seules les positions
    /// (pointeur, adresses de retour) passent dans le nouveau script par
    /// leurs ancres. Liste des scènes : la page est redessinée, ses cibles
    /// étant des décalages de `table64` propres à chaque script.
    ///
    /// Pendant une scène rejouée, la page en cours repart de son début, prise
    /// au point de reprise de la scène elle-même (effacé au lancement de
    /// chaque scène) : les deux scripts ne coupent pas les lignes au même
    /// endroit, seul un début de page a la même ancre dans les deux. Le mode
    /// est gardé.
    pub(crate) fn mode_changer_script(
        &mut self,
        texte: Option<String>,
        pc: crate::reprise::Ancre,
        pile: &[crate::reprise::Ancre],
        audio: &mut dyn Audio,
    ) -> Result<(), String> {
        if self.mode.rejeu
            && let Some(t) = texte
        {
            let l = self.lire_reprise(&t).map_err(|e| e.to_string())?;
            self.retirer_lignes_rejouees();
            let mode = std::mem::take(&mut self.mode);
            let m = self.temps_jeu();
            self.restaurer(&l.reprise, m, audio);
            self.mode = mode;
            return Ok(());
        }
        let (pc, pile) = {
            let r = self.rangs();
            let pos = |a| r.elem(a).map(|(e, _)| e).map_err(|e| e.to_string());
            (pos(pc)?, pile.iter().map(|&a| pos(a)).collect::<Result<Vec<_>, _>>()?)
        };
        self.pc = pc;
        self.pile = pile;
        self.pos_texte = 0;
        self.texte.coupures_pc = None;
        self.texte.coupures.clear();
        self.reprise = None;
        if self.r[0] == 3 && self.mode.liste && self.mode.vue.is_none() {
            let xy = self.fond_xy;
            self.dessiner_fond(xy);
            let p = self.mode.page_scenes;
            self.page_scenes(p);
        }
        Ok(())
    }

    /// Un mode du titre est-il ouvert (liste, image ou scène rejouée) ?
    pub fn en_mode(&self) -> bool {
        self.mode.actif && matches!(self.r[0], 2 | 3 | 5)
    }

    /// La liste (ou la salle de musique) attend un choix : un clic droit
    /// ramène au titre (FUN_00403770).
    pub(crate) fn liste_en_attente(&self) -> bool {
        self.en_mode() && self.mode.liste && self.mode.vue.is_none() && matches!(self.attente, Attente::Choix(_))
    }

    // ----- Accès pour les essais et les captures -----

    /// Zones du choix affiché : (cible, rectangle).
    pub fn zones_choix(&self) -> Vec<(i32, (i32, i32, i32, i32))> {
        match &self.attente {
            Attente::Choix(c) => c.zones.iter().map(|z| (z.cible, z.rect)).collect(),
            _ => Vec::new(),
        }
    }

    /// Image de la galerie affichée en plein écran, et sa position.
    pub fn vue_galerie(&self) -> Option<(i32, i32, i32)> {
        self.mode.vue.as_ref().map(|v| (v.image, v.x, v.y))
    }

    /// Liste ou salle de musique affichée et prête (dessin fini).
    pub fn liste_mode_prete(&self) -> bool {
        self.liste_en_attente()
    }

    /// Une scène rejouée est en cours : rang dans `table64`.
    pub fn scene_rejouee(&self) -> Option<usize> {
        if self.en_mode() && self.mode.rejeu { self.mode.scene } else { None }
    }

    /// Page de la galerie et de la liste des scènes.
    pub fn pages_modes(&self) -> (i32, i32) {
        (self.mode.page_galerie, self.mode.page_scenes)
    }

    /// Images et scènes vues (données globales), pour les essais.
    pub fn marquer_vus(&mut self, images: &[usize], scenes: &[usize]) {
        for &i in images {
            if let Some(v) = self.galerie_vue.get_mut(i) {
                *v = 1;
            }
        }
        for &i in scenes {
            if let Some(v) = self.scenes_vues.get_mut(i) {
                *v = 1;
            }
        }
    }

    /// Morceau lancé en dernier dans la salle de musique (-1 aucun).
    pub fn morceau_salle(&self) -> Option<i32> {
        self.mode.morceau
    }

    /// Composition d'une image de la galerie en plein écran.
    pub(crate) fn composer_vue(&mut self) -> bool {
        let Some(v) = &self.mode.vue else { return false };
        let (img, x, y) = (v.img.clone(), v.x, v.y);
        self.sortie.px.fill(0xff00_0000);
        self.sortie.copier(0, 0, &img, x, y, LARGEUR, HAUTEUR);
        true
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::jeu::{AudioMuet, Reglages};

    /// État d'entrée d'une scène rejouée (FUN_004028d0) et retour à la
    /// liste (`fin_rejeu 1`, FUN_00401a20), sur le vrai script (`PG_JEU`).
    #[test]
    fn etat_d_entree_d_une_scene_rejouee() {
        let Some(d) = std::env::var_os("PG_JEU") else {
            eprintln!("PG_JEU non défini : test sauté");
            return;
        };
        let police = crate::police::Police::trouver(None, 22.0).expect("police");
        let mut j = Jeu::ouvrir(std::path::Path::new(&d), police, Reglages { auto: true, ..Reglages::default() }).unwrap();
        let mut a = AudioMuet::default();
        // Comme le titre : r[0] = 3, une adresse de retour sur la pile,
        // quelques variables modifiées par une scène rejouée avant.
        j.pile.push(7);
        j.g[40] = 12;
        j.r[0] = 3;
        j.r[6] = 99;
        j.scenes_vues.iter_mut().for_each(|v| *v = 1);
        assert!(j.mode_entrer());
        assert!(j.mode.actif && j.mode.liste && !j.mode.rejeu);
        assert!(matches!(j.effet, Some(Effet::Page(_))), "page dessinée par un effet bloquant");
        let (g, r, pile) = (j.g.clone(), j.r, j.pile.clone());
        let off = j.script.entete.table64[5];
        // Une cible qui n'est pas une entrée de la table ne lance rien.
        assert!(!j.scene_lancer(off + 1));
        assert!(!j.mode.rejeu && j.mode.liste);
        assert!(j.scene_lancer(off));
        assert_eq!(j.decalage(), off as usize, "pointeur = début du code + table64[5]");
        assert_eq!(j.g, g, "g inchangé");
        assert_eq!(j.r, r, "registres inchangés (r[0] = 3)");
        assert_eq!(j.pile, pile, "pile inchangée (adresse de retour du titre)");
        assert!(matches!(j.attente, Attente::Rien));
        assert!(j.mode.rejeu && !j.mode.liste);
        assert_eq!(j.scene_rejouee(), Some(5));
        // fin_rejeu 0 : fond noir ; fin_rejeu 1 : liste des scènes, même page.
        j.mode.page_scenes = 1;
        j.fin_rejeu(0, 0, &mut a);
        assert_eq!(j.image_fond.get(0, 0) & 0xff_ffff, 0);
        j.fin_rejeu(1, 0, &mut a);
        assert!(j.mode.liste && !j.mode.rejeu);
        assert_eq!(j.fond_courant, (true, FOND_SCENES));
        assert!(matches!(j.effet, Some(Effet::Page(_))));
        assert_eq!(j.mode.page_scenes, 1);
        assert_eq!(j.r[0], 3);
        // Liste affichée : TITLE (vtable 0) ramène au titre.
        j.mode_retour(&mut a);
        assert!(!j.mode.actif);
        assert_eq!(j.r[0], 0);
        assert_eq!(j.decalage(), j.script.entete.champ(0x74) as usize);
    }

    /// Fond introuvable (FUN_00413600) : FUN_00412e70 est appelée après le
    /// chargement, réussi ou non : r[1] = image (et marque dans la galerie
    /// si l'image en fait partie).
    #[test]
    fn fond_introuvable_pose_r1() {
        let Some(d) = std::env::var_os("PG_JEU") else {
            eprintln!("PG_JEU non défini : test sauté");
            return;
        };
        let police = crate::police::Police::trouver(None, 22.0).expect("police");
        let mut j = Jeu::ouvrir(std::path::Path::new(&d), police, Reglages { auto: true, ..Reglages::default() }).unwrap();
        use crate::script::Val;
        j.r[1] = -5;
        j.cmd_fond([Val::Cg(60_000), Val::Imm(0), Val::Imm(0), Val::Imm(0), Val::Imm(0)], 0);
        assert_eq!(j.r[1], 60_000);
        assert!(j.reprise.is_some(), "point de reprise pris");
    }
}
