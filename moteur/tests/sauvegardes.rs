//! Sauvegardes valables d'une langue à l'autre (relecture, point R1).
//!
//! Le jeu japonais tourne seul ; à des moments tirés au hasard, son point de
//! reprise est écrit, puis relu par le jeu chargé avec le script anglais.
//! On vérifie que l'état relu est le même (variables, registres, fond,
//! personnages, musique, positions par rang de commande, sans repli) et que,
//! repris des deux côtés, le jeu passe ensuite par les mêmes choix dans le
//! même ordre.
//!
//! Fichiers du joueur requis : `PG_JEU` (dossier du jeu) et `PG_SCR_EN`
//! (script anglais réinjecté). Sans eux, le test est sauté.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use prime_girl::jeu::{AudioMuet, Entree, Jeu, Reglages};
use prime_girl::police::Police;
use prime_girl::script::Elem;

fn ouvrir(jeu: &PathBuf, script: Option<PathBuf>) -> Jeu {
    let police = Police::trouver(None, 22.0).expect("police");
    let reglages = Reglages { auto: true, script, ..Reglages::default() };
    Jeu::ouvrir(jeu, police, reglages).expect("ouverture du jeu")
}

/// Fait tourner `j` jusqu'à `n` choix (ou la limite d'images) avec une
/// politique fixe ; rend les rangs de commande des choix rencontrés.
fn choix_suivants(j: &mut Jeu, n: usize, t0: u32) -> Vec<u32> {
    // La politique choisit d'après le rang de commande du choix (le même
    // dans les deux langues), pas d'après son décalage en octets.
    let dc = j.entete().debut_code;
    let rang: std::collections::HashMap<usize, u32> = j
        .elements()
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e.elem, Elem::Cmd(_)))
        .map(|(i, e)| (e.debut - dc, j.rangs().ancre(i).commande))
        .collect();
    let vus: Rc<RefCell<Vec<usize>>> = Rc::default();
    let v = vus.clone();
    j.politique = Some(Box::new(move |off, k| {
        v.borrow_mut().push(off);
        (rang.get(&off).copied().unwrap_or(0) as usize * 7 + 3) % k
    }));
    let mut a = AudioMuet::default();
    let mut t = t0;
    for _ in 0..200_000 {
        if j.fini || vus.borrow().len() >= n {
            break;
        }
        j.avancer(t, &Entree::default(), &mut a);
        t = t.wrapping_add(16);
    }
    let offs = vus.borrow().clone();
    offs.iter()
        .map(|&o| {
            let i = j.index_absolu(dc + o).expect("choix hors du script");
            j.rangs().ancre(i).commande
        })
        .collect()
}

