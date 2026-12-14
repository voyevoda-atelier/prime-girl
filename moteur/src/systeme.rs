//! Menus système, sauvegardes et données globales, d'après `P_GIRL.EXE` 1.01.
//!
//! - **Barre de menus** (fausse barre de titre, FUN_00406320) : visible quand
//!   la souris est dans les 38 pixels du haut (hauteur du menu + de la barre
//!   de titre Windows) depuis au moins une seconde ; un clic dans cette zone
//!   la montre aussitôt (écran tactile). Boutons de l'image 9 (table
//!   0x438c40, enregistrements de 14 entiers commençant par 1 et -1 : survol
//!   = source décalée d'une largeur, désactivé = de deux) : LOAD, SAVE,
//!   OPTION, VOLUME, GAME INFO., TITLE (retour au titre ; sans confirmation
//!   à la souris, comme l'original, avec une confirmation ajoutée au doigt),
//!   réduire, plein écran, fermer (confirmation de sortie).
//! - **LOAD / SAVE** (FUN_00405490, image 10), **OPTION** (FUN_00405970,
//!   image 11), **VOLUME** (FUN_00405b40, image 12), **GAME INFO**
//!   (FUN_00405d50, image 13) : positions relevées dans le code.
//! - **LOG** (FUN_004116a0) et **SKIP** (FUN_00402ed0) : boutons de la
//!   fenêtre de texte. Le LOG du moteur réécrit garde plus de 16 lignes et se
//!   fait défiler (molette, flèches) ; un clic le referme, comme l'original.
//! - **Clic droit** (FUN_004110f0) : cache la fenêtre de texte ; un clic la
//!   rétablit. Il referme aussi un menu (table 0x8531b8 : annuler).
//! - **Confirmations** (MessageBox Oui/Non de l'original) dessinées par le
//!   moteur : charger (toujours), écraser (emplacement occupé), quitter ;
//!   plus, au doigt seulement, TITLE (ajout du moteur réécrit).
//!
//! Sauvegardes : format texte du moteur réécrit (voir `reprise.rs`), un
//! fichier par emplacement (`emplacement-NN.txt`) et un fichier de données
//! globales (`systeme.txt` : variables s, texte lu, images et scènes vues,
//! réglages), dans le dossier `Reglages::sauvegardes` donné par la
//! plateforme. L'original range tout dans `P_GIRL.sav` (0x8000 octets :
//! partie système de 0x2800, puis 16 emplacements de 0x580) ; il n'est ni
//! lu ni écrit.

use std::path::{Path, PathBuf};

use super::{Attente, Audio, Canal, Entree, Jeu, Reglages, pourcentage_images, rang_completion};
use crate::chaines::{Chaines, DateHeure};
use crate::image::colorref;
use crate::police::Police;

/// Demandes du moteur à la plateforme (vidées à chaque image).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Demande {
    Quitter,
    PleinEcran(bool),
    Reduire,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Confirm {
    Charger(usize),
    Ecraser(usize),
    Quitter,
    /// TITLE au doigt : retour au titre (sans confirmation dans l'original,
    /// ajoutée sur écran tactile, où un appui malheureux perdrait la partie
    /// non sauvegardée).
    Titre,
}

#[derive(Clone, Debug)]
enum Dlg {
    Charger,
    Sauver,
    Options(Box<Reglages>),
    Volume(Box<Reglages>),
    Info,
    Log { haut: usize },
    Confirmer(Confirm, Option<Box<Dlg>>),
    Avis(String, Option<Box<Dlg>>),
}

/// Emplacement lu sur le disque : bon (jour et créneau du jeu, date réelle,
/// texte complet), ou abîmé (incomplet, version inconnue, valeur hors des
/// bornes) — montré comme tel, jamais chargé.
#[derive(Clone, Debug)]
enum Emplacement {
    Bon { jour: i32, creneau: i32, date: DateHeure },
    Abime(crate::reprise::Erreur),
}

/// Versions des fichiers de sauvegarde que ce moteur sait lire. La version
/// 2 (13/12/2026) finit par une ligne `fin` ; la version 1 n'en a pas, mais
/// sa dernière ligne (`boutons-menu`, trois nombres) est exigée.
const VERSION_FICHIERS: i32 = 2;

pub struct Systeme {
    pub chaines: Chaines,
    /// Date et heure locales, fournies par la plateforme (sinon UTC).
    pub horloge: Option<Box<dyn Fn() -> DateHeure>>,
    pub demandes: Vec<Demande>,
    /// Les fichiers de sauvegarde sont-ils utilisables ? (faux si le
    /// dossier n'a pas pu être créé : LOAD et SAVE restent désactivés).
    pub stockage_ok: bool,
    /// Script latin (traduction) : textes des menus du moteur en anglais.
    pub latin: bool,
    /// Le correctif fournit-il les deux scripts (libre et coupé à 40) ?
    /// Sinon le choix de police à chasse fixe ou proportionnelle ne change
    /// que l'avance des caractères.
    pub deux_scripts: bool,
    /// Écran tactile (Android) : zones de la barre de menus agrandies,
    /// boutons réduire et plein écran retirés, un appui hors de la barre la
    /// referme sans avancer le texte.
    pub tactile: bool,
    barre: bool,
    barre_depuis: u32,
    dlg: Option<Dlg>,
    souris: (i32, i32),
    survol: Option<i32>,
    emplacements: Vec<Option<Emplacement>>,
    pub texte_cache: bool,
    souris_vue: bool,
    police_ui: Option<Police>,
    empreinte_globale: u64,
    /// `systeme.txt` ou `systeme.bak` présent mais illisible (droits,
    /// erreur d'entrée-sortie) : la progression n'est plus écrite de la
    /// session, pour ne pas remplacer ce qu'on n'a pas pu lire.
    global_bloque: bool,
    derniere_verif: u32,
    pub maintenant: u32,
    /// Horloge du jeu suspendue pendant un menu (relecture R7) : durée
    /// cumulée des pauses, et début de la pause en cours.
    pause_cumul: u32,
    pause_depuis: Option<u32>,
    /// Réglage `proportionnel` lu dans `systeme.txt`, réécrit tel quel par
    /// une session japonaise.
    proportionnel_fichier: Option<bool>,
    /// LOG mis en page, gardé tant que l'historique et la police ne
    /// changent pas : (clé, lignes).
    cache_log: std::cell::RefCell<Option<(CleLog, std::rc::Rc<Vec<(bool, Vec<u8>)>>)>>,
}

/// Ce dont dépend la mise en page du LOG.
type CleLog = (u64, usize, bool, bool, u64);

impl Default for Systeme {
    fn default() -> Self {
        Systeme {
            chaines: Chaines::default(),
            horloge: None,
            demandes: Vec::new(),
            stockage_ok: false,
            latin: false,
            deux_scripts: false,
            tactile: false,
            barre: false,
            barre_depuis: 0,
            dlg: None,
            souris: (0, 0),
            survol: None,
            emplacements: vec![None; NB_EMPLACEMENTS],
            texte_cache: false,
            souris_vue: false,
            police_ui: None,
            empreinte_globale: 0,
            global_bloque: false,
            derniere_verif: 0,
            maintenant: 0,
            pause_cumul: 0,
            pause_depuis: None,
            proportionnel_fichier: None,
            cache_log: Default::default(),
        }
    }
}

pub const NB_EMPLACEMENTS: usize = 16;
const BARRE_H: i32 = 38;
/// Barre de menus (0x438c40) : id, source x, y, destination x, y, l, h.
const BARRE: [(i32, i32, i32, i32, i32, i32, i32); 9] = [
    (30, 0, 57, 16, 22, 48, 12),
    (31, 0, 69, 68, 22, 48, 12),
    (32, 144, 57, 120, 22, 48, 12),
    (33, 144, 69, 172, 22, 48, 12),
    (34, 240, 57, 224, 22, 72, 12),
    (35, 336, 69, 576, 22, 48, 12),
    (36, 528, 57, 574, 2, 14, 14),
    (37, 556, 57, 592, 2, 14, 14),
    (38, 612, 57, 610, 2, 14, 14),
];
/// OPTION (0x438738) : id, source x, y (image 11), destination x, y, l, h.
const OPTION: [(i32, i32, i32, i32, i32, i32, i32); 13] = [
    (0, 0, 353, 292, 133, 72, 20),
    (1, 0, 373, 372, 133, 72, 20),
    (2, 0, 393, 212, 199, 72, 20),
    (3, 0, 413, 292, 199, 72, 20),
    (4, 0, 433, 372, 199, 72, 20),
    (5, 0, 393, 212, 265, 72, 20),
    (6, 0, 413, 292, 265, 72, 20),
    (7, 0, 433, 372, 265, 72, 20),
    (8, 0, 453, 292, 361, 72, 20),
    (9, 0, 473, 372, 361, 72, 20),
    (10, 172, 379, 220, 335, 16, 14),
    (11, 144, 353, 338, 400, 43, 13),
    (12, 144, 366, 396, 400, 43, 13),
];
/// VOLUME (0x438a10) : id, source x, y (image 12), destination x, y, l, h.
const VOLUME: [(i32, i32, i32, i32, i32, i32, i32); 10] = [
    (16, 328, 0, 225, 187, 20, 194),
    (17, 348, 0, 300, 187, 20, 194),
    (18, 348, 0, 378, 187, 20, 194),
    (19, 348, 0, 456, 187, 20, 194),
    (20, 0, 421, 219, 403, 40, 18),
    (21, 0, 421, 297, 403, 40, 18),
    (22, 0, 421, 375, 403, 40, 18),
    (23, 0, 421, 453, 403, 40, 18),
    (24, 0, 408, 378, 455, 43, 13),
    (25, 86, 408, 436, 455, 43, 13),
];
/// Zones LOG et SKIP de la fenêtre de texte (table 0x4386a0).
const ZONE_LOG: (i32, i32, i32, i32) = (608, 380, 32, 50);
const ZONE_SKIP: (i32, i32, i32, i32) = (608, 430, 32, 50);
/// Boîte de confirmation dessinée par le moteur (remplace MessageBox).
const BOITE: (i32, i32, i32, i32) = (110, 170, 420, 140);
const OUI: (i32, i32, i32, i32) = (BOITE.0 + 110, BOITE.1 + 100, 80, 24);
const NON: (i32, i32, i32, i32) = (BOITE.0 + 230, BOITE.1 + 100, 80, 24);

