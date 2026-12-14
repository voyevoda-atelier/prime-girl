//! Modes du titre (galerie, relecture des scènes, salle de musique) et
//! bonus du titre, sur le vrai script : on part de l'écran titre avec des
//! données globales de test (rang de complétion, images et scènes vues),
//! on choisit l'option du titre, puis on clique dans la liste comme un
//! joueur.
//!
//! Fichiers du joueur requis : `PG_JEU` (dossier du jeu). Sans lui, les
//! tests sont sautés. Rien n'est écrit dans le dossier du jeu : les données
//! globales de test vont dans le répertoire temporaire.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use prime_girl::jeu::{AudioMuet, Entree, Jeu, Reglages};
use prime_girl::police::Police;

/// Options du titre (ordre du choix : nouvelle partie, musique, galerie,
/// scènes, bonus 1, bonus 2).
const MUSIQUE: usize = 1;
const GALERIE: usize = 2;
const SCENES: usize = 3;
const BONUS1: usize = 4;
const BONUS2: usize = 5;

struct Essai {
    j: Jeu,
    a: AudioMuet,
    t: u32,
    option: Rc<Cell<usize>>,
    dossier_sav: PathBuf,
}

impl Drop for Essai {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dossier_sav);
    }
}

/// Ouvre le jeu avec des données globales de test : une partie déjà
/// commencée (s[4]), et les `fins` premiers drapeaux de fin s[5..18]. Le
/// rang de complétion s[1] est recalculé par le titre (`reinit_partie`)
/// d'après les images vues (`marquer_vus`) et ces fins.
fn ouvrir(fins: usize, nom: &str) -> Option<Essai> {
    ouvrir_script(fins, nom, None)
}

