//! Le décodeur Rust doit découper `p_girl.scr` exactement comme le prototype
//! Python `outils/pg_script.py` : même liste (décalage, code, opérandes) sur
//! le script entier.
//!
//! Le jeu n'est pas dans le dépôt : le test lit le dossier du joueur donné
//! par la variable d'environnement `PG_JEU` (dossier contenant
//! `p_girl.scr`). Sans elle, le test est sauté (message sur la sortie).
//! `PG_SCR` désigne un autre script à comparer (script traduit, par
//! exemple).

use std::path::PathBuf;
use std::process::Command;

#[test]
fn decoupage_identique_au_prototype_python() {
    let Some(jeu) = std::env::var_os("PG_JEU") else {
        eprintln!("PG_JEU non défini : test sauté (dossier du jeu requis)");
        return;
    };
    let scr = match std::env::var_os("PG_SCR") {
        Some(f) => PathBuf::from(f),
        None => PathBuf::from(jeu).join("p_girl.scr"),
    };
    let octets = std::fs::read(&scr).expect("lecture de p_girl.scr");
    let script = prime_girl::script::Script::charger(octets).expect("en-tête");
    let dc = script.entete.debut_code;
    let rust: Vec<String> = script.parcourir().iter().map(|e| e.canon(dc)).collect();

    let outil = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../outils/pg_canon.py");
    let sortie = Command::new("python3")
        .arg("-I")
        .arg(&outil)
        .arg(&scr)
        .output()
        .expect("lancement de python3");
    assert!(sortie.status.success(), "pg_canon.py : {}", String::from_utf8_lossy(&sortie.stderr));
    let texte = String::from_utf8(sortie.stdout).expect("sortie UTF-8");
    let python: Vec<&str> = texte.lines().collect();

    let n = rust.len().min(python.len());
    for i in 0..n {
        assert_eq!(rust[i], python[i], "premier écart à l'élément {i}");
    }
    assert_eq!(rust.len(), python.len(), "nombre d'éléments différent");
    let cmds = rust.iter().filter(|l| l.as_bytes().get(7) == Some(&b'C')).count();
    let textes = rust.iter().filter(|l| l.as_bytes().get(7) == Some(&b'T')).count();
    eprintln!("{} éléments identiques ({cmds} commandes, {textes} textes)", rust.len());
}