#[test]
fn sauvegarde_japonaise_relue_en_anglais() {
    let (Some(dossier), Some(en)) = (std::env::var_os("PG_JEU"), std::env::var_os("PG_SCR_EN")) else {
        eprintln!("PG_JEU ou PG_SCR_EN non défini : test sauté (fichiers du jeu requis)");
        return;
    };
    let dossier = PathBuf::from(dossier);
    let en = PathBuf::from(en);
    let mut ja = ouvrir(&dossier, None);
    let lecteur_en = ouvrir(&dossier, Some(en.clone()));
    assert_eq!(ja.empreinte_commandes, lecteur_en.empreinte_commandes, "mêmes commandes dans les deux scripts");
    assert_ne!(ja.empreinte_script, lecteur_en.empreinte_script);
    prime_girl::parcours::installer_politique(&mut ja, 5);

    let mut a = AudioMuet::default();
    let mut t = 0u32;
    let mut hasard = 0x9e37_79b9_7f4a_7c15u64;
    let mut essais = 0;
    while essais < 12 {
        hasard ^= hasard << 13;
        hasard ^= hasard >> 7;
        hasard ^= hasard << 17;
        let images = 2_000 + hasard % 30_000;
        for _ in 0..images {
            ja.avancer(t, &Entree::default(), &mut a);
            t = t.wrapping_add(16);
        }
        let Some(rep) = ja.reprise().cloned() else { continue };
        essais += 1;
        let texte = ja.ecrire_reprise(&rep);

        // Relu par le même script : identique, positions comprises.
        let l = ja.lire_reprise(&texte).expect("relecture japonaise");
        assert_eq!(l.inexactes, 0);
        assert!(!l.autre_script);
        assert_eq!(l.reprise, rep, "relecture par le script qui a sauvegardé");

        // Relu par le script anglais.
        let l = lecteur_en.lire_reprise(&texte).expect("relecture anglaise");
        assert_eq!(l.inexactes, 0, "positions retrouvées exactement");
        assert!(!l.autre_script);
        let r_en = l.reprise;
        let (ra, re) = (ja.rangs(), lecteur_en.rangs());
        assert_eq!(ra.ancre(rep.elem), re.ancre(r_en.elem), "même position");
        let pa: Vec<_> = rep.pile.iter().map(|&e| ra.ancre(e)).collect();
        let pe: Vec<_> = r_en.pile.iter().map(|&e| re.ancre(e)).collect();
        assert_eq!(pa, pe, "même pile d'appels");
        assert_eq!((rep.g.clone(), rep.r, rep.fond, rep.fond_xy, rep.persos), (r_en.g.clone(), r_en.r, r_en.fond, r_en.fond_xy, r_en.persos));
        assert_eq!((rep.musique, rep.son_boucle, rep.effet_durable), (r_en.musique, r_en.son_boucle, r_en.effet_durable));
        // Même genre d'élément à la reprise : texte contre texte, ou la même
        // commande octet pour octet.
        let (ea, ee) = (&ja.elements()[rep.elem], &lecteur_en.elements()[r_en.elem]);
        match (&ea.elem, &ee.elem) {
            (Elem::Texte { .. }, Elem::Texte { .. }) => {}
            (Elem::Cmd(x), Elem::Cmd(y)) => assert_eq!(x.canon(), y.canon()),
            _ => panic!("reprise sur des éléments de genres différents"),
        }

        // Reprise des deux côtés, puis les 6 choix suivants.
        let mut j1 = ouvrir(&dossier, None);
        let mut j2 = ouvrir(&dossier, Some(en.clone()));
        j1.restaurer(&rep, 0, &mut a);
        j2.restaurer(&r_en, 0, &mut a);
        let c1 = choix_suivants(&mut j1, 6, 16);
        let c2 = choix_suivants(&mut j2, 6, 16);
        assert!(!c1.is_empty() || j1.fini);
        assert_eq!(c1, c2, "mêmes choix après la reprise (essai {essais})");
        // (Les variables g ne sont pas comparées ici : chaque côté s'arrête
        // à l'image où il atteint son 6ᵉ choix, plus ou moins loin après.)
        eprintln!("essai {essais} : reprise à la commande {}, {} choix suivis identiques", ra.ancre(rep.elem).commande, c1.len());
    }
}

/// Dossier de sauvegardes temporaire propre à un essai.
pub fn dossier_temporaire(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("prime-girl-essai-{}-{nom}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("dossier temporaire");
    d
}

/// Relecture E1 : une sauvegarde rechargée doit redonner la **partie
/// continue**, pas seulement l'instantané enregistré. À des moments tirés
/// au hasard (dont des choix à mots-clés, des cartes et des changements de
/// fond, presque toujours dans des appels imbriqués), le jeu japonais
/// sauvegarde dans un fichier ; une seconde machine le charge — avec le
/// script japonais, puis avec le script anglais — et rejoue les mêmes
/// décisions ; après chaque décision et à chaque point de reprise suivant,
/// les deux états doivent être égaux. Avec le point de reprise pris avant
/// le retrait des personnages (code d'avant la correction), ce test échoue.
#[test]
fn rechargement_egal_partie_continue() {
    let (Some(dossier), Some(en)) = (std::env::var_os("PG_JEU"), std::env::var_os("PG_SCR_EN")) else {
        eprintln!("PG_JEU ou PG_SCR_EN non défini : test sauté (fichiers du jeu requis)");
        return;
    };
    let dossier = PathBuf::from(dossier);
    for (nom, autre) in [("ja-ja", None), ("ja-en", Some(PathBuf::from(&en)))] {
        let sauv = dossier_temporaire(nom);
        let police = Police::trouver(None, 22.0).expect("police");
        let reglages = Reglages { auto: true, sauvegardes: Some(sauv.clone()), ..Reglages::default() };
        let mut c = Jeu::ouvrir(&dossier, police, reglages).expect("ouverture");
        c.preparer_systeme();
        prime_girl::parcours::installer_politique(&mut c, 3);
        let mut r = ouvrir(&dossier, autre);
        let res = prime_girl::parcours::sauver_charger(&mut c, &mut r, 200_000, 2500, 3, 2);
        eprintln!("{nom} : {res:?}");
        assert_eq!(res.ecarts_relecture, 0, "{nom} : {:?}", res.details);
        assert_eq!(res.ecarts_continus, 0, "{nom} : {:?}", res.details);
        assert!(res.essais >= 40, "{nom} : trop peu d'essais");
        assert!(res.sur_carte > 0 && res.sur_mots_cles > 0 && res.apres_fond > 0 && res.imbriques > 0, "{nom} : cas manquants {res:?}");
        assert!(res.reprises_comparees > 500 && res.decisions_comparees > 50, "{nom} : trop peu de comparaisons");
        let _ = std::fs::remove_dir_all(&sauv);
    }
}