fn dans(m: (i32, i32), r: (i32, i32, i32, i32)) -> bool {
    m.0 >= r.0 && m.0 < r.0 + r.2 && m.1 >= r.1 && m.1 < r.1 + r.3
}

fn zone_emplacement(k: usize) -> (i32, i32, i32, i32) {
    (117, 78 + 21 * k as i32, 421, 19)
}

const ANNULER_LS: (i32, i32, i32, i32) = (477, 420, 43, 13);
const ANNULER_INFO: (i32, i32, i32, i32) = (393, 445, 43, 13);

/// Position du curseur d'un volume (0..100) sur sa glissière de 194 px.
fn pos_curseur(v: i32) -> i32 {
    (100 - v.clamp(0, 100)) * (194 - 11) / 100
}

impl Jeu {
    // ----- Démarrage, données globales -----

    /// Prépare les menus : chaînes (exécutable, puis table du correctif pour
    /// une traduction) et données globales lues dans le dossier des
    /// sauvegardes. À appeler une fois après `ouvrir` et le choix de la
    /// police.
    pub fn preparer_systeme(&mut self) {
        let latin = self.script_latin();
        self.systeme.latin = latin;
        if let Some(exe) = self.fichier_jeu("P_GIRL.EXE") {
            match Chaines::depuis_exe(&exe) {
                Ok(c) => self.systeme.chaines = c,
                Err(e) => self.erreur(format!("chaînes de l'exécutable : {e}")),
            }
        }
        if latin && let Some(d) = self.reglages.correctif.clone() {
            let t = d.join("chaines.tsv");
            if t.exists()
                && let Err(e) = self.systeme.chaines.completer(&t)
            {
                self.erreur(e);
            }
            self.systeme.deux_scripts = d.join("p_girl.scr").exists() && d.join("p_girl-40.scr").exists();
        }
        self.systeme.stockage_ok = match &self.reglages.sauvegardes {
            Some(d) => std::fs::create_dir_all(d).is_ok(),
            None => false,
        };
        self.lire_global();
        self.lire_emplacements();
        self.systeme.empreinte_globale = crate::exe::fnv1a64(self.texte_global().as_bytes());
    }

    fn chemin(&self, nom: &str) -> Option<PathBuf> {
        if !self.systeme.stockage_ok {
            return None;
        }
        self.reglages.sauvegardes.as_ref().map(|d| d.join(nom))
    }

    /// Données globales en texte (`systeme.txt`), terminées par `fin`.
    fn texte_global(&self) -> String {
        use crate::reprise::liste;
        let bits = |v: &[u8]| v.iter().map(|&x| if x != 0 { '1' } else { '0' }).collect::<String>();
        let r = &self.reglages;
        let mut t = format!("# PRIME GIRL, moteur réécrit : données globales\nversion {VERSION_FICHIERS}\n");
        t += &format!("s {}\n", liste(&self.s));
        t += &format!("lu {}\n", bits(&self.lu));
        t += &format!("galerie {}\n", bits(&self.galerie_vue));
        t += &format!("scenes {}\n", bits(&self.scenes_vues));
        t += &format!("delai-texte {}\n", r.delai_texte);
        t += &format!("vitesse-effets {}\n", r.vitesse_effets);
        t += &format!("volumes {} {} {} {}\n", r.volume_general, r.volume_musique, r.volume_voix, r.volume_son);
        t += &format!("muets {}\n", liste(&r.muets.map(|m| m as i32)));
        t += &format!("gras {}\nombre {}\nplein-ecran {}\n", r.gras as u8, r.ombre as u8, r.plein_ecran as u8);
        // Police de la traduction : réglage d'une session anglaise, gardé
        // tel quel par une session japonaise (qui ne l'emploie pas).
        let prop = if self.systeme.latin { Some(r.latin_proportionnel) } else { self.systeme.proportionnel_fichier };
        if let Some(p) = prop {
            t += &format!("proportionnel {}\n", p as u8);
        }
        t += "fin\n";
        t
    }

