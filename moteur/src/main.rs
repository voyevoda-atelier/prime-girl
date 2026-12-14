//! Lanceur du moteur PRIME GIRL.
//!
//! ```text
//! prime-girl <dossier du jeu> [--script FICHIER.scr] [--police FICHIER]
//!            [--police-latine FICHIER [--faux-gras]] [--proportionnel]
//!            [--captures DOSSIER] [--clic-auto MS] [--sans-fenetre [--images N]]
//!            [--parcours GRAINE] [--etiquette N] [--mesurer-texte]
//! ```
//!
//! Le dossier du jeu est celui qui contient `p_girl.scr`, `p_girl.dat`,
//! `p_girl.se` et `p_girl.vc` ; il n'est jamais modifié. `--script` lit un
//! script traduit (`outils/pg_texte.py reinjecter`) à la place de
//! `p_girl.scr`, les archives restant lues dans le dossier du jeu.

use std::path::PathBuf;
use std::process::ExitCode;

use prime_girl::jeu::{AudioMuet, Entree, Jeu, Reglages};
use prime_girl::police::Police;

/// Taille des répliques : `[+0x1b68]` = 0x16 (voir `police.rs`).
const TAILLE_POLICE: f32 = 22.0;

struct Options {
    dossier: PathBuf,
    police: Option<String>,
    /// `--police-repli FICHIER` : police japonaise prise si `--police`
    /// manque et qu'aucune police du système ne convient (app Android :
    /// Noto Sans CJK réduite, livrée dans l'APK).
    police_repli: Option<String>,
    captures: Option<PathBuf>,
    clic_auto: Option<u32>,
    sans_fenetre: bool,
    images: u64,
    /// État de l'interpréteur toutes les 2 s sur la sortie d'erreur.
    trace: bool,
    /// Parcours exploratoire avec cette graine (implique --sans-fenetre).
    parcours: Option<u64>,
    /// Fenêtre : avancer sans attendre (texte, effets, clics) jusqu'à la
    /// première carte, puis jouer normalement.
    jusqua_carte: bool,
    /// Banque de sons SoundFont pour la musique MIDI (`--banque`, sinon la
    /// variable d'environnement `PG_BANQUE`).
    banque: Option<PathBuf>,
    /// `--extraits DOSSIER SECONDES` : rend un extrait WAV de chaque
    /// morceau avec la banque et s'arrête.
    extraits: Option<(PathBuf, u32)>,
    /// `--script FICHIER` : script traduit lu à la place de `p_girl.scr`.
    script: Option<PathBuf>,
    /// `--police-latine FICHIER` : police des caractères d'un octet.
    police_latine: Option<String>,
    /// `--faux-gras` : épaissir la police latine (gras simulé, comme GDI).
    faux_gras: bool,
    /// `--chasse-fixe` : script latin en cellules de 11 px (au lieu d'Arimo
    /// proportionnelle, choisie par défaut pour un script latin).
    chasse_fixe: bool,
    /// `--proportionnel` : avance propre des caractères d'un octet et
    /// coupure par mots, au lieu de la cellule fixe de 11 pixels.
    proportionnel: bool,
    /// `--mesurer-texte` : mise en page de tout le texte, sans jouer.
    mesurer: bool,
    /// `--etiquette N` : commencer à l'étiquette N (essais d'une scène).
    etiquette: Option<i32>,
    /// `--correctif DOSSIER` : traduction (scripts, `chaines.tsv`, images).
    correctif: Option<PathBuf>,
    /// `--sauvegardes DOSSIER` : dossier des sauvegardes (par défaut, en
    /// fenêtre, le dossier de données de l'utilisateur ; sans fenêtre, aucun).
    sauvegardes: Option<PathBuf>,
    /// `--scenario FICHIER` : entrées simulées à heures fixes (essais en
    /// fenêtre, captures des menus) ; voir `fenetre::Scenario`.
    scenario: Option<PathBuf>,
    /// `--sauver-charger N` (parcours) : sauvegarde et rechargement tirés au
    /// hasard, en moyenne toutes les N images.
    sauver_charger: Option<u64>,
    /// `--recharger-avec FICHIER.scr` (avec `--sauver-charger`) : la machine
    /// qui recharge lit ce script (traduction de mêmes commandes).
    recharger_avec: Option<PathBuf>,
}

fn options(args: Vec<String>) -> Result<Options, String> {
    let mut a = args.into_iter();
    let mut o = Options {
        dossier: PathBuf::new(),
        police: None,
        police_repli: None,
        captures: None,
        clic_auto: None,
        sans_fenetre: false,
        images: 2_000_000,
        trace: false,
        parcours: None,
        jusqua_carte: false,
        banque: std::env::var_os("PG_BANQUE").map(PathBuf::from),
        extraits: None,
        script: None,
        police_latine: None,
        faux_gras: false,
        proportionnel: false,
        chasse_fixe: false,
        correctif: None,
        sauvegardes: None,
        scenario: None,
        sauver_charger: None,
        recharger_avec: None,
        mesurer: false,
        etiquette: None,
    };
    let mut dossier = None;
    while let Some(x) = a.next() {
        let mut suivant = || a.next().ok_or(format!("{x} : valeur manquante"));
        match x.as_str() {
            "--police" => o.police = Some(suivant()?),
            "--police-repli" => o.police_repli = Some(suivant()?),
            "--captures" => o.captures = Some(PathBuf::from(suivant()?)),
            "--clic-auto" => o.clic_auto = Some(suivant()?.parse().map_err(|_| "--clic-auto : nombre attendu")?),
            "--sans-fenetre" => o.sans_fenetre = true,
            "--trace" => o.trace = true,
            "--jusqua-carte" => o.jusqua_carte = true,
            "--banque" => o.banque = Some(PathBuf::from(suivant()?)),
            "--script" => o.script = Some(PathBuf::from(suivant()?)),
            "--police-latine" => o.police_latine = Some(suivant()?),
            "--faux-gras" => o.faux_gras = true,
            "--proportionnel" => o.proportionnel = true,
            "--chasse-fixe" => o.chasse_fixe = true,
            "--correctif" => o.correctif = Some(PathBuf::from(suivant()?)),
            "--sauvegardes" => o.sauvegardes = Some(PathBuf::from(suivant()?)),
            "--scenario" => o.scenario = Some(PathBuf::from(suivant()?)),
            "--sauver-charger" => o.sauver_charger = Some(suivant()?.parse().map_err(|_| "--sauver-charger : nombre attendu")?),
            "--recharger-avec" => o.recharger_avec = Some(PathBuf::from(suivant()?)),
            "--mesurer-texte" => o.mesurer = true,
            "--etiquette" => o.etiquette = Some(suivant()?.parse().map_err(|_| "--etiquette : numéro attendu")?),
            "--extraits" => {
                let d = PathBuf::from(suivant()?);
                let n = a.next().ok_or("--extraits : durée en secondes manquante")?;
                o.extraits = Some((d, n.parse().map_err(|_| "--extraits : durée en secondes attendue")?));
            }
            "--parcours" => {
                o.parcours = Some(suivant()?.parse().map_err(|_| "--parcours : graine (nombre) attendue")?);
                o.sans_fenetre = true;
            }
            "--images" => o.images = suivant()?.parse().map_err(|_| "--images : nombre attendu")?,
            "-h" | "--aide" => return Err(String::new()),
            _ if dossier.is_none() && !x.starts_with("--") => dossier = Some(PathBuf::from(x)),
            _ => return Err(format!("option inconnue : {x}")),
        }
    }
    o.dossier = dossier.ok_or("dossier du jeu manquant")?;
    Ok(o)
}

