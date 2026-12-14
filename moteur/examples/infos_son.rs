//! Durée et format d'une voix (`.vc`) ou d'un son (`.se`) du joueur.
//! `cargo run --example infos_son -- <dossier du jeu> vc|se <n>`
use prime_girl::{archive::Archive, son};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dossier, genre, n) = (&a[1], &a[2], a[3].parse::<usize>().expect("numéro"));
    let mut ar = Archive::ouvrir(&std::path::Path::new(dossier).join(format!("p_girl.{genre}"))).expect("archive");
    let o = ar.lire(n).expect("entrée");
    let p = if genre == "vc" { son::decoder_mp3(o) } else { son::decoder_wav(&o) }.expect("décodage");
    println!("{genre} {n} : {} Hz, {} canaux, {} échantillons, {} ms", p.frequence, p.canaux, p.echantillons.len(), p.duree_ms());
}