    /// Lit `systeme.txt` ; s'il est abîmé (incomplet, illisible, version
    /// inconnue), il est mis de côté sous un autre nom (jamais écrasé) et la
    /// copie `systeme.bak` est lue à sa place. Si aucune n'est bonne, le jeu
    /// part de zéro mais le dit (avis à l'écran) : rien n'est remis à zéro en
    /// silence.
    fn lire_global(&mut self) {
        let Some(p) = self.chemin("systeme.txt") else { return };
        let bak = p.with_extension("bak");
        let principal = match lire_si_present(&p) {
            Ok(o) => o,
            Err(e) => return self.bloquer_global(&p, e),
        };
        if let Err(e) = lire_si_present(&bak) {
            return self.bloquer_global(&bak, e);
        }
        let essai = principal.as_deref().map(|o| self.analyser_global(o));
        match essai {
            Some(Ok(g)) => {
                self.appliquer_global(g);
                return;
            }
            None => {
                // Pas de fichier : première partie, ou fichier perdu.
                if !bak.exists() {
                    return;
                }
            }
            Some(Err(_)) => {}
        }
        let mut avis = Vec::new();
        if let Some(Err(e)) = &essai {
            let mis = mettre_de_cote(&p);
            eprintln!("[moteur] systeme.txt abîmé ({e}) ; mis de côté : {}", mis.as_ref().map(|m| m.display().to_string()).unwrap_or_else(|e| e.clone()));
            if let Ok(m) = &mis {
                avis.push(m.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            }
        }
        let secours = std::fs::read(&bak).ok().map(|o| self.analyser_global(&o));
        match secours {
            Some(Ok(g)) => {
                eprintln!("[moteur] données globales reprises de systeme.bak");
                self.appliquer_global(g);
                // Réécrit aussitôt un systeme.txt complet.
                self.systeme.empreinte_globale = 0;
                self.ecrire_global();
            }
            other => {
                if let Some(Err(e)) = other {
                    // Mis de côté lui aussi : la prochaine écriture le
                    // remplacerait (relecture, suggestion 4).
                    let mis = mettre_de_cote(&bak);
                    eprintln!(
                        "[moteur] systeme.bak abîmé aussi ({e}) ; mis de côté : {}",
                        mis.as_ref().map(|m| m.display().to_string()).unwrap_or_else(|e| e.clone())
                    );
                    if let Ok(m) = &mis {
                        avis.push(m.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                    }
                }
                let (fr, en) = match avis.as_slice() {
                    [n] => (
                        format!("Fichier de progression abîmé, gardé sous le nom\n{n}.\nImages vues, fins et réglages repartent de zéro."),
                        format!("The progress file was damaged; it was kept as\n{n}.\nSeen images, endings and settings start afresh."),
                    ),
                    [n, m, ..] => (
                        format!("Fichiers de progression abîmés, gardés sous les noms\n{n} et {m}.\nImages vues, fins et réglages repartent de zéro."),
                        format!("The progress files were damaged; they were kept as\n{n} and {m}.\nSeen images, endings and settings start afresh."),
                    ),
                    [] => (
                        "Fichier de progression absent ou abîmé.\nImages vues, fins et réglages repartent de zéro.".to_string(),
                        "The progress file is missing or damaged.\nSeen images, endings and settings start afresh.".to_string(),
                    ),
                };
                let msg = if self.systeme.latin { en } else { fr };
                self.systeme.dlg = Some(Dlg::Avis(msg, None));
            }
        }
    }

    /// Analyse stricte de `systeme.txt` : version connue, `fin` en dernière
    /// ligne (version 2), variables s et bits de longueur exacte.
    fn analyser_global(&self, octets: &[u8]) -> Result<Global, crate::reprise::Erreur> {
        use crate::reprise::{Erreur, champs, entiers};
        let texte = std::str::from_utf8(octets).map_err(|_| Erreur::new("fichier illisible (UTF-8)", "unreadable file (UTF-8)"))?;
        let ch = champs(texte);
        let version = verifier_version(&ch)?;
        let illisible = |k: &str| Erreur::new(format!("champ « {k} » illisible"), format!("unreadable field \"{k}\""));
        let bits = |k: &str, v: &str, n: usize| -> Result<Vec<u8>, Erreur> {
            let v = v.trim();
            if v.len() != n || !v.bytes().all(|c| c == b'0' || c == b'1') {
                return Err(illisible(k));
            }
            Ok(v.bytes().map(|c| (c == b'1') as u8).collect())
        };
        let n = |k: &str, v: &str| -> Result<i32, Erreur> { v.trim().parse::<i32>().map_err(|_| illisible(k)) };
        let mut g = Global { reglages: self.reglages.clone(), ..Global::default() };
        let mut vus = std::collections::HashSet::new();
        for (k, v) in ch {
            if k != "version" && !vus.insert(k) {
                return Err(Erreur::new(format!("champ « {k} » répété"), format!("field \"{k}\" repeated")));
            }
            let r = &mut g.reglages;
            match k {
                "s" => {
                    let x = entiers(v).map_err(|_| illisible(k))?;
                    if x.len() != self.s.len() {
                        return Err(illisible(k));
                    }
                    g.s = x;
                }
                "lu" => g.lu = bits(k, v, self.lu.len())?,
                "galerie" => g.galerie = bits(k, v, self.galerie_vue.len())?,
                "scenes" => g.scenes = bits(k, v, self.scenes_vues.len())?,
                "delai-texte" => r.delai_texte = n(k, v)?.clamp(0, 2) as u32,
                "vitesse-effets" => r.vitesse_effets = n(k, v)?.clamp(1, 3) as u32,
                "volumes" => {
                    let x = entiers(v).map_err(|_| illisible(k))?;
                    if x.len() != 4 {
                        return Err(illisible(k));
                    }
                    (r.volume_general, r.volume_musique, r.volume_voix, r.volume_son) =
                        (x[0].clamp(0, 100), x[1].clamp(0, 100), x[2].clamp(0, 100), x[3].clamp(0, 100));
                }
                "muets" => {
                    let x = entiers(v).map_err(|_| illisible(k))?;
                    if x.len() != 4 {
                        return Err(illisible(k));
                    }
                    for (d, m) in r.muets.iter_mut().zip(x) {
                        *d = m != 0;
                    }
                }
                "gras" => r.gras = n(k, v)? != 0,
                "ombre" => r.ombre = n(k, v)? != 0,
                "plein-ecran" => r.plein_ecran = n(k, v)? != 0,
                "proportionnel" => g.proportionnel = Some(n(k, v)? != 0),
                _ => {}
            }
        }
        for k in ["s", "lu", "galerie", "scenes"] {
            if !vus.contains(k) {
                return Err(Erreur::new(format!("fichier incomplet (champ « {k} » absent)"), format!("incomplete file (field \"{k}\" missing)")));
            }
        }
        let _ = version;
        Ok(g)
    }

    fn appliquer_global(&mut self, g: Global) {
        self.s = g.s;
        self.lu = g.lu;
        self.galerie_vue = g.galerie;
        self.scenes_vues = g.scenes;
        let latin_prop = self.reglages.latin_proportionnel;
        self.reglages = Reglages { latin_proportionnel: latin_prop, ..g.reglages };
        self.systeme.proportionnel_fichier = g.proportionnel;
        if self.systeme.latin
            && let Some(p) = g.proportionnel
        {
            self.reglages.latin_proportionnel = p;
        }
    }

    /// Fichier de progression présent mais illisible : on le dit, et on
    /// n'écrit plus la progression de la session (elle le remplacerait).
    fn bloquer_global(&mut self, p: &Path, e: std::io::Error) {
        eprintln!("[moteur] {} illisible ({e}) : progression non écrite pendant cette session", p.display());
        self.systeme.global_bloque = true;
        let nom = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let msg = if self.systeme.latin {
            format!("The progress file {nom} could not be read
({e}).
Progress will not be saved this session,
so that the file is not overwritten.")
        } else {
            format!("Le fichier de progression {nom} n'a pas pu être lu
({e}).
La progression ne sera pas écrite de la session,
pour ne pas le remplacer.")
        };
        self.systeme.dlg = Some(Dlg::Avis(msg, None));
    }

    /// Écrit les données globales si elles ont changé : `systeme.txt`
    /// d'abord (fichier temporaire synchronisé puis renommé), relu ; puis
    /// seulement s'il se relit à l'identique, la copie `systeme.bak`. Un
    /// `systeme.bak` qui contient des images, scènes ou lignes vues absentes
    /// du nouveau contenu est d'abord mis de côté (`systeme-ancien-N.txt`) :
    /// une copie plus riche n'est jamais remplacée par une plus pauvre.
    /// Une coupure laisse toujours au moins une copie entière.
    pub fn ecrire_global(&mut self) {
        if self.systeme.global_bloque {
            return;
        }
        let t = self.texte_global();
        let h = crate::exe::fnv1a64(t.as_bytes());
        if h == self.systeme.empreinte_globale {
            return;
        }
        let Some(p) = self.chemin("systeme.txt") else { return };
        if let Err(e) = ecrire_atomique(&p, &t) {
            return self.erreur(e);
        }
        match std::fs::read(&p) {
            Ok(o) if o == t.as_bytes() => {}
            Ok(_) => return self.erreur(format!("{} : relu différent de ce qui a été écrit", p.display())),
            Err(e) => return self.erreur(format!("{} : relecture impossible ({e})", p.display())),
        }
        let bak = p.with_extension("bak");
        if let Ok(Some(o)) = lire_si_present(&bak)
            && let Ok(ancien) = self.analyser_global(&o)
            && self.plus_pauvre_que(&ancien)
        {
            match mettre_de_cote_sous(&bak, "systeme-ancien") {
                Ok(m) => eprintln!("[moteur] systeme.bak plus riche que la progression écrite : gardé sous {}", m.display()),
                Err(e) => return self.erreur(e),
            }
        }
        match ecrire_atomique(&bak, &t) {
            Ok(()) => self.systeme.empreinte_globale = h,
            Err(e) => self.erreur(e),
        }
    }

    /// Vrai si `ancien` a des lignes lues, images ou scènes vues que la
    /// progression en mémoire n'a pas.
    fn plus_pauvre_que(&self, ancien: &Global) -> bool {
        let manque = |a: &[u8], n: &[u8]| a.iter().zip(n).any(|(&x, &y)| x != 0 && y == 0);
        manque(&ancien.lu, &self.lu) || manque(&ancien.galerie, &self.galerie_vue) || manque(&ancien.scenes, &self.scenes_vues)
    }

    /// Relit la liste des emplacements ; chacun est analysé en entier (un
    /// fichier abîmé est montré comme tel dans LOAD et SAVE).
    pub fn lire_emplacements(&mut self) {
        for k in 0..NB_EMPLACEMENTS {
            self.systeme.emplacements[k] = self
                .chemin(&nom_emplacement(k))
                .and_then(|p| std::fs::read(p).ok())
                .map(|o| match self.analyser_emplacement(&o) {
                    Ok((jour, creneau, date, _)) => Emplacement::Bon { jour, creneau, date },
                    Err(e) => Emplacement::Abime(e),
                });
        }
    }

    /// Analyse complète d'un fichier d'emplacement : version, `fin`, puis
    /// point de reprise relu comme au chargement. Rend le jour et le créneau
    /// du jeu (g[0], g[2]) et la date réelle, pour le libellé.
    fn analyser_emplacement(&self, octets: &[u8]) -> Result<(i32, i32, DateHeure, String), crate::reprise::Erreur> {
        use crate::reprise::{Erreur, champs, entiers};
        let texte = std::str::from_utf8(octets).map_err(|_| Erreur::new("fichier illisible (UTF-8)", "unreadable file (UTF-8)"))?;
        let ch = champs(texte);
        verifier_version(&ch)?;
        let lecture = self.lire_reprise(texte)?;
        let g = &lecture.reprise.g;
        let mut date = DateHeure::default();
        if let Some((_, v)) = ch.iter().find(|(k, _)| *k == "date")
            && let Ok(x) = entiers(v)
            && x.len() == 6
        {
            date = DateHeure { an: x[0], mois: x[1], jour: x[2], heure: x[3], minute: x[4], seconde: x[5] };
        }
        Ok((g.first().copied().unwrap_or(0), g.get(2).copied().unwrap_or(0), date, texte.to_string()))
    }

    /// Sauvegarde le dernier point de reprise dans l'emplacement `k`
    /// (FUN_00411fc0) : jour et créneau du jeu, date réelle. Le fichier
    /// finit par `fin` ; il est écrit à côté, synchronisé, puis renommé.
    pub fn sauver_emplacement(&mut self, k: usize) -> Result<(), crate::reprise::Erreur> {
        use crate::reprise::Erreur;
        // Aucune sauvegarde ne doit naître d'un mode du titre (SAVE y est
        // déjà coupé ; garde pour tout autre appelant, relecture).
        if self.en_mode() {
            return Err(Erreur::new("pas de sauvegarde dans un mode du titre", "the game cannot be saved here"));
        }
        let rep = self.reprise.clone().ok_or_else(|| Erreur::new("aucun point de reprise", "nothing to save yet"))?;
        let d = self.systeme.horloge.as_ref().map(|h| h()).unwrap_or_else(DateHeure::utc);
        let jour = rep.g.first().copied().unwrap_or(0);
        let creneau = rep.g.get(2).copied().unwrap_or(0);
        let libelle = self.systeme.chaines.libelle(jour, creneau, &d);
        let mut t = format!("# PRIME GIRL, moteur réécrit : emplacement de sauvegarde\nversion {VERSION_FICHIERS}\n");
        // Libellé pour qui lit le fichier ; l'écran le recompose dans la
        // langue courante (relecture R9).
        t += &format!("libelle {}\n", libelle.replace('\n', " "));
        t += &format!("date {} {} {} {} {} {}\n", d.an, d.mois, d.jour, d.heure, d.minute, d.seconde);
        t += &self.ecrire_reprise(&rep);
        t += "fin\n";
        let p = self.chemin(&nom_emplacement(k)).ok_or_else(|| Erreur::new("dossier des sauvegardes indisponible", "the save folder is not available"))?;
        ecrire_atomique(&p, &t).map_err(|e| Erreur::new(e.clone(), e))?;
        self.systeme.emplacements[k] = Some(Emplacement::Bon { jour, creneau, date: d });
        self.ecrire_global();
        Ok(())
    }

    /// Charge l'emplacement `k` (FUN_00411f30 puis FUN_004064f0). Rend
    /// `Ok(true)` si la sauvegarde vient d'un script aux commandes
    /// différentes (positions prises par les ancres, à signaler).
    pub fn charger_emplacement(&mut self, k: usize, audio: &mut dyn Audio) -> Result<bool, crate::reprise::Erreur> {
        use crate::reprise::Erreur;
        // Relu sur le disque au moment de charger : le fichier a pu changer.
        let p = self.chemin(&nom_emplacement(k)).ok_or_else(|| Erreur::new("dossier des sauvegardes indisponible", "the save folder is not available"))?;
        let octets = std::fs::read(&p).map_err(|_| Erreur::new("emplacement vide", "this save slot is empty"))?;
        self.charger_octets(&octets, audio)
    }

    /// Données globales telles qu'elles seraient écrites (essais).
    pub fn texte_donnees_globales(&self) -> String {
        self.texte_global()
    }

    /// Octets du fichier de l'emplacement `k` (essais).
    pub fn octets_emplacement(&self, k: usize) -> Result<Vec<u8>, String> {
        let p = self.chemin(&nom_emplacement(k)).ok_or("dossier des sauvegardes indisponible")?;
        std::fs::read(&p).map_err(|e| format!("{} : {e}", p.display()))
    }

    /// Données globales copiées d'une autre machine (essais de rechargement
    /// comparés à la partie continue).
    pub fn copier_globales(&mut self, autre: &Jeu) {
        self.s = autre.s.clone();
        self.lu = autre.lu.clone();
        self.scenes_vues = autre.scenes_vues.clone();
        self.galerie_vue = autre.galerie_vue.clone();
    }

    /// Charge un fichier d'emplacement donné en octets (voir
    /// `charger_emplacement`).
    pub fn charger_octets(&mut self, octets: &[u8], audio: &mut dyn Audio) -> Result<bool, crate::reprise::Erreur> {
        let (_, _, _, texte) = self.analyser_emplacement(octets)?;
        let lecture = self.lire_reprise(&texte)?;
        let t = self.temps_jeu();
        // L'original vide le LOG au chargement (relecture R6).
        self.historique.clear();
        self.restaurer(&lecture.reprise, t, audio);
        // FUN_004064f0 : SAVE et TITLE actifs après un chargement.
        self.boutons_menu[0] = 1;
        self.boutons_menu[2] = 1;
        self.appliquer_volumes(audio);
        Ok(lecture.autre_script)
    }

    /// À appeler par la plateforme avant de quitter.
    pub fn fermer(&mut self) {
        self.ecrire_global();
    }

    // ----- Entrées -----

    /// Menus système : rend l'entrée à transmettre au jeu (sans ses clics
    /// s'ils ont servi aux menus), ou `None` si le jeu est en pause (menu
    /// ouvert).
    pub(crate) fn entree_systeme(&mut self, t: u32, e: &Entree, audio: &mut dyn Audio) -> Option<Entree> {
        let neutre = Entree { souris: e.souris, mouvement: e.mouvement, ..Entree::default() };
        self.systeme.maintenant = t;
        self.systeme.souris = e.souris;
        if e.mouvement || e.clic {
            self.systeme.souris_vue = true;
        }
        if t.wrapping_sub(self.systeme.derniere_verif) >= 1000 {
            self.systeme.derniere_verif = t;
            self.ecrire_global();
        }
        if self.reglages.auto {
            // Essais des modes du titre : Retour et clic droit sur une liste.
            if (e.retour && self.en_mode()) || (e.clic_droit && self.liste_en_attente()) {
                self.mode_retour(audio);
                return Some(neutre);
            }
            return Some(*e);
        }
        if e.quitter && !matches!(self.systeme.dlg, Some(Dlg::Confirmer(Confirm::Quitter, _))) {
            let avant = self.systeme.dlg.take().map(Box::new);
            self.systeme.dlg = Some(Dlg::Confirmer(Confirm::Quitter, avant));
            return None;
        }
        if self.systeme.dlg.is_some() {
            self.entree_dialogue(e, audio);
            return None;
        }
        if e.retour && self.en_mode() {
            // Retour d'Android dans un mode du titre : comme TITLE (vtable
            // 0) ; une vidéo d'une scène rejouée s'arrête avec elle.
            self.systeme.barre = false;
            self.mode_retour(audio);
            return Some(neutre);
        }
        if self.video.is_some() {
            return Some(*e);
        }
        // Fenêtre de texte cachée par le clic droit : un clic la rétablit.
        if self.systeme.texte_cache {
            if e.clic || e.clic_droit {
                self.systeme.texte_cache = false;
            }
            return Some(neutre);
        }
        // Barre de menus. Au doigt, un appui dans la bande sur une zone de
        // choix (deux lieux de la carte commencent sous la bande) choisit au
        // lieu d'ouvrir la barre : la barre reste accessible par le reste de
        // la bande.
        let sur_choix = self.systeme.tactile && !self.systeme.barre && self.zone_choix_sous(e.souris);
        let haut = self.systeme.souris_vue && e.souris.1 < BARRE_H && e.souris.1 >= 0 && !sur_choix;
        if !haut {
            let ouverte = self.systeme.barre;
            self.systeme.barre = false;
            if ouverte && e.clic && self.systeme.tactile {
                // Au doigt, l'appui qui referme la barre n'avance pas le texte.
                self.systeme.barre_depuis = t;
                return Some(neutre);
            }
        } else if !self.systeme.barre
            && ((!self.systeme.tactile && t.wrapping_sub(self.systeme.barre_depuis) >= 1000) || e.clic)
        {
            // Au doigt, pas de survol : seul un appui dans la bande la montre
            // (le doigt levé laisse la « souris » où il était).
            self.systeme.barre = true;
            if e.clic {
                return Some(neutre);
            }
        }
        if self.systeme.barre {
            // En ordre inverse : au doigt, la zone de « fermer » passe avant
            // celle de TITLE qu'elle recouvre.
            self.systeme.survol = BARRE
                .iter()
                .rev()
                .find(|b| dans(e.souris, self.zone_barre(b)) && self.bouton_actif(b.0))
                .map(|b| b.0);
            if e.clic_droit {
                self.systeme.barre = false;
                return Some(neutre);
            }
            if e.clic {
                if let Some(id) = self.systeme.survol {
                    self.action_barre(id, audio);
                }
                return if self.systeme.dlg.is_some() { None } else { Some(neutre) };
            }
            return Some(neutre);
        }
        self.systeme.survol = None;
        if self.mode.vue.is_some() {
            // Image de la galerie (état 8) : clic gauche ou droit ramène à
            // la liste (FUN_00401e00).
            return Some(*e);
        }
        if e.clic_droit && self.liste_en_attente() {
            // FUN_00403770 : clic droit sur une liste du titre (r[0] ≠ 0,
            // état ≠ 8, liste affichée) → vtable 0, retour au titre.
            self.mode_retour(audio);
            return Some(neutre);
        }
        if e.saut_tout != self.saut_tout {
            self.saut_tout = e.saut_tout && !self.texte_instant;
            if self.saut_tout {
                audio.arreter(Canal::Voix);
            }
        }
        let en_choix = matches!(self.attente, Attente::Choix(_));
        if self.texte.visible && self.interface.is_some() {
            if e.clic && dans(e.souris, ZONE_LOG) {
                self.systeme.dlg = Some(Dlg::Log { haut: usize::MAX });
                return None;
            }
            if e.clic && !en_choix && dans(e.souris, ZONE_SKIP) {
                // FUN_00402ed0 : bascule, impossible en texte instantané ;
                // coupe la voix et les bruitages.
                if !self.texte_instant {
                    self.saut = (self.saut == 0) as i32;
                    if self.saut != 0 {
                        audio.arreter(Canal::Voix);
                        audio.arreter(Canal::Son);
                    }
                }
                return Some(neutre);
            }
        }
        if e.molette > 0 && !en_choix && self.texte.visible {
            self.systeme.dlg = Some(Dlg::Log { haut: usize::MAX });
            return None;
        }
        if e.clic_droit {
            if self.texte.visible {
                self.systeme.texte_cache = true;
            }
            return Some(neutre);
        }
        Some(*e)
    }

    /// Ligne d'emplacement de LOAD / SAVE ; au doigt, les 2 px entre deux
    /// lignes sont partagés pour qu'aucun appui ne tombe dans le vide.
    fn doigt_emplacement(&self, k: usize) -> (i32, i32, i32, i32) {
        let (x, y, w, h) = zone_emplacement(k);
        if self.systeme.tactile { (x, y - 1, w, h + 2) } else { (x, y, w, h) }
    }

    /// Le point est-il dans une zone du choix affiché (lieu de carte,
    /// mot-clé, option) ?
    fn zone_choix_sous(&self, m: (i32, i32)) -> bool {
        match &self.attente {
            Attente::Choix(c) => c.zones.iter().any(|z| dans(m, z.rect)),
            _ => false,
        }
    }

    fn x_bouton(&self, b: &(i32, i32, i32, i32, i32, i32, i32)) -> i32 {
        if b.0 == 37 && self.reglages.plein_ecran { 584 } else { b.3 }
    }

    /// Zone cliquable d'un bouton de la barre. Au doigt (`tactile`), les
    /// boutons de la rangée prennent toute la hauteur de la barre (38 px au
    /// lieu de 12) et les intervalles entre eux ; « fermer » garde le coin
    /// en haut à droite.
    fn zone_barre(&self, b: &(i32, i32, i32, i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
        if !self.systeme.tactile {
            return (self.x_bouton(b), b.4, b.5, b.6);
        }
        match b.0 {
            36 | 37 => (0, 0, 0, 0),
            38 => (600, 0, 40, 18),
            _ => (b.3 - 2, 0, b.5 + 4, BARRE_H),
        }
    }

    /// Zone d'un petit bouton agrandie au doigt (`tactile`) : au moins
    /// 48 × 24 px du jeu, centrée sur le bouton (OK et Cancel font 43 × 13,
    /// soit 2 mm de haut sur l'écran extérieur du téléphone pliant essayé). Les boutons voisins
    /// des menus de l'original restent séparés.
    fn doigt(&self, r: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
        if !self.systeme.tactile {
            return r;
        }
        let (l, h) = (r.2.max(48), r.3.max(24));
        (r.0 - (l - r.2) / 2, r.1 - (h - r.3) / 2, l, h)
    }

    /// Un menu, la barre ou le texte caché attend-il une réponse ? La
    /// touche Retour d'Android les referme (clic droit) ; sinon elle propose
    /// de quitter.
    pub fn retour_referme(&self) -> bool {
        self.systeme.dlg.is_some() || self.systeme.barre || self.systeme.texte_cache
    }

    /// La touche Retour d'Android doit-elle agir sur un mode du titre
    /// (`Entree::retour`) plutôt que proposer de quitter ?
    pub fn retour_mode(&self) -> bool {
        self.en_mode()
    }

    fn bouton_actif(&self, id: i32) -> bool {
        match id {
            36 | 37 => !self.systeme.tactile,
            // LOAD et SAVE : le script les coupe avant chaque mode du titre ;
            // le moteur les tient coupés jusqu'au retour au titre, même si
            // une scène rejouée les rallumait (aucune sauvegarde ne doit
            // naître d'un rejeu).
            30 => self.boutons_menu[1] != 0 && self.systeme.stockage_ok && !self.en_mode(),
            31 => self.boutons_menu[0] != 0 && self.systeme.stockage_ok && self.reprise.is_some() && !self.en_mode(),
            35 => self.boutons_menu[2] != 0,
            _ => true,
        }
    }

    fn action_barre(&mut self, id: i32, audio: &mut dyn Audio) {
        self.systeme.barre = false;
        match id {
            30 => {
                self.lire_emplacements();
                self.systeme.dlg = Some(Dlg::Charger);
            }
            31 => {
                self.lire_emplacements();
                self.systeme.dlg = Some(Dlg::Sauver);
            }
            32 => self.systeme.dlg = Some(Dlg::Options(Box::new(self.reglages.clone()))),
            33 => self.systeme.dlg = Some(Dlg::Volume(Box::new(self.reglages.clone()))),
            34 => self.systeme.dlg = Some(Dlg::Info),
            35 => {
                // WM_COMMAND 2007 → FUN_00401a20 : retour au titre, sans
                // confirmation dans l'original ; au doigt, confirmation.
                // Dans un mode du titre, rien à perdre : image ou scène
                // rejouée → liste, liste → titre (`modes.rs`).
                if self.en_mode() {
                    self.ecrire_global();
                    self.mode_retour(audio);
                } else if self.systeme.tactile {
                    self.systeme.dlg = Some(Dlg::Confirmer(Confirm::Titre, None));
                } else {
                    self.aller_au_titre(audio);
                }
            }
            36 => self.systeme.demandes.push(Demande::Reduire),
            37 => {
                self.reglages.plein_ecran = !self.reglages.plein_ecran;
                self.systeme.demandes.push(Demande::PleinEcran(self.reglages.plein_ecran));
            }
            38 => self.systeme.dlg = Some(Dlg::Confirmer(Confirm::Quitter, None)),
            _ => {}
        }
        self.systeme.barre_depuis = self.systeme.maintenant;
    }

    fn aller_au_titre(&mut self, audio: &mut dyn Audio) {
        self.ecrire_global();
        self.retour_titre(audio);
        self.systeme.texte_cache = false;
    }

    fn fermer_dialogue(&mut self) {
        self.systeme.dlg = None;
        self.systeme.survol = None;
        self.systeme.barre = false;
        self.systeme.barre_depuis = self.systeme.maintenant;
    }

    fn entree_dialogue(&mut self, e: &Entree, audio: &mut dyn Audio) {
        let m = e.souris;
        let Some(dlg) = self.systeme.dlg.clone() else { return };
        match dlg {
            Dlg::Charger | Dlg::Sauver => {
                let charger = matches!(dlg, Dlg::Charger);
                let survol = (0..NB_EMPLACEMENTS)
                    .find(|&k| dans(m, self.doigt_emplacement(k)) && (!charger || self.systeme.emplacements[k].is_some()))
                    .map(|k| k as i32)
                    .or(dans(m, self.doigt(ANNULER_LS)).then_some(-1));
                self.systeme.survol = survol;
                if e.clic_droit {
                    self.fermer_dialogue();
                } else if e.clic {
                    match survol {
                        Some(-1) => self.fermer_dialogue(),
                        Some(k) => {
                            let k = k as usize;
                            if charger && let Some(Emplacement::Abime(err)) = &self.systeme.emplacements[k] {
                                // Fichier abîmé : jamais chargé, le joueur
                                // voit pourquoi.
                                let msg = self.message_inutilisable(err);
                                self.systeme.dlg = Some(Dlg::Avis(msg, Some(Box::new(dlg))));
                                return;
                            }
                            let c = if charger {
                                Some(Confirm::Charger(k))
                            } else if self.systeme.emplacements[k].is_some() {
                                Some(Confirm::Ecraser(k))
                            } else {
                                None
                            };
                            match c {
                                Some(c) => self.systeme.dlg = Some(Dlg::Confirmer(c, Some(Box::new(dlg)))),
                                None => self.faire_sauvegarde(k),
                            }
                        }
                        None => {}
                    }
                }
            }
            Dlg::Confirmer(c, avant) => {
                self.systeme.survol = if dans(m, OUI) {
                    Some(1)
                } else if dans(m, NON) {
                    Some(0)
                } else {
                    None
                };
                let oui = e.clic && dans(m, OUI);
                let non = e.clic_droit || (e.clic && dans(m, NON));
                if oui {
                    match c {
                        Confirm::Charger(k) => {
                            self.fermer_dialogue();
                            match self.charger_emplacement(k, audio) {
                                Err(err) => {
                                    let msg = self.message_inutilisable(&err);
                                    self.lire_emplacements();
                                    self.systeme.dlg = Some(Dlg::Avis(msg, None));
                                }
                                Ok(true) => {
                                    // Relecture R8 : script d'une autre version.
                                    let msg = if self.systeme.latin {
                                        "This save was made with another version of the script.\nIt was loaded at the nearest matching point;\nif anything looks wrong, load an earlier save."
                                    } else {
                                        "Sauvegarde faite avec une autre version du script.\nElle est reprise au point correspondant ;\nen cas d'anomalie, charger une sauvegarde plus ancienne."
                                    };
                                    self.systeme.dlg = Some(Dlg::Avis(msg.into(), None));
                                }
                                Ok(false) => {}
                            }
                        }
                        Confirm::Ecraser(k) => self.faire_sauvegarde(k),
                        Confirm::Titre => {
                            self.fermer_dialogue();
                            self.aller_au_titre(audio);
                        }
                        Confirm::Quitter => {
                            self.ecrire_global();
                            self.systeme.demandes.push(Demande::Quitter);
                            self.systeme.dlg = avant.map(|b| *b);
                        }
                    }
                } else if non {
                    self.systeme.dlg = avant.map(|b| *b);
                    self.systeme.survol = None;
                }
            }
            Dlg::Avis(_, avant) => {
                if e.clic || e.clic_droit {
                    self.systeme.dlg = avant.map(|b| *b);
                    if self.systeme.dlg.is_none() {
                        self.fermer_dialogue();
                    }
                }
            }
            Dlg::Log { haut } => {
                if e.clic || e.clic_droit {
                    self.fermer_dialogue();
                    return;
                }
                if e.molette != 0 {
                    let n = self.lignes_log().len();
                    let page = LOG_LIGNES;
                    let max = n.saturating_sub(page);
                    let h = haut.min(max) as i64 - e.molette as i64 * 3;
                    let h = h.clamp(0, max as i64) as usize;
                    // Molette vers le bas au bout : referme le LOG.
                    let fin = e.molette < 0 && haut.min(max) == max;
                    self.systeme.dlg = if fin { None } else { Some(Dlg::Log { haut: h }) };
                }
            }
            Dlg::Info => {
                self.systeme.survol = dans(m, self.doigt(ANNULER_INFO)).then_some(12);
                if e.clic_droit || (e.clic && dans(m, self.doigt(ANNULER_INFO))) {
                    self.fermer_dialogue();
                }
            }
            Dlg::Options(mut r) => {
                let survol = OPTION.iter().find(|w| dans(m, self.doigt((w.3, w.4, w.5, w.6)))).map(|w| w.0);
                self.systeme.survol = survol;
                if e.clic_droit {
                    self.fermer_dialogue();
                    return;
                }
                if !e.clic {
                    return;
                }
                match survol {
                    Some(0) => r.plein_ecran = false,
                    Some(1) => r.plein_ecran = true,
                    Some(k @ 2..=4) => r.vitesse_effets = (k - 1) as u32,
                    Some(k @ 5..=7) => r.delai_texte = (k - 5) as u32,
                    Some(8) => r.gras = !r.gras,
                    Some(9) => r.ombre = !r.ombre,
                    Some(10) => {
                        if self.systeme.latin {
                            r.latin_proportionnel = !r.latin_proportionnel;
                        }
                    }
                    Some(11) => {
                        self.fermer_dialogue();
                        self.appliquer_reglages(*r, audio);
                        return;
                    }
                    Some(12) => {
                        self.fermer_dialogue();
                        return;
                    }
                    _ => {}
                }
                self.systeme.dlg = Some(Dlg::Options(r));
            }
            Dlg::Volume(avant) => {
                // Au doigt, les glissières sont saisies 10 px de chaque côté.
                let marge = |id: i32| if self.systeme.tactile && (16..=19).contains(&id) { 10 } else { 0 };
                let survol = VOLUME.iter().find(|w| dans(m, self.doigt((w.3 - marge(w.0), w.4, w.5 + 2 * marge(w.0), w.6)))).map(|w| w.0);
                self.systeme.survol = survol;
                if e.clic_droit {
                    // Annuler : volumes d'avant l'ouverture (FUN_00407b40).
                    self.reglages = *avant;
                    self.appliquer_volumes(audio);
                    self.fermer_dialogue();
                    return;
                }
                if (e.bouton || e.clic)
                    && let Some(id @ 16..=19) = survol
                {
                    let w = VOLUME[(id - 16) as usize];
                    let v = 100 - ((m.1 - w.4 - 5) * 100 / (194 - 11)).clamp(0, 100);
                    let r = &mut self.reglages;
                    match id {
                        16 => r.volume_general = v,
                        17 => r.volume_musique = v,
                        18 => r.volume_voix = v,
                        _ => r.volume_son = v,
                    }
                    self.appliquer_volumes(audio);
                }
                if e.clic {
                    match survol {
                        Some(id @ 20..=23) => {
                            let k = (id - 20) as usize;
                            self.reglages.muets[k] = !self.reglages.muets[k];
                            self.appliquer_volumes(audio);
                        }
                        Some(24) => {
                            self.fermer_dialogue();
                            self.ecrire_global();
                        }
                        Some(25) => {
                            self.reglages = *avant;
                            self.appliquer_volumes(audio);
                            self.fermer_dialogue();
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn faire_sauvegarde(&mut self, k: usize) {
        match self.sauver_emplacement(k) {
            Ok(()) => self.fermer_dialogue(),
            Err(err) => {
                let msg = format!("{}\n({})", self.systeme.chaines.get("exe.erreur.ecriture"), err.texte(self.systeme.latin));
                self.systeme.dlg = Some(Dlg::Avis(msg, None));
            }
        }
    }

    /// « Ces données de sauvegarde ne peuvent pas être utilisées » (première
    /// ligne de la chaîne de l'exécutable), avec la cause dans la langue des
    /// menus.
    fn message_inutilisable(&self, err: &crate::reprise::Erreur) -> String {
        let tete = self.systeme.chaines.get("exe.erreur.sauvegarde-inutilisable").lines().next().unwrap_or("").to_string();
        let cause = err.texte(self.systeme.latin);
        // La cause commence une ligne à elle : majuscule initiale.
        let mut c = cause.chars();
        let cause = match c.next() {
            Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
            None => String::new(),
        };
        // Une cause longue est coupée en deux lignes pour tenir dans la boîte.
        let cause = match cause.find(" (") {
            Some(i) if cause.chars().count() > 46 => format!("{}\n{}", &cause[..i], &cause[i + 1..]),
            _ => cause.to_string(),
        };
        format!("{tete}\n{cause}")
    }

    /// OK de l'écran OPTION (FUN_00406200).
    fn appliquer_reglages(&mut self, r: Reglages, audio: &mut dyn Audio) {
        let ancien = self.reglages.clone();
        self.reglages = r;
        if ancien.plein_ecran != self.reglages.plein_ecran {
            self.systeme.demandes.push(Demande::PleinEcran(self.reglages.plein_ecran));
        }
        if ancien.gras != self.reglages.gras {
            self.changer_gras();
        }
        if ancien.latin_proportionnel != self.reglages.latin_proportionnel && self.systeme.deux_scripts {
            let nom = if self.reglages.latin_proportionnel { "p_girl.scr" } else { "p_girl-40.scr" };
            if let Some(p) = self.reglages.correctif.as_ref().map(|d| d.join(nom))
                && let Err(e) = self.changer_script(&p, audio)
            {
                self.erreur(format!("changement de script : {e}"));
            }
        }
        self.ecrire_global();
    }

    /// BOLD : Arimo grasse (700) ou normale (400) pour un script latin. En
    /// japonais, la police du système reste celle choisie au démarrage.
    pub fn changer_gras(&mut self) {
        if self.systeme.latin && self.latine.is_some() {
            let p = Police::arimo(22.0, if self.reglages.gras { 700.0 } else { 400.0 });
            self.police_latine(p);
        }
    }

    /// Remplace le script (même jeu de commandes, autre texte) et reprend au
    /// dernier point de reprise, retrouvé par son ancre.
    ///
    /// Dans un mode du titre (relecture E1), l'état n'est pas repris du
    /// point de reprise : voir `mode_changer_script`.
    pub fn changer_script(&mut self, chemin: &Path, audio: &mut dyn Audio) -> Result<(), String> {
        let texte = self.reprise.clone().map(|r| self.ecrire_reprise(&r));
        // Positions courantes en ancres (indépendantes du texte), pour un
        // mode du titre.
        let ancres = {
            let r = self.rangs();
            (r.ancre(self.pc), self.pile.iter().map(|&e| r.ancre(e)).collect::<Vec<_>>())
        };
        let octets = std::fs::read(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
        let script = crate::script::Script::charger(octets).map_err(|e| e.to_string())?;
        let ancien = std::mem::replace(&mut self.script, script);
        self.preparer_elements();
        if self.empreinte_commandes != {
            let mut h = crate::exe::Fnv::new();
            for e in ancien.parcourir() {
                if matches!(e.elem, crate::script::Elem::Cmd(_)) {
                    h.ajouter(&ancien.octets[e.debut..e.fin]);
                }
            }
            h.fin()
        } {
            self.script = ancien;
            self.preparer_elements();
            return Err("le nouveau script n'a pas les mêmes commandes".into());
        }
        self.reglages.script = Some(chemin.to_path_buf());
        if self.mode.actif {
            return self.mode_changer_script(texte, ancres.0, &ancres.1, audio);
        }
        match texte {
            Some(t) => {
                let l = self.lire_reprise(&t).map_err(|e| e.to_string())?;
                self.retirer_lignes_rejouees();
                let m = self.temps_jeu();
                self.restaurer(&l.reprise, m, audio);
            }
            None => self.retour_titre(audio),
        }
        Ok(())
    }

    /// Les lignes rangées dans le LOG depuis le point de reprise seront
    /// rejouées : retirées pour ne pas apparaître deux fois (relecture R6).
    pub(crate) fn retirer_lignes_rejouees(&mut self) {
        let n = self.historique_total.saturating_sub(self.historique_reprise).min(self.historique.len() as u64);
        for _ in 0..n {
            self.historique.pop_back();
        }
        self.historique_total -= n;
    }

    /// Lignes de l'historique, mises en page pour le LOG : (retrait, texte
    /// d'une ligne affichée).
    fn lignes_log(&self) -> std::rc::Rc<Vec<(bool, Vec<u8>)>> {
        let cle: CleLog = (self.historique_total, self.historique.len(), self.reglages.latin_proportionnel, self.reglages.gras, self.empreinte_script);
        if let Some((c, l)) = &*self.systeme.cache_log.borrow()
            && *c == cle
        {
            return l.clone();
        }
        let l = std::rc::Rc::new(self.mettre_en_page_log());
        *self.systeme.cache_log.borrow_mut() = Some((cle, l.clone()));
        l
    }

    fn mettre_en_page_log(&self) -> Vec<(bool, Vec<u8>)> {
        use crate::mise_en_page::coupures;
        let mut res = Vec::new();
        for (debut, l) in &self.historique {
            let x0 = if *debut { LOG_X0 } else { LOG_X0 + 23 };
            let c = coupures(l, x0, LOG_X0 + 23, LOG_BORD, &|b| self.avance_octets(b));
            let mut a = 0;
            for (i, &p) in c.iter().enumerate() {
                res.push((i > 0 || !*debut, l[a..p].to_vec()));
                a = p + 1;
            }
            res.push((!c.is_empty() || !*debut, l[a..].to_vec()));
        }
        res
    }

    // ----- Appels système du titre -----

    /// `appel_sys 1` (table 0x44ac48 → FUN_004021f0) : galerie (r[0] = 2),
    /// relecture des scènes (3), salle de musique (5) ; voir `modes.rs`. En
    /// mode automatique (parcours exploratoires), seulement avec
    /// `modes_en_auto` : sinon l'appel est journalisé et le script
    /// continue (retour aux logos).
    pub(crate) fn appel_systeme(&mut self, n: i32) -> bool {
        if n != 1 || (self.reglages.auto && !self.modes_en_auto) {
            return false;
        }
        self.mode_entrer()
    }

    // ----- Dessin -----

    fn police_ui(&mut self) -> Police {
        if let Some(p) = &self.systeme.police_ui {
            return p.clone();
        }
        let p = if self.systeme.latin { Police::arimo(16.0, 400.0) } else { self.police.a_la_taille(16.0) };
        self.systeme.police_ui = Some(p.clone());
        p
    }

    /// Menus par-dessus l'image du jeu (`self.sortie`).
    pub(crate) fn composer_systeme(&mut self) {
        let Some(ui) = self.interface.clone() else { return };
        match self.systeme.dlg.clone() {
            Some(Dlg::Charger) => self.dessiner_ls(true),
            Some(Dlg::Sauver) => self.dessiner_ls(false),
            Some(Dlg::Options(r)) => self.dessiner_options(&r),
            Some(Dlg::Volume(_)) => self.dessiner_volume(),
            Some(Dlg::Info) => self.dessiner_info(),
            Some(Dlg::Log { haut }) => self.dessiner_log(haut),
            Some(Dlg::Confirmer(c, avant)) => {
                if let Some(a) = avant {
                    let garde = self.systeme.dlg.replace(*a);
                    let s = self.systeme.survol.take();
                    self.composer_systeme();
                    self.systeme.dlg = garde;
                    self.systeme.survol = s;
                }
                self.dessiner_confirmation(c);
            }
            Some(Dlg::Avis(t, _)) => self.dessiner_boite(self.systeme.chaines.get("exe.titre.message").to_string(), &t, false),
            None => {}
        }
        if self.systeme.barre && self.systeme.dlg.is_none() {
            // FUN_00406320 : haut de l'image 9, titre en blanc (FUN_00407040).
            self.sortie.copier(0, 0, &ui, 0, 0, 640, BARRE_H);
            self.sortie.copier(0, 0, &ui, 0, 0x26, 0x226, 0x13);
            let p = self.police_ui();
            p.ecrire(&mut self.sortie, 16, 2, "PRIME GIRL Version 1.01", 0xffffff);
            if self.systeme.tactile {
                // Au doigt : réduire et plein écran sont sans objet. Leur
                // place (574..608, quelle que soit la position de 37 selon
                // le mode d'écran) est recouverte par la barre de titre vide.
                self.sortie.copier(572, 1, &ui, 450, 1, 36, 16);
            }
            for b in BARRE {
                let x = self.x_bouton(&b);
                if !self.bouton_actif(b.0) && matches!(b.0, 36 | 37) {
                    continue;
                }
                let sx = if !self.bouton_actif(b.0) {
                    b.1 + 2 * b.5
                } else if self.systeme.survol == Some(b.0) {
                    b.1 + b.5
                } else {
                    b.1
                };
                self.sortie.copier(x, b.4, &ui, sx, b.2, b.5, b.6);
            }
        }
    }

    fn texte_ui(&mut self, x: i32, y: i32, s: &str, couleur: u32) {
        let p = self.police_ui();
        p.ecrire(&mut self.sortie, x, y, s, couleur);
    }

    /// Comme `texte_ui`, mais la police est réduite (jusqu'à 11 px) pour
    /// que le texte tienne dans `largeur`.
    fn texte_ui_ajuste(&mut self, x: i32, y: i32, s: &str, couleur: u32, largeur: i32) {
        let (p, t) = self.police_ui_ajustee(s, largeur);
        let dy = ((16.0 - t) / 2.0).round() as i32;
        p.ecrire(&mut self.sortie, x, y + dy, s, couleur);
    }

    /// Police d'interface (16) ou réduite pour tenir dans `largeur`, avec
    /// sa taille.
    fn police_ui_ajustee(&mut self, s: &str, largeur: i32) -> (Police, f32) {
        let p = self.police_ui();
        let l = p.largeur(s);
        if l <= largeur {
            return (p, 16.0);
        }
        let mut t = (16.0 * largeur as f32 / l as f32).floor().max(11.0);
        let mut q = p.a_la_taille(t);
        while t > 11.0 && q.largeur(s) > largeur {
            t -= 0.5;
            q = p.a_la_taille(t);
        }
        (q, t)
    }

    fn dessiner_ls(&mut self, charger: bool) {
        let Some(img) = self.charger_image(10) else { return };
        let cle = img.px[0] & 0xff_ffff;
        self.sortie.copier_cle(cle, 93, 44, &img, 0, 0, 454, 392);
        if !charger {
            self.sortie.copier(93 + 0x16d, 44, &img, 0, 0x188, 0x59, 0x1d);
        }
        for k in 0..NB_EMPLACEMENTS {
            let e = self.systeme.emplacements[k].clone();
            if charger && e.is_none() {
                continue;
            }
            let (x, y, w, h) = zone_emplacement(k);
            let survol = self.systeme.survol == Some(k as i32);
            self.sortie.copier(x, y, &img, 0, 0x1a5, w, h);
            if survol {
                self.sortie.copier(x, y, &img, 0x59, 0x188, 0x19, 0x13);
            }
            if let Some(e) = e {
                // Libellé recomposé dans la langue courante (relecture R9).
                let libelle = match &e {
                    Emplacement::Bon { jour, creneau, date, .. } => self.systeme.chaines.libelle(*jour, *creneau, date).replace('\n', " "),
                    Emplacement::Abime(_) => {
                        if self.systeme.latin { "(damaged save file)".into() } else { "(sauvegarde abîmée)".into() }
                    }
                };
                if survol {
                    self.texte_ui_ajuste(149, y + 3, &libelle, 0xff0000, LIBELLE_LARGEUR);
                } else {
                    self.texte_ui_ajuste(148, y + 2, &libelle, 0x000000, LIBELLE_LARGEUR);
                }
            }
            self.texte_ui(121, y + 2, &format!("{:2}", k + 1), 0x000000);
        }
        if self.systeme.survol == Some(-1) {
            self.sortie.copier(ANNULER_LS.0, ANNULER_LS.1, &img, 0x72, 0x188, 0x2b, 0xd);
        }
    }

    fn dessiner_options(&mut self, r: &Reglages) {
        let Some(img) = self.charger_image(11) else { return };
        self.sortie.copier(178, 63, &img, 0, 0, 284, 353);
        let cadre = colorref(0xff8080);
        let actif = |id: i32| match id {
            0 => !r.plein_ecran,
            1 => r.plein_ecran,
            2..=4 => r.vitesse_effets == (id - 1) as u32,
            5..=7 => r.delai_texte == (id - 5) as u32,
            8 => r.gras,
            9 => r.ombre,
            _ => false,
        };
        for w in OPTION {
            let (id, sx, sy, dx, dy, l, h) = w;
            if self.systeme.survol == Some(id) {
                self.sortie.copier(dx, dy, &img, sx + l, sy, l, h);
            }
            if actif(id) {
                self.sortie.copier_cle(cadre, dx - 2, dy - 2, &img, 0xcc, 0x17b, 0x4c, 0x18);
            }
        }
        // Nom de la police (FUN_00406e40 : cadre de 198 × 16 en (241, 335)).
        let nom = if self.systeme.latin && self.latine.is_some() {
            let n = self.latine.as_ref().map(|p| p.nom()).unwrap_or_default();
            if r.latin_proportionnel { n } else { format!("{n} (fixed pitch)") }
        } else {
            self.police.nom()
        };
        self.texte_ui_ajuste(244, 334, &nom, 0x000000, 194);
    }

    fn dessiner_volume(&mut self) {
        let Some(img) = self.charger_image(12) else { return };
        let cle = img.px[0] & 0xff_ffff;
        self.sortie.copier_cle(cle, 178, 63, &img, 0, 0, 328, 408);
        let cadre = colorref(0xff8080);
        let r = self.reglages.clone();
        for w in VOLUME {
            let (id, sx, sy, dx, dy, l, h) = w;
            match id {
                16..=19 => {
                    let v = [r.volume_general, r.volume_musique, r.volume_voix, r.volume_son][(id - 16) as usize];
                    self.sortie.copier(dx, dy, &img, sx, sy, l, h);
                    self.sortie.copier_cle(cadre, dx, dy + pos_curseur(v), &img, sx, sy + h, l, 11);
                    // FUN_00406ee0 : MAX, OFF ou trois chiffres au-dessus.
                    let (x, y) = (dx + if id == 16 { -4 } else { -1 }, dy - 25);
                    match v {
                        0 => self.sortie.copier(x, y, &img, 0, 0x1c2, 0x19, 0xb),
                        100 => self.sortie.copier(x, y, &img, 0, 0x1b7, 0x19, 0xb),
                        _ => {
                            let c = if v / 100 == 0 { 0x50 } else { (v / 100) * 8 };
                            self.sortie.copier(x, y, &img, c, 0x1cd, 9, 0xb);
                            self.sortie.copier(x + 8, y, &img, (v % 100 / 10) * 8, 0x1cd, 9, 0xb);
                            self.sortie.copier(x + 16, y, &img, (v % 10) * 8, 0x1cd, 9, 0xb);
                        }
                    }
                }
                _ => {
                    if self.systeme.survol == Some(id) {
                        self.sortie.copier(dx, dy, &img, sx + l, sy, l, h);
                    }
                    if (20..=23).contains(&id) && r.muets[(id - 20) as usize] {
                        self.sortie.copier_cle(cadre, dx - 3, dy - 3, &img, 0x50, 0x1a5, 0x2e, 0x18);
                    }
                }
            }
        }
    }

    fn dessiner_info(&mut self) {
        let Some(img) = self.charger_image(13) else { return };
        let cle = img.px[0] & 0xff_ffff;
        self.sortie.copier_cle(cle, 171, 18, &img, 0, 0, 0x12a, 0x1bb);
        // Pourcentage d'images vues (« %3d » en (280, 90)).
        let pc = pourcentage_images(&self.galerie_vue);
        self.texte_ui(280, 88, &format!("{pc:3}"), 0x000000);
        // Fins vues : s[5] à s[17].
        for i in 0..13 {
            if self.s.get(5 + i).copied().unwrap_or(0) != 0 {
                self.sortie.copier(0x140 + 10 * i as i32, 0x6e, &img, 0x134, 0x90, 10, 0x12);
            }
        }
        let fins = self.s.iter().skip(5).take(13).filter(|&&x| x != 0).count();
        let rang = rang_completion(pc, fins);
        self.sortie.copier(0x122, 0x84, &img, 0x12a, (5 - rang) * 0x18, 0x78, 0x18);
        // Six personnages : g[11..17] connu, g[5..11] affection.
        for k in 0..6 {
            let y = 0xd6 + 0x1c * k as i32;
            if self.g.get(11 + k).copied().unwrap_or(0) == 0 {
                self.sortie.copier(0xd3, y - 0xe, &img, 0x12a, 0xa2, 0x18, 0x18);
                self.sortie.copier(0xef, y, &img, 0x142, 0x9d, 0x54, 10);
            } else {
                let fin = self.g.get(5 + k).copied().unwrap_or(0) * 2 + 0xf0;
                let mut x = 0xf0;
                while x < fin.min(0xf0 + 2 * 100) {
                    self.sortie.copier(x, y - 0xd, &img, 0x13e, 0x90, 2, 10);
                    x += 2;
                }
            }
        }
        // Jour en cours sur le calendrier.
        let d = self.g.first().copied().unwrap_or(0);
        if (0..0x1c).contains(&d) {
            let (mut x, mut y) = ((d % 7) * 0xe, (d / 7) * 10);
            if d < 8 {
                x += 0xdb;
                y += 0x1a2;
            } else {
                x += 0x14d;
                y += 0x170;
            }
            self.sortie.copier_cle(colorref(0xff8080), x, y, &img, 0x16b, 0x90, 0xf, 0xb);
        }
        if self.systeme.survol == Some(12) {
            self.sortie.copier(0x189, 0x1bd, &img, 0x140, 0x90, 0x2b, 0xd);
        }
    }

    fn dessiner_log(&mut self, haut: usize) {
        // FUN_004116a0 : écran assombri, lignes dans la police des répliques.
        self.sortie.rapprocher(0x60, 0, None, 0, 0, 640, 480);
        let lignes = self.lignes_log();
        let max = lignes.len().saturating_sub(LOG_LIGNES);
        let debut = haut.min(max);
        let mut y = 12;
        for (retrait, l) in lignes.iter().skip(debut).take(LOG_LIGNES) {
            let mut x = if *retrait { LOG_X0 + 23 } else { LOG_X0 };
            let mut i = 0;
            let mut couleur = 0xffffff;
            while i < l.len() {
                let c = l[i];
                if crate::script::mbbtype(c) == 1 && i + 1 < l.len() {
                    let ch = super::decoder_sjis(&l[i..i + 2]).to_string();
                    self.police.ecrire(&mut self.sortie, x + 1, y + 1, &ch, 0);
                    self.police.ecrire(&mut self.sortie, x, y, &ch, couleur);
                    x += self.avance_octets(&l[i..i + 2]);
                    i += 2;
                    continue;
                }
                match c {
                    b'<' => couleur = colorref(0xffff00),
                    b'>' => couleur = 0xffffff,
                    b'$' => {}
                    _ => {
                        let ch = super::decoder_sjis(&l[i..i + 1]).to_string();
                        let adv = self.avance_octets(&l[i..i + 1]);
                        let p = self.latine.clone().unwrap_or_else(|| self.police.clone());
                        p.ecrire(&mut self.sortie, x + 1, y + 1, &ch, 0);
                        p.ecrire(&mut self.sortie, x, y, &ch, couleur);
                        x += adv;
                    }
                }
                i += 1;
            }
            y += 23;
        }
    }

    fn dessiner_confirmation(&mut self, c: Confirm) {
        let ch = &self.systeme.chaines;
        let (titre, texte) = match c {
            Confirm::Charger(k) => (ch.get("exe.titre.charger").to_string(), ch.confirmation("exe.confirmer.charger", k as i32 + 1)),
            Confirm::Ecraser(k) => (ch.get("exe.titre.sauvegarder").to_string(), ch.confirmation("exe.confirmer.ecraser", k as i32 + 1)),
            Confirm::Quitter => (ch.get("exe.titre.quitter").to_string(), ch.get("exe.confirmer.quitter").to_string()),
            Confirm::Titre => (ch.get("moteur.titre.titre").to_string(), ch.get("moteur.confirmer.titre").to_string()),
        };
        self.dessiner_boite(titre, &texte, true);
    }

    /// Boîte dessinée par le moteur (titre, message, Oui/Non ou rien).
    fn dessiner_boite(&mut self, titre: String, texte: &str, oui_non: bool) {
        let (x, y, w, h) = BOITE;
        self.sortie.remplir(x - 2, y - 2, w + 4, h + 4, 0xffff_ffff);
        self.sortie.remplir(x, y, w, h, 0xff30_2010);
        self.sortie.remplir(x, y, w, 22, 0xff8a_4a10);
        self.texte_ui(x + 8, y + 2, &titre, 0xffffff);
        let p = self.police_ui();
        for (i, l) in texte.lines().enumerate() {
            let lx = x + (w - p.largeur(l)) / 2;
            self.texte_ui(lx.max(x + 6), y + 32 + 20 * i as i32, l, 0xffffff);
        }
        if oui_non {
            let (oui, non) = if self.systeme.latin { ("Yes", "No") } else { ("はい", "いいえ") };
            for (r, t, k) in [(OUI, oui, 1), (NON, non, 0)] {
                let fond = if self.systeme.survol == Some(k) { 0xffd0_2020 } else { 0xff8a_4a10 };
                self.sortie.remplir(r.0, r.1, r.2, r.3, 0xffff_ffff);
                self.sortie.remplir(r.0 + 1, r.1 + 1, r.2 - 2, r.3 - 2, fond);
                let tx = r.0 + (r.2 - p.largeur(t)) / 2;
                self.texte_ui(tx, r.1 + 3, t, 0xffffff);
            }
        }
    }

    /// Horloge du jeu (relecture R7) : suspendue tant qu'un menu ou une
    /// confirmation est ouvert, ou au doigt tant que la barre de menus est
    /// montrée ; rend l'heure du jeu et si le jeu est en pause. Pas pendant
    /// une vidéo (son et image restent calés sur l'heure réelle).
    pub(crate) fn horloge_jeu(&mut self, brut: u32) -> (u32, bool) {
        let pause = !self.reglages.auto
            && self.video.is_none()
            && (self.systeme.dlg.is_some() || (self.systeme.tactile && self.systeme.barre));
        if pause {
            if self.systeme.pause_depuis.is_none() {
                self.systeme.pause_depuis = Some(brut);
            }
        } else if let Some(d) = self.systeme.pause_depuis.take() {
            self.systeme.pause_cumul = self.systeme.pause_cumul.wrapping_add(brut.wrapping_sub(d));
        }
        (self.temps_jeu(), pause)
    }

    /// Heure du jeu à cet instant (voir `horloge_jeu`).
    pub(crate) fn temps_jeu(&self) -> u32 {
        let t = self.systeme.pause_depuis.unwrap_or(self.systeme.maintenant);
        t.wrapping_sub(self.systeme.pause_cumul)
    }

    /// Un menu est-il ouvert ? (le jeu est alors en pause)
    pub fn menu_ouvert(&self) -> bool {
        self.systeme.dlg.is_some()
    }

    /// Libellé d'emplacement le plus large (toutes les dates et tous les
    /// créneaux, horodatage 2026/12/31 23:59:59) : (libellé, nombre de
    /// caractères, abscisse de fin, police réduite au besoin). Le cadre va
    /// de 148 à 538 px.
    pub fn pire_libelle(&mut self) -> (String, usize, i32) {
        let d = crate::chaines::DateHeure { an: 2026, mois: 12, jour: 31, heure: 23, minute: 59, seconde: 59 };
        let mut pire = (String::new(), 0, 0);
        for jour in 0..28 {
            for creneau in 0..=8 {
                let l = self.systeme.chaines.libelle(jour, creneau, &d);
                let x = 148 + self.police_ui_ajustee(&l, LIBELLE_LARGEUR).0.largeur(&l);
                if x > pire.2 {
                    pire = (l.clone(), l.chars().count(), x);
                }
            }
        }
        pire
    }

    /// Libellés des emplacements (vide si libre), pour les essais.
    pub fn libelles(&self) -> Vec<String> {
        self.systeme
            .emplacements
            .iter()
            .map(|e| match e {
                Some(Emplacement::Bon { jour, creneau, date, .. }) => self.systeme.chaines.libelle(*jour, *creneau, date).replace('\n', " "),
                Some(Emplacement::Abime(_)) => "(damaged save file)".into(),
                None => String::new(),
            })
            .collect()
    }

    /// Emplacements abîmés (essais).
    pub fn emplacements_abimes(&self) -> Vec<usize> {
        (0..NB_EMPLACEMENTS).filter(|&k| matches!(self.systeme.emplacements[k], Some(Emplacement::Abime(_)))).collect()
    }

    /// Message affiché à l'écran, s'il y en a un (essais).
    pub fn avis(&self) -> Option<&str> {
        match &self.systeme.dlg {
            Some(Dlg::Avis(t, _)) => Some(t),
            _ => None,
        }
    }
}

/// Place du libellé d'un emplacement : de x = 148 au coin corné du cadre
/// (vers x = 530 ; le cadre lui-même va jusqu'à 538).
const LIBELLE_LARGEUR: i32 = 528 - 148;
const LOG_X0: i32 = 24;
const LOG_BORD: i32 = 616;
const LOG_LIGNES: usize = 20;

/// Données globales lues dans `systeme.txt`.
#[derive(Default)]
struct Global {
    s: Vec<i32>,
    lu: Vec<u8>,
    galerie: Vec<u8>,
    scenes: Vec<u8>,
    reglages: Reglages,
    proportionnel: Option<bool>,
}

fn nom_emplacement(k: usize) -> String {
    format!("emplacement-{:02}.txt", k + 1)
}

/// Version d'un fichier de sauvegarde (première ligne utile) : connue, et
/// pour la version 2, `fin` en dernière ligne et une seule fois (relecture
/// R1, R2).
fn verifier_version(ch: &[(&str, &str)]) -> Result<i32, crate::reprise::Erreur> {
    use crate::reprise::Erreur;
    let incomplet = || Erreur::new("fichier incomplet (pas de ligne « fin »)", "the save file is incomplete");
    let Some((k, v)) = ch.first() else { return Err(incomplet()) };
    if *k != "version" {
        return Err(incomplet());
    }
    let v: i32 = v.trim().parse().map_err(|_| incomplet())?;
    if !(1..=VERSION_FICHIERS).contains(&v) {
        return Err(Erreur::new(
            format!("version {v} inconnue (fichier d'une version plus récente du moteur ?)"),
            format!("unknown save format version {v} (made by a newer version of this port?)"),
        ));
    }
    let fins = ch.iter().filter(|(k, _)| *k == "fin").count();
    if v >= 2 && (fins != 1 || ch.last().map(|(k, v)| (*k, v.trim())) != Some(("fin", ""))) {
        return Err(incomplet());
    }
    if v == 1 && fins != 0 {
        return Err(incomplet());
    }
    Ok(v)
}

/// Écriture sûre : fichier temporaire écrit et synchronisé sur le disque
/// (`sync_all`), renommé, puis dossier synchronisé quand la plateforme le
/// permet (relecture R3). Une coupure laisse l'ancien fichier ou le
/// nouveau, entier.
fn ecrire_atomique(p: &Path, texte: &str) -> Result<(), String> {
    use std::io::Write;
    let tmp = p.with_extension("tmp");
    let err = |q: &Path, e: std::io::Error| format!("{} : {e}", q.display());
    {
        let mut f = std::fs::File::create(&tmp).map_err(|e| err(&tmp, e))?;
        f.write_all(texte.as_bytes()).map_err(|e| err(&tmp, e))?;
        f.sync_all().map_err(|e| err(&tmp, e))?;
    }
    std::fs::rename(&tmp, p).map_err(|e| err(p, e))?;
    // Synchronisation du dossier (le renommage lui-même) : possible sous
    // Linux, Android et macOS ; ignorée là où l'ouverture d'un dossier
    // échoue.
    if let Some(d) = p.parent()
        && let Ok(f) = std::fs::File::open(d)
    {
        let _ = f.sync_all();
    }
    Ok(())
}

/// Contenu d'un fichier, `None` s'il n'existe pas ; toute autre erreur
/// (droits, entrée-sortie) est rendue telle quelle.
fn lire_si_present(p: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match std::fs::read(p) {
        Ok(o) => Ok(Some(o)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Met un fichier abîmé de côté (`systeme-abime-N.txt`, premier numéro
/// libre) au lieu de l'écraser ; rend son nouveau chemin.
fn mettre_de_cote(p: &Path) -> Result<PathBuf, String> {
    let base = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    mettre_de_cote_sous(p, &format!("{base}-abime"))
}

/// Renomme `p` en `<prefixe>-N.txt` (premier numéro libre, même dossier).
fn mettre_de_cote_sous(p: &Path, prefixe: &str) -> Result<PathBuf, String> {
    for n in 1..1000 {
        let q = p.with_file_name(format!("{prefixe}-{n}.txt"));
        if !q.exists() {
            std::fs::rename(p, &q).map_err(|e| format!("{} : {e}", p.display()))?;
            return Ok(q);
        }
    }
    Err("trop de fichiers mis de côté".into())
}