fn main() -> ExitCode {
    principal(std::env::args().skip(1).collect())
}

/// Corps du lanceur, arguments donnés (sans le nom du programme) : appelé
/// par `main` et par le point d'entrée Android (`android/rust`).
pub fn principal(args: Vec<String>) -> ExitCode {
    let o = match options(args) {
        Ok(o) => o,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            eprintln!(
                "usage : prime-girl <dossier du jeu> [--script FICHIER.scr] [--police FICHIER] [--police-repli FICHIER] \
                 [--police-latine FICHIER [--faux-gras]] [--proportionnel] [--captures DOSSIER] \
                 [--clic-auto MS] [--banque FICHIER.sf2] [--sans-fenetre [--images N]] \
                 [--parcours GRAINE] [--etiquette N] [--mesurer-texte] [--jusqua-carte] [--trace] \
                 [--extraits DOSSIER SECONDES] [--correctif DOSSIER] [--sauvegardes DOSSIER] \
                 [--chasse-fixe] [--scenario FICHIER] [--sauver-charger N [--recharger-avec FICHIER.scr]]"
            );
            return ExitCode::from(2);
        }
    };
    if let Some((d, sec)) = &o.extraits {
        return extraits(&o, d, *sec);
    }
    let police = match Police::trouver(o.police.as_deref(), TAILLE_POLICE).or_else(|e| match &o.police_repli {
        Some(f) if o.police.is_none() => Police::charger(f, TAILLE_POLICE),
        _ => Err(e),
    }) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    // Script : celui de --script, sinon celui du correctif (texte libre pour
    // la police proportionnelle, coupé à 40 pour la chasse fixe).
    let script = o.script.clone().or_else(|| {
        let d = o.correctif.as_ref()?;
        let libre = d.join("p_girl.scr");
        let fixe = d.join("p_girl-40.scr");
        if o.chasse_fixe && fixe.exists() {
            Some(fixe)
        } else if libre.exists() {
            Some(libre)
        } else {
            fixe.exists().then_some(fixe)
        }
    });
    let sauvegardes = o.sauvegardes.clone().or_else(|| if o.sans_fenetre || o.mesurer { None } else { dossier_donnees() });
    let reglages = Reglages {
        auto: o.sans_fenetre || o.jusqua_carte,
        script,
        latin_proportionnel: o.proportionnel,
        correctif: o.correctif.clone(),
        sauvegardes,
        ..Reglages::default()
    };
    let mut jeu = match Jeu::ouvrir(&o.dossier, police, reglages) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(f) = &o.police_latine {
        match Police::charger(f, TAILLE_POLICE) {
            Ok(mut p) => {
                p.faux_gras = o.faux_gras;
                jeu.police_latine(p);
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
        }
    } else if jeu.script_latin() {
        // Script traduit : Arimo Bold livrée avec le moteur, proportionnelle
        // par défaut (décision de l'utilisateur), chasse fixe sur demande.
        jeu.police_latine(Police::arimo(TAILLE_POLICE, 700.0));
        jeu.reglages.latin_proportionnel = !o.chasse_fixe;
    }
    jeu.preparer_systeme();
    if o.chasse_fixe {
        jeu.reglages.latin_proportionnel = false;
    }
    if jeu.systeme.latin && o.police_latine.is_none() {
        // Réglages gardés : BOLD, et script libre ou coupé à 40.
        jeu.changer_gras();
        if jeu.systeme.deux_scripts && o.script.is_none()
            && let Some(d) = o.correctif.clone()
        {
            let voulu = d.join(if jeu.reglages.latin_proportionnel { "p_girl.scr" } else { "p_girl-40.scr" });
            if jeu.reglages.script.as_ref() != Some(&voulu)
                && let Err(e) = jeu.changer_script(&voulu, &mut prime_girl::jeu::AudioMuet::default())
            {
                eprintln!("{e}");
            }
        }
    }
    let proportionnel = jeu.reglages.latin_proportionnel;
    if let Some(n) = o.etiquette {
        jeu.partir_de_etiquette(n);
    }
    if o.mesurer {
        let m = jeu.mesurer_texte();
        println!(
            "mise en page ({}) : {} lignes du script, {} pages ; {} lignes coupées par mots, {} encore au-delà du bord",
            if proportionnel { "avance propre" } else { "cellule de 11 px" },
            m.lignes,
            m.pages,
            m.coupees,
            m.au_dela
        );
        println!("abscisse maximale : {} (élément 0x{:06x}) ; bord 587, boutons à 608", m.x_max, m.x_max_decalage);
        let mut hist = std::collections::BTreeMap::new();
        for (_, k) in &m.trop_longues {
            *hist.entry(*k).or_insert(0) += 1;
        }
        println!("pages de plus de 4 lignes : {} {:?}", m.trop_longues.len(), hist);
        for (d, k) in m.trop_longues.iter().take(10) {
            println!("  0x{d:05x} : {k} lignes");
        }
        println!("pages de 5 lignes (interligne resserré) : {}", m.resserrees);
        // Unités de traduction : page = décalage (dans le code du script
        // japonais du joueur) du bloc de texte qui suit la même commande.
        let page_ja = pages_japonaises(&o.dossier);
        let page = |c: u32| page_ja.as_ref().and_then(|v| v.get(c as usize).copied()).map(|o| format!("{o:05x}")).unwrap_or("?".into());
        println!("lignes au-delà du bord : {}", m.larges.len());
        for (d, c, x) in &m.larges {
            println!("  0x{d:05x} (commande {c}, unité de la page {}) : fin à x = {x}", page(*c));
        }
        let (l, n, x) = jeu.pire_libelle();
        println!("libellé d'emplacement le plus large : {n} caractères, fin à x = {x} (coin du cadre vers 530) : {l}");
        println!("options plus larges que 462 px : {}", m.options_larges.len());
        for (d, c, l) in &m.options_larges {
            println!("  choix 0x{d:05x} (commande {c}, page {}) : {l} px", page(c.saturating_sub(0)));
        }
        return ExitCode::SUCCESS;
    }
    if let Some(g) = o.parcours {
        // Seconde machine pour les rechargements comparés à la partie
        // continue : même dossier, même script ou celui de --recharger-avec.
        let seconde = match o.sauver_charger {
            None => None,
            Some(_) => {
                let police = match Police::trouver(o.police.as_deref(), TAILLE_POLICE) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                };
                let script = o.recharger_avec.clone().or_else(|| jeu.reglages.script.clone());
                let reglages = Reglages { auto: true, script, ..Reglages::default() };
                match Jeu::ouvrir(&o.dossier, police, reglages) {
                    Ok(mut r) => {
                        if r.script_latin() {
                            r.police_latine(Police::arimo(TAILLE_POLICE, 700.0));
                            r.reglages.latin_proportionnel = jeu.reglages.latin_proportionnel;
                        }
                        Some(r)
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                }
            }
        };
        return parcours(jeu, g, o.images, o.sauver_charger, seconde);
    }
    if o.sans_fenetre {
        return sans_fenetre(jeu, &o);
    }
    #[cfg(feature = "fenetre")]
    {
        fenetre::lancer(jeu, &o)
    }
    #[cfg(not(feature = "fenetre"))]
    {
        eprintln!("compilé sans l'option « fenetre » : seul --sans-fenetre est disponible");
        ExitCode::FAILURE
    }
}

