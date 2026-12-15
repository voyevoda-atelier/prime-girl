//! Captures d'un choix par mots-clés, état normal et mot survolé, pour
//! contrôler à l'œil le rendu du survol (rouge) sur le Mac.
//!
//! `cargo run --release --example survol_mot_cle -- <dossier du jeu> <correctif> <sauvegardes> <sortie> [--police FICHIER] [--sans-gras] [--fixe] [--souris] [--n N] [--appui I]`
//!
//! Le jeu avance seul (mode automatique) ; à chacun des N premiers choix par
//! mots-clés, il écrit l'image entière sans survol, puis une planche
//! agrandie ×4 : pour chaque mot-clé, à gauche l'état normal, à droite le
//! mot survolé. Par défaut le survol est celui du doigt (`tactile`, bouton
//! tenu) ; `--souris` simule la souris. Les sorties contiennent des images
//! du jeu : ne pas les mettre dans le dépôt.
use std::path::PathBuf;

use prime_girl::image::{Surface, ecrire_png};
use prime_girl::jeu::{AudioMuet, Entree, Jeu, Reglages};
use prime_girl::police::Police;

const K: i32 = 4;

fn agrandir(s: &Surface, x: i32, y: i32, l: i32, h: i32) -> Surface {
    let mut d = Surface::new(l * K, h * K, 0xff00_0000);
    for j in 0..h * K {
        for i in 0..l * K {
            let (sx, sy) = (x + i / K, y + j / K);
            if sx >= 0 && sy >= 0 && sx < s.l && sy < s.h {
                d.px[(j * d.l + i) as usize] = s.get(sx, sy) | 0xff00_0000;
            }
        }
    }
    d
}

