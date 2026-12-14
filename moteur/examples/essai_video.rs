//! Essai du décodeur vidéo : `essai_video <fichier.mpg> <sortie.png> [ms]`
//! écrit l'image affichée à l'instant donné et la durée du son ;
//! `[son.wav]` : écrit aussi le son décodé.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t: u32 = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(10_000);
    let debut = std::time::Instant::now();
    let mut v = prime_girl::video::Video::ouvrir(std::path::Path::new(&a[1])).expect("ouverture");
    println!("ouverture {:?}, son {} ms, {} Hz, {} canaux", debut.elapsed(), v.duree_son_ms(), v.son.frequence, v.son.canaux);
    let d = std::time::Instant::now();
    v.avancer(t);
    println!("décodage jusqu'à {t} ms : {:?}", d.elapsed());
    let s = &v.image;
    prime_girl::image::ecrire_png(std::path::Path::new(&a[2]), s.l as u32, s.h as u32, &s.rvb()).unwrap();
    if let Some(w) = a.get(4) {
        prime_girl::musique::ecrire_wav(std::path::Path::new(w), &v.son).unwrap();
    }
}