/// Extraits WAV de chaque morceau MIDI cité dans l'en-tête du script, au
/// volume par défaut de la musique (70, soit −7,5 dB), pour comparer des
/// banques de sons.
fn extraits(o: &Options, dossier: &std::path::Path, secondes: u32) -> ExitCode {
    use prime_girl::musique;
    let Some(b) = &o.banque else {
        eprintln!("--extraits : banque de sons manquante (--banque)");
        return ExitCode::from(2);
    };
    let banque = match musique::Banque::charger(b) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let scr = match std::fs::read(o.dossier.join("p_girl.scr")).map_err(|e| e.to_string()).and_then(|x| {
        prime_girl::script::Script::charger(x).map_err(|e| e.to_string())
    }) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let _ = std::fs::create_dir_all(dossier);
    let nom_banque = b.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    for nom in &scr.entete.midi {
        let midi = match std::fs::read(o.dossier.join(nom)) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("{nom} : {e}");
                continue;
            }
        };
        let debut = std::time::Instant::now();
        match musique::rendre_extrait(&banque, &midi, secondes * 1000, musique::VOLUME_MUSIQUE_DEFAUT) {
            Ok(p) => {
                let base = nom.rsplit_once('.').map(|x| x.0).unwrap_or(nom);
                let f = dossier.join(format!("{base}-{nom_banque}.wav"));
                match musique::ecrire_wav(&f, &p) {
                    Ok(()) => println!("{} ({:?})", f.display(), debut.elapsed()),
                    Err(e) => eprintln!("{e}"),
                }
            }
            Err(e) => eprintln!("{nom} : {e}"),
        }
    }
    ExitCode::SUCCESS
}

/// Captures automatiques : écran titre, premier personnage avec texte,
/// première page contenant un mot-clé.
#[derive(Default)]
struct Captures {
    titre: Option<u32>,
    titre_fait: bool,
    perso_fait: bool,
    mot_cle_fait: bool,
    carte: Option<u32>,
    carte_faite: bool,
    /// Prendre aussi la carte (mode --jusqua-carte).
    avec_carte: bool,
    neige_faite: bool,
    pluie_faite: bool,
    puce_faite: bool,
    /// Script traduit : réplique de 3 lignes sous le nom, ligne la plus
    /// large (40 demi-chasses), mots-clés dans une réplique, menu, menu à
    /// l'option la plus large.
    replique_3_faite: bool,
    ligne_40_faite: bool,
    mots_cles_replique_fait: bool,
    menu_fait: bool,
    menu_long_fait: bool,
}

/// Abscisse de fin d'une ligne de 40 demi-chasses en retrait (125 + 40 × 11).
const X_40: i32 = 125 + 40 * 11;
/// Seuil d'une option de menu « longue » (38 demi-chasses et plus).
const X_38: i32 = 125 + 38 * 11;

/// Description d'une capture : lignes, abscisse atteinte, encre réelle du
/// texte et rectangles des mots-clés.
fn decrire(jeu: &Jeu) -> String {
    let e = jeu.encre_texte().map(|(a, b, c, d)| format!("x {a}..{c}, y {b}..{d}")).unwrap_or_default();
    let r: Vec<String> =
        jeu.rectangles_mots_cles().iter().map(|(x, y, l, h)| format!("({x},{y} {l}x{h})")).collect();
    format!(
        "{} ; lignes {} ; nom {} ; fin du texte x = {} ; encre {} ; mots-clés {}",
        jeu.etat(),
        jeu.lignes_page(),
        jeu.nom_page(),
        jeu.x_max_page(),
        e,
        r.join(" ")
    )
}

impl Captures {
    /// Rend le nom de la capture à prendre maintenant, s'il y en a une.
    fn a_prendre(&mut self, jeu: &Jeu, t: u32) -> Option<&'static str> {
        if jeu.effet_en_cours() {
            return None;
        }
        if self.avec_carte && !self.carte_faite && jeu.en_carte() {
            let debut = *self.carte.get_or_insert(t);
            if t >= debut + 1500 {
                self.carte_faite = true;
                return Some("carte");
            }
            return None;
        }
        if self.avec_carte {
            return None;
        }
        // Effets : neige bien fournie, pluie, puce affichée.
        if !self.neige_faite && jeu.flocons() >= 40 {
            self.neige_faite = true;
            return Some("neige");
        }
        if !self.pluie_faite && jeu.pluie_active() {
            self.pluie_faite = true;
            return Some("pluie");
        }
        if !self.puce_faite && jeu.puce_visible() {
            self.puce_faite = true;
            return Some("puce");
        }
        if !self.titre_fait && jeu.en_menu_image() {
            let debut = *self.titre.get_or_insert(t);
            if t >= debut + 1500 {
                self.titre_fait = true;
                return Some("titre");
            }
            return None;
        }
        self.titre = None;
        if jeu.attend_clic() && jeu.mots_cles_page() == 0 {
            if !self.replique_3_faite && jeu.nom_page() && jeu.lignes_page() == 4 && jeu.persos_visibles() > 0 {
                self.replique_3_faite = true;
                return Some("replique-3-lignes");
            }
            if !self.ligne_40_faite && jeu.x_max_page() >= X_40 {
                self.ligne_40_faite = true;
                return Some("ligne-40");
            }
        }
        if jeu.en_choix() && !jeu.en_menu_image() && jeu.mots_cles_page() > 0 {
            if !self.mots_cles_replique_fait && jeu.nom_page() && jeu.persos_visibles() > 0 {
                self.mots_cles_replique_fait = true;
                return Some("mots-cles-replique");
            }
            if !jeu.nom_page() && jeu.mots_cles_page() >= 2 {
                if !self.menu_fait && jeu.persos_visibles() > 0 {
                    self.menu_fait = true;
                    return Some("menu");
                }
                if !self.menu_long_fait && jeu.x_max_page() >= X_38 {
                    self.menu_long_fait = true;
                    return Some("menu-long");
                }
            }
        }
        if jeu.attend_clic() {
            if !self.perso_fait && jeu.persos_visibles() > 0 {
                self.perso_fait = true;
                return Some("personnage");
            }
        }
        // Choix par mots-clés affiché, texte complet.
        if !self.mot_cle_fait && jeu.en_choix() && jeu.mots_cles_page() > 0 && jeu.persos_visibles() > 0 {
            self.mot_cle_fait = true;
            return Some("mot-cle");
        }
        None
    }

    fn finies(&self) -> bool {
        if self.avec_carte {
            return self.carte_faite;
        }
        self.titre_fait && self.perso_fait && self.mot_cle_fait
    }
}