/// Agrandissement bilinéaire d'un facteur `f` (comme SDL_SCALEMODE_LINEAR
/// sur le téléphone : ×3,825 à l'écran intérieur), zone (x, y, l, h).
fn bilineaire(s: &Surface, x: i32, y: i32, l: i32, h: i32, f: f32) -> Surface {
    let (dl, dh) = ((l as f32 * f) as i32, (h as f32 * f) as i32);
    let mut d = Surface::new(dl, dh, 0xff00_0000);
    let px = |i: i32, j: i32| s.get(i.clamp(0, s.l - 1), j.clamp(0, s.h - 1));
    for j in 0..dh {
        for i in 0..dl {
            let (u, v) = (x as f32 + (i as f32 + 0.5) / f - 0.5, y as f32 + (j as f32 + 0.5) / f - 0.5);
            let (u0, v0) = (u.floor(), v.floor());
            let (a, b) = (u - u0, v - v0);
            let (u0, v0) = (u0 as i32, v0 as i32);
            let mut o = 0xff00_0000u32;
            for dec in [16u32, 8, 0] {
                let c = |p: u32| ((p >> dec) & 0xff) as f32;
                let r = c(px(u0, v0)) * (1.0 - a) * (1.0 - b) + c(px(u0 + 1, v0)) * a * (1.0 - b)
                    + c(px(u0, v0 + 1)) * (1.0 - a) * b + c(px(u0 + 1, v0 + 1)) * a * b;
                o |= (r.round() as u32).min(255) << dec;
            }
            d.px[(j * dl + i) as usize] = o;
        }
    }
    d
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let jeu_dir = PathBuf::from(&a[1]);
    let correctif = PathBuf::from(&a[2]);
    let sauvegardes = PathBuf::from(&a[3]);
    let sortie = PathBuf::from(&a[4]);
    let sans_gras = a.iter().any(|x| x == "--sans-gras");
    let fixe = a.iter().any(|x| x == "--fixe");
    let souris = a.iter().any(|x| x == "--souris");
    let n: usize = a.iter().position(|x| x == "--n").and_then(|i| a.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(12);
    let appui: Option<usize> = a.iter().position(|x| x == "--appui").and_then(|i| a.get(i + 1)).and_then(|v| v.parse().ok());
    std::fs::create_dir_all(&sortie).expect("sortie");
    // `--police FICHIER` : police japonaise du téléphone (Noto Sans CJK),
    // sinon celle du système.
    let pj = a.iter().position(|x| x == "--police").and_then(|i| a.get(i + 1)).cloned();
    let police = Police::trouver(pj.as_deref(), 22.0).expect("police");
    let script = correctif.join(if fixe { "p_girl-40.scr" } else { "p_girl.scr" });
    let reglages = Reglages {
        auto: true,
        script: Some(script),
        latin_proportionnel: !fixe,
        correctif: Some(correctif.clone()),
        sauvegardes: Some(sauvegardes),
        ..Reglages::default()
    };
    let mut jeu = Jeu::ouvrir(&jeu_dir, police, reglages).expect("jeu");
    jeu.police_latine(Police::arimo(22.0, 700.0));
    jeu.preparer_systeme();
    jeu.reglages.latin_proportionnel = !fixe;
    jeu.reglages.gras = !sans_gras;
    jeu.reglages.ombre = true;
    jeu.changer_gras();
    let mut audio = AudioMuet::default();
    let mut t = 0u32;
    let mut pris = 0usize;
    let mut images = 0u64;
    let mut defauts = 0usize;
    while !jeu.fini && pris < n && images < 3_000_000 {
        jeu.avancer(t, &Entree::default(), &mut audio);
        t = t.wrapping_add(16);
        images += 1;
        if !(jeu.en_choix() && !jeu.en_menu_image() && jeu.mots_cles_page() > 0) {
            continue;
        }
        let rects = jeu.rectangles_mots_cles();
        jeu.reglages.auto = false;
        jeu.systeme.tactile = !souris;
        // Image sans survol (pointeur hors de tout mot).
        jeu.avancer(t, &Entree { souris: (-1, -1), ..Entree::default() }, &mut audio);
        let normale = jeu.composer().clone();
        let nom = format!("{pris:02}-{:06x}", jeu.decalage());
        let _ = ecrire_png(&sortie.join(format!("{nom}-normal.png")), 640, 480, &normale.rvb());
        let mut bandes = Vec::new();
        for (k, &(x, y, l, h)) in rects.iter().enumerate() {
            let e = Entree { souris: (x + l / 2, y + h / 2), bouton: !souris, mouvement: true, ..Entree::default() };
            jeu.avancer(t, &e, &mut audio);
            let survol = jeu.composer().clone();
            if k == 0 {
                let _ = ecrire_png(&sortie.join(format!("{nom}-survol0.png")), 640, 480, &survol.rvb());
            }
            // Contrôles : lettres du mot restées cyan au survol (dans les
            // colonnes du mot, 6 lignes au-dessus et au-dessous, hors des
            // autres mots-clés), et texte blanc passé au rouge.
            let autre = |i: i32, j: i32| rects.iter().enumerate().any(|(m, &(ax, ay, al, ah))| m != k && i >= ax && i < ax + al && j >= ay && j < ay + ah);
            let (mut cyan, mut blanc_rouge) = (0, 0);
            for j in (y - 6).max(0)..(y + h + 6).min(480) {
                for i in x.max(0)..(x + l).min(640) {
                    let p = survol.get(i, j);
                    let (r, v, b) = ((p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff);
                    if !autre(i, j) && b > 160 && v > 160 && r < 120 {
                        cyan += 1;
                    }
                    let q = normale.get(i, j);
                    let (qr, qv, qb) = ((q >> 16) & 0xff, (q >> 8) & 0xff, q & 0xff);
                    if qr > 200 && qv > 200 && qb > 200 && r > 200 && v < 80 {
                        blanc_rouge += 1;
                    }
                }
            }
            if cyan > 0 || blanc_rouge > 0 {
                defauts += 1;
            }
            println!("{nom} mot {k} : cyan restant {cyan}, blanc passé au rouge {blanc_rouge}");
            let (cx, cy, cl, ch) = (x - 16, y - 6, l + 32, h + 12);
            bandes.push((agrandir(&normale, cx, cy, cl, ch), agrandir(&survol, cx, cy, cl, ch)));
            if k == 0 {
                let (a, b) = (bilineaire(&normale, cx, cy, cl, ch, 3.825), bilineaire(&survol, cx, cy, cl, ch, 3.825));
                let mut pl = Surface::new(a.l, a.h * 2 + 8, 0xff40_4040);
                pl.copier(0, 0, &a, 0, 0, a.l, a.h);
                pl.copier(0, a.h + 8, &b, 0, 0, b.l, b.h);
                let _ = ecrire_png(&sortie.join(format!("{nom}-ecran.png")), pl.l as u32, pl.h as u32, &pl.rvb());
            }
            println!("{nom} mot {k} : rect ({x}, {y}, {l}, {h})");
        }
        // Relâchement : le survol doit disparaître.
        jeu.avancer(t, &Entree { souris: (-1, -1), ..Entree::default() }, &mut audio);
        let apres = jeu.composer().clone();
        println!("{nom} après relâchement identique à l'état normal : {}", apres.px == normale.px);
        // Doigt levé sans clic (glissé ou appui long) au-dessus du mot : le
        // pointeur reste sur le mot, le rouge doit partir.
        let (x0, y0, l0, h0) = rects[0];
        jeu.avancer(t, &Entree { souris: (x0 + l0 / 2, y0 + h0 / 2), ..Entree::default() }, &mut audio);
        let leve = jeu.composer().clone();
        println!("{nom} doigt levé sur le mot sans clic, identique à l'état normal : {}", leve.px == normale.px);
        let l = bandes.iter().map(|(a, b)| a.l + b.l + 8).max().unwrap_or(1);
        let h: i32 = bandes.iter().map(|(a, _)| a.h + 8).sum();
        let mut planche = Surface::new(l, h.max(1), 0xff40_4040);
        let mut y = 0;
        for (a, b) in &bandes {
            planche.copier(0, y, a, 0, 0, a.l, a.h);
            planche.copier(a.l + 8, y, b, 0, 0, b.l, b.h);
            y += a.h + 8;
        }
        let _ = ecrire_png(&sortie.join(format!("{nom}-x4.png")), planche.l as u32, planche.h as u32, &planche.rvb());
        if appui == Some(pris) {
            // Appui complet au doigt sur le premier mot : 3 images sans
            // doigt, 6 doigt posé, lever (clic), puis 120 images. Chaque
            // image de la fenêtre de texte qui change est gardée.
            let (x, y, l, h) = rects[0];
            let p = (x + l / 2, y + h / 2);
            let mut prec: Option<Surface> = None;
            let mut bande = Vec::new();
            for f in 0..130 {
                let e = match f {
                    0..3 => Entree { souris: (-1, -1), ..Entree::default() },
                    3..9 => Entree { souris: p, bouton: !souris, mouvement: f == 3, ..Entree::default() },
                    9 => Entree { souris: p, clic: true, mouvement: true, ..Entree::default() },
                    _ => Entree { souris: p, ..Entree::default() },
                };
                jeu.avancer(t, &e, &mut audio);
                let img = jeu.composer().clone();
                let fen = agrandir(&img, 0, 380, 640, 100);
                if prec.as_ref().map(|q| q.px != img.px).unwrap_or(true) {
                    println!("appui image {f} (t = {t}) : {}", jeu.etat());
                    bande.push((f, fen));
                }
                prec = Some(img);
                t = t.wrapping_add(16);
            }
            for (f, s) in &bande {
                let _ = ecrire_png(&sortie.join(format!("{nom}-appui-{f:03}.png")), s.l as u32, s.h as u32, &s.rvb());
            }
        }
        jeu.reglages.auto = true;
        jeu.systeme.tactile = false;
        pris += 1;
    }
    println!("choix pris : {pris}, images : {images}, mots en défaut : {defauts}");
}
