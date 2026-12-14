//! Robustesse des fichiers de sauvegarde (relecture R1 à R5).
//!
//! - Un emplacement coupé à n'importe quel octet n'est jamais chargé avec un
//!   état faux : il est refusé, ou (coupé seulement après `fin`) chargé à
//!   l'identique ; il est montré comme abîmé dans la liste.
//! - Version inconnue, valeur hors des bornes, champ répété : refus.
//! - `systeme.txt` coupé à chaque fin de ligne : la copie `systeme.bak` est
//!   reprise (images vues et fins intactes) ; sans copie, le fichier abîmé
//!   est gardé à part et un avis s'affiche : jamais de remise à zéro
//!   silencieuse.
//!
//! Fichiers du joueur requis : `PG_JEU` (dossier du jeu). Sans lui, les
//! tests sont sautés.

use std::path::{Path, PathBuf};

use prime_girl::jeu::{AudioMuet, Entree, Jeu, Reglages};
use prime_girl::police::Police;

fn dossier_jeu() -> Option<PathBuf> {
    let d = std::env::var_os("PG_JEU").map(PathBuf::from);
    if d.is_none() {
        eprintln!("PG_JEU non défini : test sauté (fichiers du jeu requis)");
    }
    d
}

fn temporaire(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("prime-girl-fichiers-{}-{nom}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ouvrir(jeu: &Path, sauv: &Path) -> Jeu {
    let police = Police::trouver(None, 22.0).expect("police");
    let reglages = Reglages { auto: true, sauvegardes: Some(sauv.to_path_buf()), ..Reglages::default() };
    let mut j = Jeu::ouvrir(jeu, police, reglages).expect("ouverture");
    j.preparer_systeme();
    j
}

fn jouer(j: &mut Jeu, images: u32) {
    let mut a = AudioMuet::default();
    for i in 0..images {
        j.avancer(i * 16, &Entree::default(), &mut a);
    }
}

/// Fins de ligne (positions juste après chaque `\n`, et 0).
fn fins_de_ligne(o: &[u8]) -> Vec<usize> {
    let mut v = vec![0];
    v.extend(o.iter().enumerate().filter(|(_, c)| **c == b'\n').map(|(i, _)| i + 1));
    v
}

#[test]
fn emplacement_coupe_jamais_charge_a_moitie() {
    let Some(jeu) = dossier_jeu() else { return };
    let sauv = temporaire("emplacement");
    let mut j = ouvrir(&jeu, &sauv);
    jouer(&mut j, 30_000);
    j.sauver_emplacement(0).expect("sauvegarde");
    let complet = j.octets_emplacement(0).unwrap();
    let texte = String::from_utf8(complet.clone()).unwrap();
    assert!(texte.starts_with("# PRIME GIRL") && texte.contains("\nversion 2\n") && texte.ends_with("\nfin\n"));

    // Référence : état après chargement du fichier entier.
    let mut a = AudioMuet::default();
    let mut lecteur = ouvrir(&jeu, &sauv);
    assert!(!lecteur.charger_octets(&complet, &mut a).expect("fichier entier"));
    let attendu = lecteur.etat_courant();

    let lignes = fins_de_ligne(&complet);
    let (mut refuses, mut acceptes) = (0, 0);
    for n in 0..complet.len() {
        let coupe = &complet[..n];
        match lecteur.charger_octets(coupe, &mut a) {
            Ok(_) => {
                acceptes += 1;
                // Seul « fin » sans son retour à la ligne peut manquer.
                assert_eq!(n, complet.len() - 1, "coupé à {n} octets et pourtant accepté");
                assert_eq!(lecteur.etat_courant(), attendu, "coupé à {n} : état différent");
            }
            Err(e) => {
                refuses += 1;
                assert!(!e.en.is_empty() && !e.fr.is_empty());
            }
        }
        if lignes.contains(&n) {
            assert!(n == complet.len() || lecteur.charger_octets(coupe, &mut a).is_err(), "fin de ligne {n} acceptée");
        }
    }
    eprintln!("{} coupes : {refuses} refusées, {acceptes} acceptée (sans le dernier retour à la ligne)", complet.len());

    // Un emplacement coupé est montré comme abîmé dans la liste.
    let coupe = &complet[..lignes[lignes.len() / 2]];
    std::fs::write(sauv.join("emplacement-02.txt"), coupe).unwrap();
    let mut liste = ouvrir(&jeu, &sauv);
    liste.lire_emplacements();
    assert_eq!(liste.emplacements_abimes(), vec![1]);
    assert!(liste.charger_emplacement(1, &mut a).is_err());
    assert!(liste.charger_emplacement(0, &mut a).is_ok());
    let _ = std::fs::remove_dir_all(&sauv);
}

#[test]
fn emplacement_valeurs_et_versions() {
    let Some(jeu) = dossier_jeu() else { return };
    let sauv = temporaire("valeurs");
    let mut j = ouvrir(&jeu, &sauv);
    jouer(&mut j, 30_000);
    j.sauver_emplacement(0).expect("sauvegarde");
    let texte = String::from_utf8(j.octets_emplacement(0).unwrap()).unwrap();
    let mut a = AudioMuet::default();
    let mut lecteur = ouvrir(&jeu, &sauv);
    let remplacer = |cle: &str, ligne: &str| -> String {
        texte.lines().map(|l| if l.split(' ').next() == Some(cle) { ligne.to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n"
    };
    // Valeurs hors des bornes ou illisibles : refus (R5).
    for (cle, ligne) in [
        ("effet-durable", "effet-durable 24 99999999"),
        ("effet-durable", "effet-durable 99 0"),
        ("son-boucle", "son-boucle 100000"),
        ("musique", "musique 400 1"),
        ("perso", "perso 3 70000 861 0 0 4 0"),
        ("fond", "fond 1 999999 0 0"),
        ("fond", "fond 1 10 0 99999"),
        ("plage-variante", "plage-variante 7"),
        ("boutons-menu", "boutons-menu 0 2 0"),
        ("texte-instant", "texte-instant 5"),
        ("g", "g 1 2 3"),
        ("position", "position 99999999 0 0"),
    ] {
        let t = remplacer(cle, ligne);
        assert!(lecteur.charger_octets(t.as_bytes(), &mut a).is_err(), "accepté : {ligne}");
    }
    // Champ répété : refus.
    let t = texte.replace("son-boucle", "son-boucle -1\nson-boucle");
    assert!(lecteur.charger_octets(t.as_bytes(), &mut a).is_err());
    // Version inconnue : refus avec un message clair (R2).
    let t = texte.replace("\nversion 2\n", "\nversion 3\n");
    let e = lecteur.charger_octets(t.as_bytes(), &mut a).unwrap_err();
    assert!(e.en.contains("version 3"), "{}", e.en);
    // Version 1 (sans « fin ») : acceptée, même état.
    lecteur.charger_octets(texte.as_bytes(), &mut a).unwrap();
    let attendu = lecteur.etat_courant();
    let t = texte.replace("\nversion 2\n", "\nversion 1\n").replace("fin\n", "");
    lecteur.charger_octets(t.as_bytes(), &mut a).expect("version 1");
    assert_eq!(lecteur.etat_courant(), attendu);
    // Version 2 sans « fin » : refus (R1).
    let t = texte.replace("fin\n", "");
    assert!(lecteur.charger_octets(t.as_bytes(), &mut a).is_err());
    // Script dont les commandes ont changé (autre version du correctif) :
    // repli sur les ancres, signalé (R8), même position.
    let t: String = texte
        .lines()
        .map(|l| if l.starts_with("empreinte-commandes ") { "empreinte-commandes 0123456789abcdef".to_string() } else { l.to_string() })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    assert!(lecteur.charger_octets(t.as_bytes(), &mut a).expect("repli sur les ancres"), "autre script signalé");
    assert_eq!(lecteur.etat_courant(), attendu);
    let _ = std::fs::remove_dir_all(&sauv);
}

#[test]
fn systeme_coupe_jamais_remis_a_zero_en_silence() {
    let Some(jeu) = dossier_jeu() else { return };
    let sauv = temporaire("systeme");
    let mut j = ouvrir(&jeu, &sauv);
    jouer(&mut j, 60_000);
    j.fermer();
    // Progression marquée : fins vues (s[5] à s[17]) posées à la main dans
    // le fichier écrit par le moteur.
    let p = sauv.join("systeme.txt");
    let ecrit = std::fs::read_to_string(&p).unwrap();
    let complet: String = ecrit
        .lines()
        .map(|l| {
            if let Some(v) = l.strip_prefix("s ") {
                let s: Vec<String> = v.split(' ').enumerate().map(|(i, x)| if (5..18).contains(&i) { "1".into() } else { x.into() }).collect();
                format!("s {}", s.join(" "))
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    assert!(complet.ends_with("\nfin\n") && complet.contains("galerie ") && complet.contains('1'));
    std::fs::write(&p, &complet).unwrap();
    std::fs::write(sauv.join("systeme.bak"), &complet).unwrap();
    let reference = ouvrir(&jeu, &sauv).texte_donnees_globales();
    assert!(reference.contains(" 1 1 1 1 1 1 1 1 1 1 1 1 1"), "fins relues");

    let octets = complet.as_bytes();
    let lignes = fins_de_ligne(octets);
    for &n in &lignes {
        if n == octets.len() {
            continue;
        }
        // Avec la copie de secours : rien de perdu.
        for f in std::fs::read_dir(&sauv).unwrap().flatten() {
            if f.file_name().to_string_lossy().contains("abime") {
                std::fs::remove_file(f.path()).unwrap();
            }
        }
        std::fs::write(&p, &octets[..n]).unwrap();
        std::fs::write(sauv.join("systeme.bak"), &complet).unwrap();
        let g = ouvrir(&jeu, &sauv);
        assert_eq!(g.texte_donnees_globales(), reference, "coupé à {n} octets, avec systeme.bak");
        assert!(g.avis().is_none());
        let abime = sauv.join("systeme-abime-1.txt");
        assert_eq!(std::fs::read(&abime).unwrap(), &octets[..n], "fichier abîmé gardé à part ({n})");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), reference, "systeme.txt réécrit complet ({n})");
        std::fs::remove_file(&abime).unwrap();

        // Sans copie : avis à l'écran, fichier abîmé gardé, jamais écrasé.
        std::fs::write(&p, &octets[..n]).unwrap();
        std::fs::remove_file(sauv.join("systeme.bak")).unwrap();
        let mut g = ouvrir(&jeu, &sauv);
        assert!(g.avis().is_some(), "coupé à {n} sans copie : pas d'avis");
        g.fermer();
        assert_eq!(std::fs::read(&abime).unwrap(), &octets[..n]);
        std::fs::remove_file(&abime).unwrap();
    }
    // Coupé seulement après « fin » (dernier retour à la ligne) : lu tel quel.
    std::fs::write(&p, &octets[..octets.len() - 1]).unwrap();
    std::fs::write(sauv.join("systeme.bak"), "abîmé").unwrap();
    let g = ouvrir(&jeu, &sauv);
    assert_eq!(g.texte_donnees_globales(), reference);
    eprintln!("{} coupes de systeme.txt vérifiées", lignes.len() - 1);
    let _ = std::fs::remove_dir_all(&sauv);
}

/// Suggestion 4 de la relecture des modes : quand `systeme.txt` et
/// `systeme.bak` sont abîmés tous les deux, les deux sont mis de côté ;
/// l'écriture suivante ne remplace pas la copie abîmée.
#[test]
fn systeme_bak_abime_mis_de_cote() {
    let Some(jeu) = dossier_jeu() else { return };
    let sauv = temporaire("bak");
    let mut j = ouvrir(&jeu, &sauv);
    jouer(&mut j, 20_000);
    j.fermer();
    let p = sauv.join("systeme.txt");
    let complet = std::fs::read(&p).unwrap();
    let (moitie, tiers) = (&complet[..complet.len() / 2], &complet[..complet.len() / 3]);
    std::fs::write(&p, moitie).unwrap();
    std::fs::write(sauv.join("systeme.bak"), tiers).unwrap();
    let mut g = ouvrir(&jeu, &sauv);
    let avis = g.avis().expect("avis attendu").to_string();
    assert!(avis.contains("systeme-abime-1.txt") && avis.contains("systeme-abime-2.txt"), "{avis}");
    // La partie continue et les données globales sont réécrites : les
    // copies abîmées restent telles quelles.
    jouer(&mut g, 20_000);
    g.fermer();
    assert_eq!(std::fs::read(sauv.join("systeme-abime-1.txt")).unwrap(), moitie);
    assert_eq!(std::fs::read(sauv.join("systeme-abime-2.txt")).unwrap(), tiers, "copie abîmée gardée");
    assert!(std::fs::read_to_string(&p).unwrap().ends_with("\nfin\n"));
    assert!(std::fs::read_to_string(sauv.join("systeme.bak")).unwrap().ends_with("\nfin\n"));
    let _ = std::fs::remove_dir_all(&sauv);
}

/// Suggestion 5 : les fichiers de la version 1 (sans ligne `fin`, écrits
/// avant le 14/12/2026) restent lus. Un emplacement version 1 posé dans le
/// dossier est listé comme bon et se charge dans le même état que sa
/// version 2 ; un `systeme.txt` version 1 garde la progression.
#[test]
fn fichiers_version_1_lus() {
    let Some(jeu) = dossier_jeu() else { return };
    let sauv = temporaire("v1");
    let mut j = ouvrir(&jeu, &sauv);
    jouer(&mut j, 30_000);
    j.sauver_emplacement(0).expect("sauvegarde");
    j.fermer();
    let v2 = String::from_utf8(j.octets_emplacement(0).unwrap()).unwrap();
    let v1 = v2.replace("\nversion 2\n", "\nversion 1\n").replace("fin\n", "");
    assert!(!v1.contains("fin") && v1.contains("\nversion 1\n"));
    std::fs::write(sauv.join("emplacement-02.txt"), &v1).unwrap();
    let globales = std::fs::read_to_string(sauv.join("systeme.txt")).unwrap();
    let globales_v1 = globales.replace("\nversion 2\n", "\nversion 1\n").replace("fin\n", "");
    std::fs::write(sauv.join("systeme.txt"), &globales_v1).unwrap();
    std::fs::remove_file(sauv.join("systeme.bak")).unwrap();
    let mut a = AudioMuet::default();
    let mut l = ouvrir(&jeu, &sauv);
    assert!(l.avis().is_none(), "systeme.txt version 1 refusé : {:?}", l.avis());
    assert_eq!(l.texte_donnees_globales(), globales, "progression relue de la version 1");
    l.lire_emplacements();
    assert!(l.emplacements_abimes().is_empty());
    l.charger_emplacement(0, &mut a).expect("version 2");
    let attendu = l.etat_courant();
    l.charger_emplacement(1, &mut a).expect("version 1");
    assert_eq!(l.etat_courant(), attendu);
    let _ = std::fs::remove_dir_all(&sauv);
}

/// Un `systeme.bak` plus riche (images vues en plus) que la progression
/// écrite n'est jamais remplacé : il est gardé sous `systeme-ancien-1.txt`
/// avant que la nouvelle copie de secours soit écrite (14/12/2026, après
/// les fichiers vides trouvés sur l'émulateur).
#[test]
fn systeme_bak_plus_riche_garde_a_part() {
    let Some(jeu) = dossier_jeu() else { return };
    let sauv = temporaire("riche");
    let mut j = ouvrir(&jeu, &sauv);
    jouer(&mut j, 10_000);
    j.fermer();
    let p = sauv.join("systeme.txt");
    let a = std::fs::read_to_string(&p).unwrap();
    let riche: String = a
        .lines()
        .map(|l| match l.strip_prefix("galerie ") {
            Some(b) => format!("galerie {}\n", "1".repeat(b.len())),
            None => format!("{l}\n"),
        })
        .collect();
    assert_ne!(riche, a);
    std::fs::write(sauv.join("systeme.bak"), &riche).unwrap();
    let mut g = ouvrir(&jeu, &sauv);
    assert!(g.avis().is_none());
    jouer(&mut g, 40_000);
    g.fermer();
    assert_eq!(std::fs::read_to_string(sauv.join("systeme-ancien-1.txt")).unwrap(), riche, "copie plus riche gardée");
    let nouveau = std::fs::read(&p).unwrap();
    assert_ne!(nouveau, a.as_bytes(), "la progression a changé");
    assert_eq!(std::fs::read(sauv.join("systeme.bak")).unwrap(), nouveau, "systeme.bak = systeme.txt relu");
    let _ = std::fs::remove_dir_all(&sauv);
}

/// Un `systeme.txt` présent mais illisible (droits) n'est jamais remplacé :
/// avis à l'écran, et la progression n'est plus écrite de la session.
#[cfg(unix)]
#[test]
fn systeme_illisible_jamais_ecrase() {
    use std::os::unix::fs::PermissionsExt;
    let Some(jeu) = dossier_jeu() else { return };
    let sauv = temporaire("illisible");
    let mut j = ouvrir(&jeu, &sauv);
    jouer(&mut j, 10_000);
    j.fermer();
    let p = sauv.join("systeme.txt");
    let avant = std::fs::read(&p).unwrap();
    let bak_avant = std::fs::read(sauv.join("systeme.bak")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&p).is_ok() {
        eprintln!("droits sans effet (super-utilisateur ?) : test sauté");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }
    let mut g = ouvrir(&jeu, &sauv);
    let avis = g.avis().expect("avis attendu").to_string();
    assert!(avis.contains("systeme.txt"), "{avis}");
    jouer(&mut g, 40_000);
    g.fermer();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), avant, "systeme.txt intact");
    assert_eq!(std::fs::read(sauv.join("systeme.bak")).unwrap(), bak_avant, "systeme.bak intact");
    let mut noms: Vec<_> = std::fs::read_dir(&sauv).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    noms.sort();
    assert_eq!(noms, ["systeme.bak", "systeme.txt"]);
    let _ = std::fs::remove_dir_all(&sauv);
}