/// Comme `ouvrir`, avec un script traduit (`PG_SCR_EN`).
fn ouvrir_script(fins: usize, nom: &str, script: Option<PathBuf>) -> Option<Essai> {
    let Some(dossier) = std::env::var_os("PG_JEU") else {
        eprintln!("PG_JEU non défini : test sauté (fichiers du jeu requis)");
        return None;
    };
    let dossier = PathBuf::from(dossier);
    let sav = std::env::temp_dir().join(format!("prime-girl-modes-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sav);
    std::fs::create_dir_all(&sav).unwrap();
    let ouvrir_jeu = || {
        let police = Police::trouver(None, 22.0).expect("police");
        let reglages = Reglages { auto: true, sauvegardes: Some(sav.clone()), script: script.clone(), ..Reglages::default() };
        let mut j = Jeu::ouvrir(&dossier, police, reglages).expect("ouverture du jeu");
        j.preparer_systeme();
        j
    };
    // Données globales de test : celles d'un premier lancement, rang changé.
    let j = ouvrir_jeu();
    let texte: String = j
        .texte_donnees_globales()
        .lines()
        .map(|l| {
            if let Some(v) = l.strip_prefix("s ") {
                let mut v: Vec<String> = v.split(' ').map(String::from).collect();
                // s[4] : une partie déjà commencée (sinon le titre n'offre
                // que NEW GAME).
                v[4] = "1".to_string();
                for x in v.iter_mut().skip(5).take(fins) {
                    *x = "1".to_string();
                }
                format!("s {}\n", v.join(" "))
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    drop(j);
    std::fs::write(sav.join("systeme.txt"), texte).unwrap();
    let mut j = ouvrir_jeu();
    j.modes_en_auto = true;
    let option = Rc::new(Cell::new(0usize));
    let o = option.clone();
    // Le titre : l'option voulue ; ailleurs (scènes rejouées, bonus), la
    // première réponse.
    j.politique = Some(Box::new(move |_, k| if k >= 3 { o.get().min(k - 1) } else { 0 }));
    Some(Essai { j, a: AudioMuet::default(), t: 0, option, dossier_sav: sav })
}

impl Essai {
    fn image(&mut self, e: &Entree) {
        self.j.avancer(self.t, e, &mut self.a);
        self.t = self.t.wrapping_add(16);
    }

    /// Avance jusqu'à `fin` (au plus `n` images) ; rend vrai si atteint.
    fn jusqua(&mut self, n: u32, fin: impl Fn(&Jeu) -> bool) -> bool {
        for _ in 0..n {
            if fin(&self.j) {
                return true;
            }
            if self.j.fini {
                return false;
            }
            self.image(&Entree::default());
        }
        fin(&self.j)
    }

    /// Du lancement à la liste du mode choisi au titre.
    fn entrer(&mut self, option: usize) {
        self.option.set(option);
        assert!(self.jusqua(400_000, |j| j.liste_mode_prete()), "liste du mode {option} jamais affichée");
    }

    /// Clic au centre de la zone de cible `cible`.
    fn cliquer(&mut self, cible: i32) {
        let z = self.j.zones_choix();
        let (_, (x, y, w, h)) = *z.iter().find(|(c, _)| *c == cible).unwrap_or_else(|| panic!("cible {cible} absente : {z:?}"));
        let p = (x + w / 2, y + h / 2);
        self.image(&Entree { souris: p, mouvement: true, ..Entree::default() });
        self.image(&Entree { souris: p, clic: true, ..Entree::default() });
    }
}

fn cibles(j: &Jeu) -> Vec<i32> {
    j.zones_choix().iter().map(|z| z.0).collect()
}

#[test]
fn galerie_vignettes_selon_les_images_vues() {
    let Some(mut e) = ouvrir(0, "galerie") else { return };
    let g0 = e.j.entete().galerie_debut();
    let nb = e.j.entete().nb_galerie();
    assert_eq!((g0, nb), (75, 205));
    // Images vues : 0, 3, 24 (page 1), 25 (page 2), 204 (dernière page).
    e.j.marquer_vus(&[0, 3, 24, 25, 204], &[]);
    e.entrer(GALERIE);
    assert_eq!(e.j.registres()[0], 2);
    // Page 1 : seules les images vues sont cliquables, cible = 75 + i ;
    // NEXT et RETURN, pas de PREV.
    assert_eq!(cibles(&e.j), vec![g0, g0 + 3, g0 + 24, -2, -3]);
    let z = e.j.zones_choix();
    assert_eq!(z[0].1, (36, 36, 80, 60));
    assert_eq!(z[1].1, (36 + 3 * 88, 36, 80, 60));
    assert_eq!(z[2].1, (36 + 4 * 88, 36 + 4 * 68, 80, 60));
    // Page suivante.
    e.cliquer(-2);
    assert!(e.jusqua(1000, |j| j.liste_mode_prete()));
    assert_eq!(e.j.pages_modes().0, 1);
    assert_eq!(cibles(&e.j), vec![g0 + 25, -2, -1, -3]);
    // Dernière page (8) : 205 = 8 × 25 + 5, pas de NEXT.
    for p in 2..=8 {
        e.cliquer(-2);
        assert!(e.jusqua(1000, |j| j.liste_mode_prete()));
        assert_eq!(e.j.pages_modes().0, p);
    }
    assert_eq!(cibles(&e.j), vec![g0 + 204, -1, -3]);
    // Une image : plein écran, puis un clic ramène à la liste.
    e.cliquer(g0 + 204);
    assert_eq!(e.j.vue_galerie().map(|v| v.0), Some(g0 + 204));
    e.image(&Entree { clic: true, ..Entree::default() });
    assert_eq!(e.j.vue_galerie(), None);
    assert!(e.j.liste_mode_prete());
    // Retour Android pendant une image : liste ; sur la liste : titre.
    e.cliquer(g0 + 204);
    e.image(&Entree { retour: true, ..Entree::default() });
    assert!(e.j.liste_mode_prete());
    e.image(&Entree { clic_droit: true, ..Entree::default() });
    assert!(!e.j.en_mode());
    assert_eq!(e.j.registres()[0], 0);
}

#[test]
fn galerie_image_large_defile() {
    let Some(mut e) = ouvrir(0, "large") else { return };
    // Image 224 : 1280 × 480 (hors de la plage des images doubles 266..279).
    e.j.marquer_vus(&[224 - 75, 266 - 75], &[]);
    e.entrer(GALERIE);
    for _ in 0..(224 - 75) / 25 {
        e.cliquer(-2);
        assert!(e.jusqua(1000, |j| j.liste_mode_prete()));
    }
    e.cliquer(224);
    let x0 = e.j.vue_galerie().unwrap().1;
    for _ in 0..20 {
        e.image(&Entree::default());
    }
    let x1 = e.j.vue_galerie().unwrap().1;
    assert!(x1 > x0, "défilement automatique attendu ({x0} → {x1})");
    e.image(&Entree { clic: true, ..Entree::default() });
    // Image double 266 : jamais défilée.
    for _ in 0..(266 - 224) / 25 + 1 {
        if e.j.zones_choix().iter().any(|z| z.0 == 266) {
            break;
        }
        e.cliquer(-2);
        assert!(e.jusqua(1000, |j| j.liste_mode_prete()));
    }
    e.cliquer(266);
    for _ in 0..20 {
        e.image(&Entree::default());
    }
    assert_eq!(e.j.vue_galerie(), Some((266, 0, 0)));
}

#[test]
fn salle_de_musique() {
    let Some(mut e) = ouvrir(0, "musique") else { return };
    e.entrer(MUSIQUE);
    assert_eq!(e.j.registres()[0], 5);
    let mut attendu: Vec<i32> = (0..16).collect();
    attendu.extend([-4, -3]);
    assert_eq!(cibles(&e.j), attendu);
    let z = e.j.zones_choix();
    assert_eq!(z[0].1, (48, 48, 192, 40));
    assert_eq!(z[8].1, (252, 48, 192, 40));
    e.cliquer(5);
    assert_eq!(e.j.morceau_salle(), Some(5));
    assert!(e.j.liste_mode_prete(), "la liste reste affichée pendant la lecture");
    e.cliquer(-4);
    assert!(e.j.liste_mode_prete());
    e.cliquer(-3);
    assert!(!e.j.en_mode());
}

/// Toutes les scènes vues : chacune se lance avec l'état que prépare
/// l'exécutable (r[0] = 3, g et pile laissés tels quels), se joue jusqu'à
/// `fin_rejeu`, et ramène à la liste sans toucher aux données globales.
#[test]
fn relecture_des_scenes() {
    let Some(mut e) = ouvrir(0, "scenes") else { return };
    let nb = e.j.entete().nb_table64() as usize;
    assert_eq!(nb, 53);
    let toutes: Vec<usize> = (0..nb).collect();
    // Rang 2 (≥ 51 % des images) : l'option SCENE REPLAY apparaît.
    let images: Vec<usize> = (0..121).collect();
    e.j.marquer_vus(&images, &toutes[1..]);
    e.entrer(SCENES);
    assert_eq!(e.j.registres()[0], 3);
    // Scène 0 pas vue : pas de zone ; la cible est l'entrée de table64.
    let t64 = e.j.entete().table64.clone();
    assert_eq!(cibles(&e.j)[..3], [t64[1], t64[2], t64[3]]);
    e.j.marquer_vus(&[], &[0]);
    e.cliquer(-2);
    assert!(e.jusqua(1000, |j| j.liste_mode_prete()));
    e.cliquer(-1);
    assert!(e.jusqua(1000, |j| j.liste_mode_prete()));
    assert_eq!(cibles(&e.j)[0], t64[0]);
    let globales = e.j.texte_donnees_globales();
    let g_titre = e.j.variables_g().to_vec();
    let pile = e.j.profondeur();
    assert_eq!(pile, 1, "le titre appelle les modes par `appel` : une adresse de retour");
    for i in 0..nb {
        let page = (i / 25) as i32;
        while e.j.pages_modes().1 != page {
            e.cliquer(if e.j.pages_modes().1 < page { -2 } else { -1 });
            assert!(e.jusqua(1000, |j| j.liste_mode_prete()));
        }
        let r_avant = *e.j.registres();
        e.cliquer(t64[i]);
        assert_eq!(e.j.scene_rejouee(), Some(i), "scène {i} non lancée");
        assert_eq!(e.j.registres()[0], 3);
        if i == 0 {
            // Entrée : rien d'autre ne change que ce que la scène pose
            // elle-même (g[0], g[2] : jour et moment).
            let g = e.j.variables_g();
            for k in 0..g.len() {
                if k != 0 && k != 2 {
                    assert_eq!(g[k], g_titre[k], "g[{k}] changé à l'entrée de la scène 0");
                }
            }
            assert_eq!(&e.j.registres()[1..], &r_avant[1..]);
        }
        assert!(
            e.jusqua(2_000_000, |j| j.liste_mode_prete() && j.scene_rejouee().is_none()),
            "scène {i} : pas revenue à la liste (décalage 0x{:x})",
            e.j.decalage()
        );
        assert_eq!(e.j.registres()[0], 3, "scène {i} : mode perdu");
        assert_eq!(e.j.profondeur(), pile, "scène {i} : pile changée");
        assert_eq!(e.j.pages_modes().1, page, "scène {i} : retour à une autre page");
    }
    // Données globales : s[] et scènes vues inchangés. Comme dans
    // l'original (FUN_00412e70, sans condition), chaque fond affiché marque
    // son image vue et chaque texte est marqué lu : `galerie` et `lu` ne
    // peuvent que gagner des 1.
    let apres = e.j.texte_donnees_globales();
    for (a, b) in globales.lines().zip(apres.lines()) {
        if a.starts_with("lu ") || a.starts_with("galerie ") {
            assert!(a.bytes().zip(b.bytes()).all(|(x, y)| x == y || (x == b'0' && y == b'1')), "{} perdu", &a[..a.find(' ').unwrap()]);
        } else {
            assert_eq!(a, b, "donnée globale changée par les rejeux");
        }
    }
    e.cliquer(-3);
    assert!(!e.j.en_mode());
}

/// Bonus du titre (options 5 et 6, ouvertes aux rangs 4 et 5) : ils se
/// lancent, se jouent jusqu'au bout et reviennent au choix du titre.
#[test]
fn bonus_du_titre() {
    // Rang 4 : 91 % des images ; rang 5 : toutes et les 13 fins.
    for (fins, option, etiquette) in [(0, BONUS1, 36usize), (13, BONUS2, 37)] {
        let Some(mut e) = ouvrir(fins, &format!("bonus{option}")) else { return };
        let toutes: Vec<usize> = (0..205).collect();
        e.j.marquer_vus(&toutes, &[]);
        e.option.set(option);
        assert!(e.jusqua(400_000, |j| j.en_choix() && j.registres()[0] == 0), "choix du titre jamais atteint");
        let titre = e.j.decalage();
        let et = e.j.entete().etiquettes.clone();
        let debut = et[etiquette].0 as usize;
        let fin = et.get(etiquette + 1).map(|x| x.0 as usize).filter(|&f| f > debut).unwrap_or(usize::MAX);
        // Un pas : le titre choisit l'option ; puis le bonus se joue.
        e.image(&Entree::default());
        let mut dans_bonus = 0u64;
        let mut images = 0u64;
        let revenu = loop {
            if e.j.fini || images > 6_000_000 {
                break false;
            }
            let d = e.j.decalage();
            if d >= debut && d < fin.max(debut + 1) {
                dans_bonus += 1;
            }
            if dans_bonus > 0 && d == titre && e.j.en_choix() {
                break true;
            }
            e.image(&Entree::default());
            images += 1;
        };
        assert!(dans_bonus > 0, "bonus {option} jamais commencé");
        assert!(revenu, "bonus {option} : pas de retour au titre (0x{:x}, {images} images)", e.j.decalage());
        assert!(e.j.journal.erreurs.is_empty(), "bonus {option} : {:?}", e.j.journal.erreurs);
        eprintln!("bonus {option} : {images} images, retour au titre");
    }
}


/// Unités de texte affichées par chaque scène rejouée, comparées à la liste
/// établie par lecture du script (`PG_REJEU_TSV` : colonnes scène, entrée,
/// identifiant `décalage_rang`). Chaque scène est rejouée avec plusieurs
/// politiques de choix ; toute unité affichée doit figurer dans la liste,
/// et la réunion doit la couvrir.
#[test]
fn relecture_contre_la_liste_des_unites() {
    let Some(tsv) = std::env::var_os("PG_REJEU_TSV") else {
        eprintln!("PG_REJEU_TSV non défini : test sauté");
        return;
    };
    let texte = std::fs::read_to_string(tsv).unwrap();
    let mut attendu: Vec<std::collections::BTreeSet<usize>> = vec![Default::default(); 53];
    for l in texte.lines().filter(|l| !l.starts_with('#') && !l.starts_with("scene")) {
        let c: Vec<&str> = l.split('\t').collect();
        let i: usize = c[0].parse().unwrap();
        let off = usize::from_str_radix(c[2].split('_').next().unwrap(), 16).unwrap();
        attendu[i].insert(off);
    }
    let mut vu: Vec<std::collections::BTreeSet<usize>> = vec![Default::default(); 53];
    // Graines 0 à 15 : les 53 scènes de suite dans une même visite de la
    // liste (une scène hérite des g posés par les précédentes) ; 16 à 18 :
    // chaque scène depuis une entrée fraîche (retour au titre, dont
    // `reinit_partie` remet g à zéro, puis SCENE REPLAY de nouveau).
    let mut vu_frais: Vec<std::collections::BTreeSet<usize>> = vec![Default::default(); 53];
    for graine in 0..19usize {
        let fraiche = graine >= 16;
        let graine_pol = if fraiche { graine - 16 } else { graine };
        let Some(mut e) = ouvrir(0, &format!("unites{graine}")) else { return };
        let images: Vec<usize> = (0..121).collect();
        let toutes: Vec<usize> = (0..53).collect();
        e.j.marquer_vus(&images, &toutes);
        e.entrer(SCENES);
        let compteur = Rc::new(Cell::new(0usize));
        let c2 = compteur.clone();
        // Politique des choix dans les scènes : 0, 1, 2, puis pseudo-hasard.
        e.j.politique = Some(Box::new(move |_, k| {
            c2.set(c2.get().wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407 + graine_pol));
            if graine_pol < 3 { graine_pol % k } else { (c2.get() >> 33) % k }
        }));
        let dc = e.j.entete().debut_code;
        // Une unité : une suite d'éléments de texte (nom, lignes, options
        // d'un choix) ; elle est désignée par son premier élément.
        let el = e.j.elements();
        let est_texte = |k: usize| matches!(el[k].elem, prime_girl::script::Elem::Texte { .. });
        let textes: Vec<(usize, usize)> =
            (0..el.len()).filter(|&k| est_texte(k) && (k == 0 || !est_texte(k - 1))).map(|k| (k, el[k].debut - dc)).collect();
        let t64 = e.j.entete().table64.clone();
        let g_titre = e.j.variables_g().to_vec();
        for i in 0..53 {
            if fraiche && i > 0 {
                // Retour au titre (le choix du titre répond SCENES) puis
                // nouvelle entrée dans la liste : la politique des scènes
                // reste en place (les choix du titre ont 6 options et plus,
                // ceux des scènes moins ; voir plus bas).
                e.cliquer(-3);
                assert!(!e.j.en_mode());
                let pol = e.j.politique.take();
                let o = e.option.clone();
                e.j.politique = Some(Box::new(move |_, k| if k >= 3 { o.get().min(k - 1) } else { 0 }));
                e.entrer(SCENES);
                e.j.politique = pol;
                assert_eq!(e.j.variables_g(), &g_titre[..], "entrée fraîche : g hérité");
            }
            let page = (i / 25) as i32;
            while e.j.pages_modes().1 != page {
                e.cliquer(if e.j.pages_modes().1 < page { -2 } else { -1 });
                assert!(e.jusqua(1000, |j| j.liste_mode_prete()));
            }
            let avant = e.j.couverture.clone();
            e.cliquer(t64[i]);
            assert!(e.jusqua(2_000_000, |j| j.liste_mode_prete() && j.scene_rejouee().is_none()));
            for &(k, off) in &textes {
                if e.j.couverture[k] > avant[k] {
                    vu[i].insert(off);
                    if fraiche {
                        vu_frais[i].insert(off);
                    }
                }
            }
        }
    }
    let frais: usize = vu_frais.iter().map(|s| s.len()).sum();
    eprintln!("entrée fraîche (graines 16 à 18) : {frais} unités affichées");
    let mut hors = 0;
    let mut manquants = 0;
    for i in 0..53 {
        let h: Vec<_> = vu[i].difference(&attendu[i]).collect();
        let m = attendu[i].difference(&vu[i]).count();
        if m > 0 {
            eprintln!("scène {i} : non atteintes {:x?}", attendu[i].difference(&vu[i]).collect::<Vec<_>>());
        }
        if !h.is_empty() {
            eprintln!("scène {i} : {} unités affichées hors liste, ex. 0x{:x}", h.len(), h[0]);
        }
        hors += h.len();
        manquants += m;
    }
    let total: usize = attendu.iter().map(|s| s.len()).sum();
    eprintln!("unités : {total} dans la liste, {} affichées, {hors} hors liste, {manquants} non atteintes", vu.iter().map(|s| s.len()).sum::<usize>());
    assert_eq!(hors, 0);
    // Deux unités jamais affichées en rejeu, quel que soit l'ordre (elles
    // demandent des g que l'entrée du titre ne pose pas) ; voir la fiche.
    assert!(manquants <= 2, "{manquants} unités non atteintes");
}

impl Essai {
    /// Liste des scènes à la page `page`.
    fn page_scenes(&mut self, page: i32) {
        while self.j.pages_modes().1 != page {
            self.cliquer(if self.j.pages_modes().1 < page { -2 } else { -1 });
            assert!(self.jusqua(1000, |j| j.liste_mode_prete()));
        }
    }

    /// Scène `i` de `table64` lancée depuis la liste, puis jouée jusqu'au
    /// retour à la liste.
    fn jouer_scene(&mut self, i: usize) {
        self.page_scenes((i / 25) as i32);
        let t64 = self.j.entete().table64.clone();
        self.cliquer(t64[i]);
        assert_eq!(self.j.scene_rejouee(), Some(i), "scène {i} non lancée");
        assert!(
            self.jusqua(2_000_000, |j| j.liste_mode_prete() && j.scene_rejouee().is_none()),
            "scène {i} : pas revenue à la liste (décalage 0x{:x})",
            self.j.decalage()
        );
    }
}

/// Relecture E2 : une scène quittée par Retour au milieu d'un
/// sous-programme ne laisse pas son adresse de retour sur la pile. La
/// scène 9 est interrompue 12 fois dans la même visite de la liste (avec la
/// pile de 10 niveaux de l'original, l'appel suivant échouait dès la 9e),
/// puis deux scènes sont jouées en entier.
#[test]
fn scenes_interrompues_dans_un_sous_programme() {
    let Some(mut e) = ouvrir(0, "interruptions") else { return };
    let toutes: Vec<usize> = (0..53).collect();
    let images: Vec<usize> = (0..121).collect();
    e.j.marquer_vus(&images, &toutes);
    e.entrer(SCENES);
    let t64 = e.j.entete().table64.clone();
    let base = e.j.profondeur();
    assert_eq!(base, 1);
    for n in 0..12 {
        e.cliquer(t64[9]);
        assert_eq!(e.j.scene_rejouee(), Some(9));
        // Aucune sauvegarde dans un mode, même appelée directement.
        assert!(e.j.sauver_emplacement(0).is_err());
        let d0 = e.j.profondeur();
        e.jusqua(2_000_000, |j| j.profondeur() > d0 || j.scene_rejouee().is_none());
        assert!(e.j.profondeur() > d0, "interruption {n} : la scène 9 n'est pas entrée dans un sous-programme");
        e.image(&Entree { retour: true, ..Entree::default() });
        assert!(e.jusqua(1000, |j| j.liste_mode_prete()), "interruption {n} : pas de retour à la liste");
        assert_eq!(e.j.profondeur(), base, "interruption {n} : pile non rétablie");
        assert_eq!(e.j.registres()[0], 3);
        assert!(e.j.journal.erreurs.is_empty(), "interruption {n} : {:?}", e.j.journal.erreurs);
    }
    for i in [9, 39] {
        e.jouer_scene(i);
        assert_eq!(e.j.profondeur(), base, "scène {i} : pile");
        assert!(e.j.journal.erreurs.is_empty(), "scène {i} : {:?}", e.j.journal.erreurs);
    }
    e.cliquer(-3);
    assert!(!e.j.en_mode());
}

/// Relecture E1 : changer de police (script libre ↔ script coupé à 40
/// colonnes, OPTION) pendant une scène rejouée puis sur la liste. Le mode
/// reste ouvert, rien ne sort du script, la scène va jusqu'au bout et la
/// liste reprend les cibles du script chargé. Requiert `PG_SCR_EN` (le
/// `p_girl-40.scr` est cherché à côté).
#[test]
fn changement_de_police_dans_un_mode() {
    let Some(en) = std::env::var_os("PG_SCR_EN").map(PathBuf::from) else {
        eprintln!("PG_SCR_EN non défini : test sauté");
        return;
    };
    let en40 = en.with_file_name("p_girl-40.scr");
    let Some(mut e) = ouvrir_script(0, "police", Some(en.clone())) else { return };
    let toutes: Vec<usize> = (0..53).collect();
    let images: Vec<usize> = (0..121).collect();
    e.j.marquer_vus(&images, &toutes);
    e.entrer(SCENES);
    let t64 = e.j.entete().table64.clone();
    // Pendant une scène rejouée, une page de texte affichée.
    e.page_scenes(0);
    e.cliquer(t64[9]);
    assert!(e.jusqua(2_000_000, |j| j.reprise().is_some()), "scène 9 : aucune page");
    for _ in 0..30 {
        e.image(&Entree::default());
    }
    assert_eq!(e.j.scene_rejouee(), Some(9));
    e.j.changer_script(&en40, &mut e.a).expect("changement de script");
    assert!(e.j.en_mode(), "mode perdu après le changement de script");
    assert_eq!(e.j.scene_rejouee(), Some(9));
    assert_eq!(e.j.registres()[0], 3);
    assert!(
        e.jusqua(2_000_000, |j| j.liste_mode_prete() && j.scene_rejouee().is_none()),
        "scène 9 : pas revenue à la liste après le changement (0x{:x}, fini {})",
        e.j.decalage(),
        e.j.fini
    );
    assert_eq!(e.j.profondeur(), 1);
    assert!(e.j.journal.erreurs.is_empty(), "{:?}", e.j.journal.erreurs);
    // Sur la liste, après une scène finie : la liste reste, avec les
    // cibles du script rechargé.
    e.j.changer_script(&en, &mut e.a).expect("changement de script");
    assert!(e.j.en_mode() && e.j.scene_rejouee().is_none());
    assert!(e.jusqua(1000, |j| j.liste_mode_prete()), "liste non redessinée");
    // Les deux scripts du correctif ont la même taille (une espace devient
    // une fin de ligne) : mêmes décalages, mais pas les mêmes éléments.
    let t64b = e.j.entete().table64.clone();
    assert_eq!(cibles(&e.j)[0], t64b[0]);
    e.jouer_scene(20);
    e.cliquer(-3);
    assert!(!e.j.en_mode());
    assert_eq!(e.j.registres()[0], 0);
    assert!(e.j.journal.erreurs.is_empty(), "{:?}", e.j.journal.erreurs);
}