/// Exécution sans fenêtre ni son : horloge virtuelle de 16 ms par image,
/// clics simulés, premier élément de chaque choix. Compte les commandes.
fn sans_fenetre(mut jeu: Jeu, o: &Options) -> ExitCode {
    let mut audio = AudioMuet::default();
    let mut caps = Captures::default();
    let mut t = 0u32;
    let mut n = 0u64;
    while !jeu.fini && n < o.images {
        jeu.avancer(t, &Entree::default(), &mut audio);
        if let Some(dir) = &o.captures
            && let Some(nom) = caps.a_prendre(&jeu, t)
        {
            println!("capture {nom} : {}", decrire(&jeu));
            let s = jeu.composer();
            let chemin = dir.join(format!("sans-fenetre-{nom}.png"));
            if let Err(e) = prime_girl::image::ecrire_png(&chemin, s.l as u32, s.h as u32, &s.rvb()) {
                eprintln!("{e}");
            }
        }
        t = t.wrapping_add(16);
        n += 1;
    }
    println!("images : {n}, fin du script : {}", if jeu.fini { "oui" } else { "non" });
    bilan(&jeu, true);
    if jeu.journal.erreurs.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Dossier de données de l'utilisateur pour les sauvegardes (jamais le
/// dossier du jeu) : `~/Library/Application Support/prime-girl` sur macOS,
/// `$XDG_DATA_HOME/prime-girl` ou `~/.local/share/prime-girl` ailleurs.
/// Android passe le sien par `Reglages::sauvegardes`.
fn dossier_donnees() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return home.map(|h| h.join("Library/Application Support/prime-girl"));
    }
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| home.map(|h| h.join(".local/share"))).map(|d| d.join("prime-girl"))
}

/// Pour chaque rang de commande `c`, décalage (dans le code) de l'élément
/// qui suit la commande `c - 1` dans le script japonais du joueur : début
/// de l'unité de traduction (`page` dans les lots).
fn pages_japonaises(dossier: &std::path::Path) -> Option<Vec<usize>> {
    let octets = std::fs::read(dossier.join("p_girl.scr")).ok()?;
    let s = prime_girl::script::Script::charger(octets).ok()?;
    let dc = s.entete.debut_code;
    let mut res = vec![0];
    for e in s.parcourir() {
        if matches!(e.elem, prime_girl::script::Elem::Cmd(_)) {
            res.push(e.fin - dc);
        }
    }
    Some(res)
}

