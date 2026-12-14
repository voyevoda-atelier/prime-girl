//! Planche contact des images de `p_girl.dat` du joueur, pour repérer les
//! images qui contiennent du texte (inventaire des textes hors script).
//! `cargo run --release --example planche_contact -- <dossier du jeu> <début> <fin> <sortie.png> [colonnes] [échelle]`
//! Chaque vignette garde les proportions (réduite d'un facteur `échelle`,
//! 3 par défaut) et porte son rang en haut à gauche. La sortie contient des
//! images du jeu : ne pas la mettre dans le dépôt.
use prime_girl::archive::Archive;
use prime_girl::image::{Surface, decoder, ecrire_png};
use prime_girl::police::Police;

fn reduire(s: &Surface, k: i32) -> Surface {
    let (l, h) = ((s.l / k).max(1), (s.h / k).max(1));
    let mut d = Surface::new(l, h, 0xff00_0000);
    for y in 0..h {
        for x in 0..l {
            let (mut r, mut v, mut b) = (0u32, 0u32, 0u32);
            for dy in 0..k {
                for dx in 0..k {
                    let p = s.get(x * k + dx, y * k + dy);
                    r += (p >> 16) & 0xff;
                    v += (p >> 8) & 0xff;
                    b += p & 0xff;
                }
            }
            let n = (k * k) as u32;
            d.px[(y * l + x) as usize] = 0xff00_0000 | ((r / n) << 16) | ((v / n) << 8) | (b / n);
        }
    }
    d
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dossier = std::path::Path::new(&a[1]);
    let (debut, fin): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let sortie = std::path::Path::new(&a[4]);
    let colonnes: i32 = a.get(5).map(|x| x.parse().unwrap()).unwrap_or(6);
    let k: i32 = a.get(6).map(|x| x.parse().unwrap()).unwrap_or(3);
    let mut ar = Archive::ouvrir(&dossier.join("p_girl.dat")).expect("p_girl.dat");
    let police = Police::trouver(None, 14.0).expect("police");
    let mut vignettes = Vec::new();
    for n in debut..=fin.min(ar.len().saturating_sub(2)) {
        let o = ar.lire(n).expect("entrée");
        match decoder(&o) {
            Ok(s) => vignettes.push((n, reduire(&s, k))),
            Err(e) => eprintln!("{n} : {e}"),
        }
    }
    let cl = vignettes.iter().map(|(_, s)| s.l).max().unwrap_or(1).min(1400 / colonnes);
    let ch = vignettes.iter().map(|(_, s)| s.h).max().unwrap_or(1).min(if k == 1 { 1200 } else { 400 });
    let lignes = (vignettes.len() as i32 + colonnes - 1) / colonnes;
    let (pl, ph) = (colonnes * (cl + 4), lignes * (ch + 4));
    let mut p = Surface::new(pl, ph, 0xff40_4040);
    let mut etiquettes = Surface::new(pl, ph, 0);
    for (i, (n, s)) in vignettes.iter().enumerate() {
        let (x, y) = ((i as i32 % colonnes) * (cl + 4), (i as i32 / colonnes) * (ch + 4));
        p.copier(x, y, s, 0, 0, s.l.min(cl), s.h.min(ch));
        let t = format!("{n}");
        let mut cx = x + 2;
        for c in t.chars() {
            police.dessiner(&mut etiquettes, cx + 1, y + 1, c, 0x000000);
            cx += police.dessiner(&mut etiquettes, cx, y, c, 0xffff00);
        }
    }
    p.poser_couche(&etiquettes);
    ecrire_png(sortie, pl as u32, ph as u32, &p.rvb()).expect("écriture");
    println!("{} images, {}×{} px", vignettes.len(), pl, ph);
}