/// Parcours exploratoire et couverture (voir `parcours.rs`).
fn parcours(mut jeu: Jeu, graine: u64, images: u64, sauver_charger: Option<u64>, seconde: Option<Jeu>) -> ExitCode {
    use prime_girl::parcours as p;
    let prises = p::installer_politique(&mut jeu, graine);
    let mut ecarts = 0;
    let paliers = match (sauver_charger, seconde) {
        (Some(n), Some(mut r)) => {
            // Par tranches de longueur tirée au hasard (moyenne n images) :
            // sauvegarde du point de reprise dans un emplacement au hasard,
            // relue par une seconde machine ; état relu comparé à l'état
            // enregistré, puis partie rechargée comparée à la partie
            // continue après chacune des deux décisions suivantes.
            if !jeu.systeme.stockage_ok {
                eprintln!("--sauver-charger : indiquer un dossier de sauvegardes (--sauvegardes)");
                return ExitCode::FAILURE;
            }
            let c = p::sauver_charger(&mut jeu, &mut r, images, n, graine, 2);
            println!(
                "sauvegardes et rechargements : {} (sur une carte {}, sur un choix à mots-clés {}, juste après un changement de fond {}, dans un appel {}, dans des appels imbriqués {}, sans décision ensuite {})",
                c.essais, c.sur_carte, c.sur_mots_cles, c.apres_fond, c.dans_appel, c.imbriques, c.sans_decision
            );
            println!("états relus différents de l'état enregistré : {}", c.ecarts_relecture);
            println!(
                "parties rechargées différentes de la partie continue : {} ({} décisions et {} points de reprise comparés)",
                c.ecarts_continus, c.decisions_comparees, c.reprises_comparees
            );
            for d in &c.details {
                eprintln!("{d}");
            }
            ecarts = c.ecarts_relecture + c.ecarts_continus;
            Vec::new()
        }
        _ => p::tourner(&mut jeu, images, (images / 20).max(1)),
    };
    let c = p::mesurer(&jeu, &prises);
    println!("parcours exploratoire, graine {graine}, {images} images");
    let pal: Vec<String> = paliers.iter().map(|(n, k)| format!("{n}:{k}")).collect();
    println!("commandes couvertes par palier : {}", pal.join(" "));
    println!("commandes   {}", c.commandes);
    println!("textes      {}", c.textes);
    println!("étiquettes  {}", c.etiquettes);
    println!("choix       {}", c.choix);
    println!("options     {} (choix par mots-clés)", c.options);
    println!("cartes      {}", c.cartes);
    println!("lieux       {}", c.lieux);
    println!("scènes      {}", c.scenes);
    println!("fins        {} (aiguillage à 0x{:06x})", c.fins, c.aiguillage_fins.unwrap_or(0));
    let fv: Vec<String> = c.fins_vues.iter().map(|k| k.to_string()).collect();
    println!("fins atteintes (rang dans l'aiguillage) : {}", fv.join(" "));
    println!("blocs jamais exécutés (les 15 plus grands) :");
    for (a, b, n) in c.blocs.iter().take(15) {
        println!("  0x{a:06x}-0x{b:06x} : {n} éléments");
    }
    if let Ok(f) = std::env::var("PG_BLOCS") {
        // Liste complète des blocs non exécutés, pour l'analyse.
        let t: String = c.blocs.iter().map(|(a, b, n)| format!("{a:06x} {b:06x} {n}\n")).collect();
        let _ = std::fs::write(f, t);
    }
    bilan(&jeu, false);
    // Couverture affichée même en cas d'écart de sauvegarde ; l'échec n'est
    // rendu qu'à la fin.
    if jeu.journal.erreurs.is_empty() && ecarts == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Bilan du journal : sur la sortie standard en mode sans fenêtre, sur la
/// sortie d'erreur sinon.
fn bilan(jeu: &Jeu, detail: bool) {
    let j = &jeu.journal;
    let mut t = String::new();
    use std::fmt::Write;
    let _ = writeln!(t, "état : {}", jeu.etat());
    let _ = writeln!(
        t,
        "textes affichés : {} (abscisse maximale atteinte : {}, à 0x{:06x})",
        j.textes, j.x_max_texte, j.x_max_decalage
    );
    let _ = writeln!(t, "lignes coupées par le moteur : {}", j.coupures);
    let deb: Vec<String> = j.debordements.1.iter().map(|x| format!("0x{x:06x}")).collect();
    let _ = writeln!(
        t,
        "pages qui débordent (suite après un clic) : {}{}",
        j.debordements.0,
        if deb.is_empty() { String::new() } else { format!(" (premières : {})", deb.join(", ")) }
    );
    let total: u64 = j.executees.values().sum();
    let _ = writeln!(t, "commandes exécutées : {total}");
    if detail {
        for (op, c) in &j.executees {
            let _ = writeln!(t, "  {op:02x} {:<14} {c}", prime_girl::script::NOMS[*op as usize]);
        }
    }
    let ng: u64 = j.non_gerees.values().map(|v| v.0).sum();
    let _ = writeln!(t, "commandes non gérées : {ng}");
    for (k, (c, offs)) in &j.non_gerees {
        let o: Vec<String> = offs.iter().map(|x| format!("0x{x:06x}")).collect();
        let _ = writeln!(t, "  {k} : {c} (premières : {})", o.join(", "));
    }
    if !j.lieux.is_empty() {
        let _ = writeln!(t, "lieux choisis sur les cartes : {}", j.lieux.len());
    }
    if !j.erreurs.is_empty() {
        let _ = writeln!(t, "erreurs : {}", j.erreurs.len());
        for e in j.erreurs.iter().take(20) {
            let _ = writeln!(t, "  {e}");
        }
    }
    if detail { print!("{t}") } else { eprint!("{t}") }
}

#[cfg(feature = "fenetre")]
mod fenetre {
    use std::ffi::CString;
    use std::process::ExitCode;
    use std::ptr::{null, null_mut};

    use sdl3_sys::everything::*;

    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    use prime_girl::jeu::{Audio, Canal, Entree, HAUTEUR, Jeu, LARGEUR};
    use prime_girl::musique::{self, Banque, Lecteur};
    use prime_girl::son::Pcm;

    use prime_girl::plateforme;

    use super::{Captures, Options};

    fn erreur_sdl(quoi: &str) -> String {
        let e = unsafe { std::ffi::CStr::from_ptr(SDL_GetError()) };
        format!("{quoi} : {}", e.to_string_lossy())
    }

    /// Flux SDL : voix, bruitages et son des vidéos (données converties par
    /// SDL depuis le format de chaque fichier), plus un flux de musique
    /// rempli à la demande par le synthétiseur.
    struct AudioSdl {
        flux: [*mut SDL_AudioStream; 3],
        boucle: Option<Pcm>,
        /// Heure (SDL_GetTicks) où chaque canal doit avoir fini, plus une
        /// marge : garde-fou si le périphérique ne consomme pas les données.
        fin: [u64; 3],
        averti: std::cell::Cell<bool>,
        /// Voix en cours et heure de son départ, pour le niveau (lèvres).
        voix_pcm: Option<(Pcm, u64)>,
        /// Synthétiseur MIDI partagé avec le fil audio de SDL ; absent sans
        /// banque de sons.
        musique: Option<Box<Arc<Mutex<Lecteur>>>>,
        flux_musique: *mut SDL_AudioStream,
        /// Octets poussés par canal, et somme des carrés des échantillons
        /// poussés (pour la mesure du niveau).
        pousses: [u64; 3],
        carres: [f64; 3],
        echantillons: [u64; 3],
    }

    /// Mesures du son réellement demandé par le périphérique : échantillons
    /// de musique rendus à la demande du fil audio et somme de leurs carrés
    /// (×1e6), octets de voix et de bruitages consommés.
    static MUSIQUE_DEMANDES: AtomicU64 = AtomicU64::new(0);
    static MUSIQUE_CARRES: AtomicU64 = AtomicU64::new(0);

    /// Fil audio de SDL : rend la musique demandée (stéréo f32).
    unsafe extern "C" fn rendre_musique(
        donnees: *mut std::ffi::c_void, flux: *mut SDL_AudioStream, demande: std::ffi::c_int, _total: std::ffi::c_int,
    ) {
        let lecteur = unsafe { &*(donnees as *const Arc<Mutex<Lecteur>>) };
        let n = (demande.max(0) as usize / 8).max(1) * 2;
        let mut tampon = vec![0f32; n];
        if let Ok(mut l) = lecteur.lock() {
            l.rendre(&mut tampon);
        }
        let carres: f64 = tampon.iter().map(|&x| (x as f64) * (x as f64)).sum();
        MUSIQUE_DEMANDES.fetch_add(n as u64, Ordering::Relaxed);
        MUSIQUE_CARRES.fetch_add((carres * 1e6) as u64, Ordering::Relaxed);
        unsafe { SDL_PutAudioStreamData(flux, tampon.as_ptr().cast(), (n * 4) as i32) };
    }

    impl AudioSdl {
        fn ouvrir(banque: Option<&std::path::Path>) -> AudioSdl {
            let spec = SDL_AudioSpec { format: SDL_AUDIO_S16, channels: 2, freq: 44100 };
            let ouvre = || unsafe {
                let s = SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, None, null_mut());
                if s.is_null() {
                    eprintln!("{}", erreur_sdl("audio"));
                } else {
                    SDL_ResumeAudioStreamDevice(s);
                }
                s
            };
            let mut a = AudioSdl {
                flux: [ouvre(), ouvre(), ouvre()],
                boucle: None,
                fin: [0; 3],
                averti: Default::default(),
                voix_pcm: None,
                musique: None,
                flux_musique: null_mut(),
                pousses: [0; 3],
                carres: [0.0; 3],
                echantillons: [0; 3],
            };
            match banque.map(|b| Banque::charger(b).and_then(|b| Lecteur::new(&b))) {
                Some(Ok(l)) => {
                    let partage = Box::new(Arc::new(Mutex::new(l)));
                    let spec = SDL_AudioSpec { format: SDL_AUDIO_F32, channels: 2, freq: musique::FREQUENCE };
                    let ptr = &*partage as *const Arc<Mutex<Lecteur>> as *mut std::ffi::c_void;
                    let s = unsafe {
                        SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, Some(rendre_musique), ptr)
                    };
                    if s.is_null() {
                        eprintln!("{}", erreur_sdl("audio (musique)"));
                    } else {
                        unsafe { SDL_ResumeAudioStreamDevice(s) };
                        a.flux_musique = s;
                        a.musique = Some(partage);
                    }
                }
                Some(Err(e)) => eprintln!("[moteur] musique désactivée : {e}"),
                None => eprintln!("[moteur] musique désactivée : aucune banque de sons (--banque FICHIER.sf2 ou PG_BANQUE)"),
            }
            unsafe {
                let pilote = SDL_GetCurrentAudioDriver();
                if !pilote.is_null() && !a.flux[0].is_null() {
                    let nom = SDL_GetAudioDeviceName(SDL_GetAudioStreamDevice(a.flux[0]));
                    eprintln!(
                        "[moteur] audio : pilote {}, périphérique {}",
                        std::ffi::CStr::from_ptr(pilote).to_string_lossy(),
                        if nom.is_null() { "?".into() } else { std::ffi::CStr::from_ptr(nom).to_string_lossy() }
                    );
                }
            }
            a
        }

        fn rang(c: Canal) -> usize {
            match c {
                Canal::Voix => 0,
                Canal::Son => 1,
                Canal::Video => 2,
            }
        }

        fn flux(&self, c: Canal) -> *mut SDL_AudioStream {
            self.flux[Self::rang(c)]
        }

        /// Mesure (voir `MUSIQUE_DEMANDES`) : rend une ligne de bilan.
        fn mesure(&self) -> String {
            let n = MUSIQUE_DEMANDES.load(Ordering::Relaxed);
            let rms = if n > 0 { (MUSIQUE_CARRES.load(Ordering::Relaxed) as f64 / 1e6 / n as f64).sqrt() } else { 0.0 };
            let mut t = format!("musique : {n} échantillons demandés par le périphérique, RMS {rms:.4}");
            for (k, nom) in [(0, "voix"), (1, "bruitages"), (2, "vidéo")] {
                let s = self.flux[k];
                let q = if s.is_null() { 0 } else { unsafe { SDL_GetAudioStreamQueued(s) }.max(0) as u64 };
                let rms = if self.echantillons[k] > 0 { (self.carres[k] / self.echantillons[k] as f64).sqrt() / 32768.0 } else { 0.0 };
                t += &format!(" ; {nom} : {} octets consommés (RMS des données {rms:.4})", self.pousses[k].saturating_sub(q));
            }
            t
        }

        fn compter(&mut self, k: usize, p: &Pcm) {
            self.pousses[k] += (p.echantillons.len() * 2) as u64;
            self.echantillons[k] += p.echantillons.len() as u64;
            self.carres[k] += p.echantillons.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>();
        }

        fn pousser(s: *mut SDL_AudioStream, p: &Pcm) {
            let spec = SDL_AudioSpec { format: SDL_AUDIO_S16, channels: p.canaux as i32, freq: p.frequence as i32 };
            unsafe {
                SDL_SetAudioStreamFormat(s, &spec, null());
                SDL_PutAudioStreamData(s, p.echantillons.as_ptr().cast(), (p.echantillons.len() * 2) as i32);
                // Sans vidage, le rééchantillonneur garde quelques octets en
                // attente de la suite et le flux ne paraît jamais fini.
                SDL_FlushAudioStream(s);
            }
        }

        /// Relance un bruitage en boucle quand il s'épuise.
        fn entretenir(&mut self) {
            let son = self.flux(Canal::Son);
            if let Some(p) = &self.boucle
                && !son.is_null()
                && unsafe { SDL_GetAudioStreamQueued(son) } < 8192
            {
                Self::pousser(son, p);
                let p = p.clone();
                self.compter(1, &p);
            }
        }

        fn lecteur(&self) -> Option<std::sync::MutexGuard<'_, Lecteur>> {
            self.musique.as_ref().and_then(|m| m.lock().ok())
        }

        /// Retour au premier plan après `ms` de pause (son coupé par SDL) :
        /// les échéances des sons se décalent d'autant.
        fn decaler(&mut self, ms: u64) {
            for f in &mut self.fin {
                if *f > 0 {
                    *f += ms;
                }
            }
            if let Some((_, t0)) = &mut self.voix_pcm {
                *t0 += ms;
            }
        }

        fn fermer(&mut self) {
            unsafe {
                if !self.flux_musique.is_null() {
                    // Le fil audio ne lit plus le lecteur après cet appel.
                    SDL_DestroyAudioStream(self.flux_musique);
                    self.flux_musique = null_mut();
                }
            }
            self.musique = None;
        }
    }

    impl Audio for AudioSdl {
        fn jouer(&mut self, c: Canal, pcm: &Pcm, boucle: bool) {
            let s = self.flux(c);
            if s.is_null() {
                return;
            }
            unsafe {
                let q = SDL_GetAudioStreamQueued(s).max(0) as u64;
                self.pousses[Self::rang(c)] = self.pousses[Self::rang(c)].saturating_sub(q);
                SDL_ClearAudioStream(s)
            };
            Self::pousser(s, pcm);
            self.compter(Self::rang(c), pcm);
            let t = unsafe { SDL_GetTicks() };
            self.fin[Self::rang(c)] = t + pcm.duree_ms() as u64 + 1000;
            if c == Canal::Voix {
                self.voix_pcm = Some((pcm.clone(), t));
            }
            if c == Canal::Son {
                self.boucle = boucle.then(|| pcm.clone());
            }
        }
        fn arreter(&mut self, c: Canal) {
            let s = self.flux(c);
            if !s.is_null() {
                unsafe {
                    let q = SDL_GetAudioStreamQueued(s).max(0) as u64;
                    self.pousses[Self::rang(c)] = self.pousses[Self::rang(c)].saturating_sub(q);
                    SDL_ClearAudioStream(s)
                };
            }
            match c {
                Canal::Son => self.boucle = None,
                Canal::Voix => self.voix_pcm = None,
                Canal::Video => {}
            }
        }
        /// Échantillon à la position de lecture estimée (temps écoulé depuis
        /// le départ ; l'original lit le curseur DirectSound).
        fn niveau_voix(&self, seuil: i32) -> i32 {
            let Some((p, t0)) = &self.voix_pcm else { return -1 };
            if !self.en_cours(Canal::Voix) {
                return -1;
            }
            let ecoule = unsafe { SDL_GetTicks() }.saturating_sub(*t0);
            let k = (ecoule * p.frequence as u64 / 1000) as usize * p.canaux as usize;
            match p.echantillons.get(k) {
                Some(&e) => (e as i32).abs().gt(&seuil) as i32,
                None => -1,
            }
        }
        fn en_cours(&self, c: Canal) -> bool {
            let s = self.flux(c);
            if s.is_null() || unsafe { SDL_GetAudioStreamQueued(s) } <= 0 {
                return false;
            }
            if c == Canal::Son && self.boucle.is_some() {
                return true;
            }
            if unsafe { SDL_GetTicks() } > self.fin[Self::rang(c)] {
                if !self.averti.replace(true) {
                    eprintln!("[moteur] audio : le périphérique ne consomme pas les données ; fin des sons estimée par leur durée");
                }
                return false;
            }
            true
        }
        fn musique_jouer(&mut self, midi: &[u8], boucle: bool) {
            if let Some(mut l) = self.lecteur()
                && let Err(e) = l.jouer(midi, boucle)
            {
                eprintln!("[moteur] musique : {e}");
            }
        }
        fn musique_arreter(&mut self) {
            if let Some(mut l) = self.lecteur() {
                l.arreter();
            }
        }
        fn musique_en_cours(&self) -> bool {
            self.lecteur().map(|l| l.en_cours()).unwrap_or(false)
        }
        fn musique_volume(&mut self, centibels: i32) {
            if let Some(mut l) = self.lecteur() {
                l.regler_gain(musique::gain(centibels));
            }
        }
        fn volume(&mut self, c: Canal, gain: f32) {
            let s = self.flux(c);
            if !s.is_null() {
                unsafe { SDL_SetAudioStreamGain(s, gain) };
            }
        }
    }

    fn capturer(r: *mut SDL_Renderer, chemin: &std::path::Path) -> Result<(), String> {
        unsafe {
            let brut = SDL_RenderReadPixels(r, null());
            if brut.is_null() {
                return Err(erreur_sdl("lecture de l'image"));
            }
            let s = SDL_ConvertSurface(brut, SDL_PIXELFORMAT_RGB24);
            SDL_DestroySurface(brut);
            if s.is_null() {
                return Err(erreur_sdl("conversion"));
            }
            let (l, h, pas) = ((*s).w as usize, (*s).h as usize, (*s).pitch as usize);
            let px = std::slice::from_raw_parts((*s).pixels as *const u8, pas * h);
            let mut rvb = Vec::with_capacity(l * h * 3);
            for y in 0..h {
                rvb.extend_from_slice(&px[y * pas..y * pas + l * 3]);
            }
            SDL_DestroySurface(s);
            prime_girl::image::ecrire_png(chemin, l as u32, h as u32, &rvb)
        }
    }

    /// Entrées simulées à heures fixes (`--scenario`) : une ligne
    /// `<ms> <action> [arguments]`, actions `souris X Y`, `clic X Y`,
    /// `tenir X Y` (bouton gauche tenu), `droit`, `molette N`, `quitter`
    /// (demande de fermeture), `capture NOM`, `son` (ligne de mesure du son),
    /// `fin` (arrêt du programme).
    struct Scenario {
        actions: Vec<(u32, String)>,
        suivante: usize,
    }

    impl Scenario {
        fn lire(p: &std::path::Path) -> Result<Scenario, String> {
            let t = std::fs::read_to_string(p).map_err(|e| format!("{} : {e}", p.display()))?;
            let mut actions = Vec::new();
            for l in t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
                let (ms, reste) = l.split_once(' ').unwrap_or((l, ""));
                let ms = ms.parse().map_err(|_| format!("scénario : heure illisible dans « {l} »"))?;
                actions.push((ms, reste.trim().to_string()));
            }
            actions.sort_by_key(|a| a.0);
            Ok(Scenario { actions, suivante: 0 })
        }
    }

    /// Heure locale par SDL (la même fonction sert sur Android).
    fn heure_locale() -> prime_girl::chaines::DateHeure {
        unsafe {
            let mut t: SDL_Time = 0;
            let mut d: SDL_DateTime = std::mem::zeroed();
            if SDL_GetCurrentTime(&mut t) && SDL_TimeToDateTime(t, &mut d, true) {
                prime_girl::chaines::DateHeure {
                    an: d.year,
                    mois: d.month,
                    jour: d.day,
                    heure: d.hour,
                    minute: d.minute,
                    seconde: d.second,
                }
            } else {
                prime_girl::chaines::DateHeure::utc()
            }
        }
    }

    pub fn lancer(mut jeu: Jeu, o: &Options) -> ExitCode {
        unsafe {
            plateforme::avant_sdl();
            if !SDL_Init(SDL_INIT_VIDEO | SDL_INIT_AUDIO) {
                eprintln!("{}", erreur_sdl("SDL_Init"));
                return ExitCode::FAILURE;
            }
            let titre = CString::new("PRIME GIRL").unwrap();
            let (mut w, mut r) = (null_mut(), null_mut());
            if !SDL_CreateWindowAndRenderer(titre.as_ptr(), LARGEUR * 2, HAUTEUR * 2, plateforme::drapeaux_fenetre(), &mut w, &mut r) {
                eprintln!("{}", erreur_sdl("fenêtre"));
                return ExitCode::FAILURE;
            }
            SDL_SetRenderVSync(r, 1);
            // Rendu 640×480 agrandi sans déformation (bandes noires au besoin).
            SDL_SetRenderLogicalPresentation(r, LARGEUR, HAUTEUR, SDL_LOGICAL_PRESENTATION_LETTERBOX);
            let tex = SDL_CreateTexture(r, SDL_PIXELFORMAT_ARGB8888, SDL_TEXTUREACCESS_STREAMING, LARGEUR, HAUTEUR);
            SDL_SetTextureScaleMode(tex, SDL_SCALEMODE_LINEAR);
            let mut audio = AudioSdl::ouvrir(o.banque.as_deref());
            jeu.systeme.horloge = Some(Box::new(heure_locale));
            jeu.appliquer_volumes(&mut audio);
            // Android : toujours en plein écran ; le réglage SCREEN MODE y
            // est gardé mais sans effet.
            if jeu.reglages.plein_ecran && !plateforme::ANDROID {
                SDL_SetWindowFullscreen(w, true);
            }
            jeu.systeme.tactile = plateforme::ANDROID;
            if plateforme::ANDROID {
                // L'écran OPTION montre le mode réel (SCREEN).
                jeu.reglages.plein_ecran = true;
            }
            let mut scenario = match o.scenario.as_deref().map(Scenario::lire) {
                Some(Ok(s)) => Some(s),
                Some(Err(e)) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
                None => None,
            };
            let mut tenu = false;
            let mut caps = Captures { avec_carte: o.jusqua_carte, ..Captures::default() };
            let mut debut = SDL_GetTicks();
            let mut tactile = plateforme::Tactile::new(w);
            tactile.journal = o.trace;
            let mut pause = plateforme::Pause::installer();
            // Ctrl tenu (ou deux doigts) : saut de tout le texte (`Entree::saut_tout`).
            let mut saut = false;
            // Mode --jusqua-carte : horloge virtuelle tant qu'on avance seul.
            let mut virtuel = 0u32;
            let mut avance = 0u32;
            let mut souris = (0, 0);
            let mut attente_depuis: Option<u32> = None;
            let mut quitter = false;
            let mut trace_suivante = 0u32;
            while !quitter && !jeu.fini {
                let maintenant = (SDL_GetTicks() - debut) as u32;
                let mut e = Entree { souris, ..Entree::default() };
                let mut ev: SDL_Event = std::mem::zeroed();
                tactile.appui_long = !jeu.menu_ouvert();
                tactile.image();
                while SDL_PollEvent(&mut ev) {
                    if tactile.evenement(&ev) {
                        continue;
                    }
                    SDL_ConvertEventToRenderCoordinates(r, &mut ev);
                    let t = ev.r#type;
                    if t == SDL_EVENT_QUIT.0 || t == SDL_EVENT_TERMINATING.0 {
                        if plateforme::ANDROID {
                            // Activité détruite par le système : plus le
                            // temps de demander, on écrit et on sort.
                            quitter = true;
                        } else {
                            // Fermeture de la fenêtre : confirmation du moteur.
                            e.quitter = true;
                        }
                    } else if t == SDL_EVENT_MOUSE_MOTION.0 {
                        souris = (ev.motion.x as i32, ev.motion.y as i32);
                        e.mouvement = true;
                    } else if t == SDL_EVENT_MOUSE_BUTTON_DOWN.0 && ev.button.button == 1 {
                        tenu = true;
                    } else if t == SDL_EVENT_MOUSE_BUTTON_UP.0 && ev.button.button == 1 {
                        souris = (ev.button.x as i32, ev.button.y as i32);
                        e.clic = true;
                        tenu = false;
                    } else if t == SDL_EVENT_MOUSE_BUTTON_UP.0 && ev.button.button == 3 {
                        souris = (ev.button.x as i32, ev.button.y as i32);
                        e.clic_droit = true;
                    } else if t == SDL_EVENT_MOUSE_WHEEL.0 {
                        e.molette += ev.wheel.y.round() as i32;
                    } else if t == SDL_EVENT_KEY_UP.0 && (ev.key.key == SDLK_LCTRL || ev.key.key == SDLK_RCTRL) {
                        saut = false;
                    } else if t == SDL_EVENT_KEY_DOWN.0 {
                        let k = ev.key.key;
                        if k == SDLK_AC_BACK {
                            // Retour d'Android : referme le menu ouvert (comme
                            // le clic droit), sinon propose de quitter.
                            if jeu.retour_referme() {
                                e.clic_droit = true;
                            } else if jeu.retour_mode() {
                                // Galerie, scènes, musique : retour à la
                                // liste ou au titre (comme TITLE).
                                e.retour = true;
                            } else {
                                e.quitter = true;
                            }
                        } else if k == SDLK_LCTRL || k == SDLK_RCTRL {
                            // Ctrl suivi par ses événements : ceux que pousse
                            // `plateforme::Tactile` (deux doigts) ne changent
                            // pas l'état du clavier rendu par SDL_GetModState.
                            saut = true;
                        } else if k == SDLK_ESCAPE {
                            e.quitter = true;
                        } else if k == SDLK_UP {
                            e.molette += 1;
                        } else if k == SDLK_DOWN {
                            e.molette -= 1;
                        } else if k == SDLK_RETURN || k == SDLK_SPACE {
                            e.clic = true;
                        } else if k == SDLK_F12
                            && let Some(d) = &o.captures
                        {
                            let _ = capturer(r, &d.join(format!("f12-{maintenant}.png")));
                        }
                    }
                }
                if let Some(ms) = pause.prendre() {
                    // Retour au premier plan : l'horloge du jeu reprend où elle était.
                    debut += ms;
                    audio.decaler(ms);
                    eprintln!("[moteur] retour au premier plan après {ms} ms de pause");
                }
                if pause.arriere_plan() {
                    // Dernier tour avant que SDL bloque la boucle : Android
                    // peut tuer l'app ensuite sans prévenir.
                    jeu.fermer();
                    eprintln!("[moteur] arrière-plan : données globales écrites");
                }
                e.souris = souris;
                e.bouton = tenu || tactile.tenu();
                e.saut_tout = saut || (SDL_GetModState() & SDL_KMOD_CTRL) != 0;
                let mut capture_scenario = None;
                if let Some(sc) = &mut scenario {
                    while let Some((ms, a)) = sc.actions.get(sc.suivante).cloned() {
                        if ms > maintenant {
                            break;
                        }
                        sc.suivante += 1;
                        let m: Vec<&str> = a.split_whitespace().collect();
                        let xy = |i: usize| -> (i32, i32) {
                            (m.get(i).and_then(|v| v.parse().ok()).unwrap_or(0), m.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(0))
                        };
                        match m.first().copied() {
                            Some("souris") => {
                                souris = xy(1);
                                e.mouvement = true;
                            }
                            Some("clic") => {
                                souris = xy(1);
                                e.clic = true;
                                e.mouvement = true;
                            }
                            Some("tenir") => {
                                souris = xy(1);
                                e.bouton = true;
                                e.mouvement = true;
                            }
                            Some("droit") => e.clic_droit = true,
                            Some("retour") => e.retour = true,
                            Some("molette") => e.molette += m.get(1).and_then(|v| v.parse().ok()).unwrap_or(1),
                            Some("quitter") => e.quitter = true,
                            Some("capture") => capture_scenario = m.get(1).map(|s| s.to_string()),
                            Some("son") => eprintln!("[son] t={maintenant} ms : {}", audio.mesure()),
                            Some("fin") => quitter = true,
                            _ => eprintln!("[moteur] scénario : action inconnue « {a} »"),
                        }
                        e.souris = souris;
                    }
                }
                // Clics automatiques (démonstration et captures).
                if let Some(ms) = o.clic_auto {
                    if jeu.attend_clic() || jeu.en_choix() {
                        let d = *attente_depuis.get_or_insert(maintenant);
                        if maintenant >= d + ms {
                            if let Some(z) = jeu.zone_auto() {
                                e.souris = z;
                                souris = z;
                            }
                            e.clic = true;
                            attente_depuis = None;
                        }
                    } else {
                        attente_depuis = None;
                    }
                }
                if jeu.reglages.auto {
                    // Avance rapide : plusieurs centaines d'images par image
                    // affichée, sans son, jusqu'à la première carte.
                    for _ in 0..400 {
                        jeu.avancer(virtuel, &Entree::default(), &mut audio);
                        virtuel += 16;
                        if jeu.en_carte() || jeu.fini {
                            jeu.reglages.auto = false;
                            avance = virtuel.saturating_sub(maintenant);
                            break;
                        }
                    }
                } else {
                    jeu.avancer(maintenant + avance, &e, &mut audio);
                }
                audio.entretenir();
                if o.trace && maintenant >= trace_suivante {
                    eprintln!("[moteur] t={maintenant} {}", jeu.etat());
                    trace_suivante = maintenant + 2000;
                }
                let img = jeu.composer();
                SDL_UpdateTexture(tex, null(), img.px.as_ptr().cast(), LARGEUR * 4);
                SDL_SetRenderDrawColor(r, 0, 0, 0, 255);
                SDL_RenderClear(r);
                SDL_RenderTexture(r, tex, null(), null());
                if let (Some(d), Some(nom)) = (&o.captures, &capture_scenario) {
                    match capturer(r, &d.join(format!("{nom}.png"))) {
                        Ok(()) => eprintln!("[moteur] capture {nom}.png"),
                        Err(e) => eprintln!("{e}"),
                    }
                }
                // Demandes du moteur (menus).
                for dem in std::mem::take(&mut jeu.systeme.demandes) {
                    match dem {
                        prime_girl::jeu::Demande::Quitter => quitter = true,
                        // Sans objet sur Android (toujours en plein écran ;
                        // l'utilisateur quitte par Accueil).
                        prime_girl::jeu::Demande::PleinEcran(p) => {
                            if !plateforme::ANDROID {
                                SDL_SetWindowFullscreen(w, p);
                            }
                        }
                        prime_girl::jeu::Demande::Reduire => {
                            if !plateforme::ANDROID {
                                SDL_MinimizeWindow(w);
                            }
                        }
                    }
                }
                if scenario.is_none()
                    && let Some(d) = &o.captures
                    && let Some(nom) = caps.a_prendre(&jeu, maintenant)
                {
                    match capturer(r, &d.join(format!("{nom}.png"))) {
                        Ok(()) => eprintln!("[moteur] capture {nom}.png ({})", super::decrire(&jeu)),
                        Err(e) => eprintln!("{e}"),
                    }
                    if caps.finies() && o.clic_auto.is_some() {
                        quitter = true;
                    }
                }
                SDL_RenderPresent(r);
            }
            jeu.fermer();
            if scenario.is_some() {
                eprintln!("[son] fin : {}", audio.mesure());
            }
            audio.fermer();
            SDL_DestroyTexture(tex);
            SDL_DestroyRenderer(r);
            SDL_DestroyWindow(w);
            SDL_Quit();
        }
        super::bilan(&jeu, false);
        if jeu.journal.erreurs.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
    }
}
