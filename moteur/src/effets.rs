//! Effets du gestionnaire d'effets de l'original (objet à 0x6928 octets :
//! liste 0 de 104 places de 0x74 octets à +8, liste 1 de 128 places à
//! +0x2f28 ; FUN_0040cb40 appelle pour chaque place occupée la fonction de
//! son type, table à 0x8551ac remplie en 0x40c840).
//!
//! Ce module reprend les effets que le script de PRIME GIRL emploie en
//! dehors des fondus : neige (types 0x16 et 0x17), pluie (0x18), secousse
//! (0x0b), fond animé (0x15), attente d'un type d'effet (0x13) et puce
//! (FUN_0040d680). Chaque fonction cite celle qu'elle reproduit ; « lu »
//! dans les commentaires = lu dans l'exécutable 1.01.
//!
//! Le temps des effets est le temps de jeu cumulé (`[base + 0x4c]`,
//! FUN_00415ae0) ; la durée d'une image vaut au moins 16 ms
//! (FUN_0040f720 : `max(travail + 1, [app + 0x28])`, `[app + 0x28]` = 0x10
//! dans FUN_0040eb80). Les effets qui tirent au hasard à chaque image
//! (neige, pluie, secousse) sont donc avancés ici par pas de 16 ms, quelle
//! que soit la fréquence de l'écran.

use crate::image::Surface;

/// Durée minimale d'une image de l'original (ms).
pub const PERIODE_IMAGE: u32 = 16;
/// Places de la liste 1 : (0x6928 − 0x2f28) / 0x74.
pub const PLACES_LISTE1: usize = 128;

/// `rand()` de la CRT Microsoft (FUN_0042aa6e) suivi de `% n` (FUN_00415b20).
#[derive(Clone, Debug)]
pub struct Alea(pub u32);

impl Alea {
    pub fn tirer(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(214013).wrapping_add(2531011);
        (((self.0 >> 16) & 0x7fff) as i32) % n.max(1)
    }
}

/// Progression d'un effet (FUN_0040d9c0, FUN_0040da00, FUN_0040d970) :
/// valeur de `amp` vers 0 (décroissante) ou de 0 vers `amp`.
#[derive(Clone, Debug)]
pub struct Progression {
    pub debut: u32,
    pub fin: u32,
    pub duree: u32,
    pub amp: i32,
    pub croissante: bool,
}

impl Progression {
    /// FUN_0040d9c0(place, ±amp, début, durée) : fin = début + durée − 16.
    pub fn new(amp_signe: i32, debut: u32, duree: u32) -> Progression {
        let fin = if duree != 0 { debut.wrapping_add(duree).wrapping_sub(16) } else { debut };
        Progression { debut, fin, duree, amp: amp_signe.abs(), croissante: amp_signe >= 0 }
    }

    /// FUN_0040d970 : rend (valeur, finie). À la fin, la place est libérée
    /// et la valeur vaut l'extrémité.
    pub fn valeur(&self, t: u32) -> (i32, bool) {
        let amp = self.amp as u32;
        let (mut v, finie) = if t < self.fin {
            (((t.wrapping_sub(self.debut)).wrapping_mul(amp) / self.duree.max(1)) as i32, false)
        } else {
            (amp as i32, true)
        };
        if amp == 0 {
            v = 100;
        }
        if !self.croissante {
            v = self.amp - v;
        }
        (v, finie)
    }
}

/// Mélange à clé (FUN_0040bbe0) : d += ((s − d) × alpha) >> 7, alpha borné
/// à 128, les pixels de la couleur clé (0x00RRGGBB) sont sautés.
#[allow(clippy::too_many_arguments)]
pub fn fondre_cle(dst: &mut Surface, alpha: i32, cle: Option<u32>, x: i32, y: i32, src: &Surface, sx: i32, sy: i32, w: i32, h: i32) {
    if alpha <= 0 {
        return;
    }
    let a = alpha.min(0x80);
    let (mut x, mut y, mut sx, mut sy, mut w, mut h) = (x, y, sx, sy, w, h);
    if w == 0 {
        w = src.l;
    }
    if h == 0 {
        h = src.h;
    }
    if x < 0 {
        w += x;
        sx -= x;
        x = 0;
    } else if dst.l <= w + x {
        w = dst.l - x;
    }
    if y < 0 {
        h += y;
        sy -= y;
        y = 0;
    } else if dst.h <= h + y {
        h = dst.h - y;
    }
    // Bornes de la source (l'original ne les contrôle pas).
    w = w.min(src.l - sx);
    h = h.min(src.h - sy);
    if w <= 0 || h <= 0 || sx < 0 || sy < 0 {
        return;
    }
    for j in 0..h {
        let d0 = ((y + j) * dst.l + x) as usize;
        let s0 = ((sy + j) * src.l + sx) as usize;
        for i in 0..w as usize {
            let s = src.px[s0 + i];
            if let Some(k) = cle
                && s & 0xff_ffff == k & 0xff_ffff
            {
                continue;
            }
            let d = dst.px[d0 + i];
            let m = |dec: u32| -> u32 {
                let (sv, dv) = (((s >> dec) & 0xff) as i32, ((d >> dec) & 0xff) as i32);
                ((((sv - dv) * a) >> 7) + dv) as u32 & 0xff
            };
            dst.px[d0 + i] = 0xff00_0000 | m(16) << 16 | m(8) << 8 | m(0);
        }
    }
}

// ----- Neige (k = 0x17 de l'op 0x1a ; FUN_0040d310, FUN_0040dac0,
// FUN_0040e8e0, FUN_0040e920) -----

/// Rectangles (x, y, l, h) des trois flocons dans l'image 15 de
/// `p_girl.dat` : FUN_0040cc40(0xf, 0, 0, 8, 8, 0, 6, 0xe, 0, 4) appelé à
/// l'initialisation (lu ; enregistrements de 16 octets à +0x6928).
pub const FLOCONS: [(i32, i32, i32, i32); 3] = [(0, 0, 8, 8), (8, 0, 6, 6), (14, 0, 4, 4)];
/// Trait de pluie dans la même image (FUN_0040ea80 : x 0, y 8, 2 × 0x30).
pub const TRAIT_PLUIE: (i32, i32, i32, i32) = (0, 8, 2, 0x30);
/// Intervalle entre deux flocons selon b (table 0x439444, lu).
pub const INTERVALLE_NEIGE: [u32; 3] = [0, 100, 400];
/// Flocons créés d'avance quand a ≠ 0 (table 0x43944c, lu).
pub const PRECHAUFFAGE: [i32; 3] = [118, 44, 12];

#[derive(Clone, Debug)]
pub struct Flocon {
    prog: Progression,
    classe: usize,
    phase: f32,
    pas_phase: f32,
    vitesse: f32,
    var_vitesse: f32,
    x_base: f32,
    y: f32,
    ms_image: u32,
    /// Dernier dessin : x, y, alpha (0..128).
    pub trace: (i32, i32, i32),
}

/// Générateur de neige (type 0x16).
#[derive(Clone, Debug)]
pub struct Neige {
    prochain: u32,
    intervalle: u32,
}

/// Pluie (type 0x18) : `nb` traits par image.
#[derive(Clone, Debug)]
pub struct Pluie {
    pub nb: i32,
    traits: Vec<(i32, i32, i32)>,
}

/// Place occupée de la liste 1.
#[derive(Clone, Debug)]
pub enum Place {
    /// Type 0x16.
    Neige(Neige),
    /// Type 0x17.
    Flocon(Flocon),
    /// Type 0x18.
    Pluie(Pluie),
}

impl Place {
    pub fn genre(&self) -> i32 {
        match self {
            Place::Neige(_) => 0x16,
            Place::Flocon(_) => 0x17,
            Place::Pluie(_) => 0x18,
        }
    }
}

/// Liste 1 du gestionnaire d'effets (non bloquante) : 128 places mises à
/// jour dans l'ordre, dessinées par-dessus la scène et sous la fenêtre de
/// texte. L'ordre des places compte : il fixe l'ordre des tirages au sort.
#[derive(Clone, Debug)]
pub struct Liste1 {
    pub places: Vec<Option<Place>>,
}

impl Default for Liste1 {
    fn default() -> Self {
        Liste1 { places: vec![None; PLACES_LISTE1] }
    }
}

impl Liste1 {
    pub fn vide(&self) -> bool {
        self.places.iter().all(|p| p.is_none())
    }

    /// Une place de ce type existe (FUN_0040e710 parcourt les deux listes).
    pub fn a_type(&self, genre: i32) -> bool {
        self.places.iter().flatten().any(|p| p.genre() == genre)
    }

    pub fn nb_flocons(&self) -> usize {
        self.places.iter().flatten().filter(|p| p.genre() == 0x17).count()
    }

    /// FUN_0040d8a0 : place existante de ce type, sinon la première libre.
    fn place_de(&self, genre: i32) -> Option<usize> {
        self.places
            .iter()
            .position(|p| p.as_ref().map(|q| q.genre()) == Some(genre))
            .or_else(|| self.places.iter().position(|p| p.is_none()))
    }

    /// FUN_0040d310(a, b) : b < 0 arrête le générateur (et, si a ≠ 0, ôte
    /// tous les flocons) ; sinon le règle, et a ≠ 0 crée d'avance
    /// `PRECHAUFFAGE[b]` flocons répartis sur la hauteur.
    pub fn neige(&mut self, a: i32, b: i32, t: u32, ms_image: u32, alea: &mut Alea) {
        let Some(i) = self.place_de(0x16) else { return };
        if b < 0 {
            self.places[i] = None;
            if a != 0 {
                for p in self.places.iter_mut() {
                    if matches!(p, Some(Place::Flocon(_))) {
                        *p = None;
                    }
                }
            }
            return;
        }
        let b = (b as usize).min(2);
        match &mut self.places[i] {
            Some(Place::Neige(n)) => n.intervalle = INTERVALLE_NEIGE[b],
            p => *p = Some(Place::Neige(Neige { prochain: 0, intervalle: INTERVALLE_NEIGE[b] })),
        }
        if a != 0 {
            for _ in 0..PRECHAUFFAGE[b] {
                self.creer_flocon(true, t, ms_image, alea);
            }
        }
    }

    /// FUN_0040d480(a) : a < 1 arrête la pluie, sinon a traits par image.
    pub fn pluie(&mut self, a: i32) {
        let Some(i) = self.place_de(0x18) else { return };
        if a < 1 {
            self.places[i] = None;
        } else {
            match &mut self.places[i] {
                Some(Place::Pluie(p)) => p.nb = a,
                p => *p = Some(Place::Pluie(Pluie { nb: a, traits: Vec::new() })),
            }
        }
    }

    /// FUN_0040dac0 : un flocon dans la première place libre (FUN_0040d840).
    /// `prechauffe` : hauteur et opacité de départ tirées au sort.
    fn creer_flocon(&mut self, prechauffe: bool, t: u32, ms_image: u32, alea: &mut Alea) {
        let Some(i) = self.places.iter().position(|p| p.is_none()) else { return };
        let (l, h) = (640i32, 480i32);
        let mut amp = 100;
        let mut y0 = 0;
        if prechauffe {
            let p = alea.tirer(0x40);
            amp = 100 - p / 2;
            y0 = (h / 64) * p;
        }
        let k = alea.tirer(4);
        let duree = (k * 3000 + 5000) as u32;
        let prog = Progression::new(-amp, t, duree);
        let classe = if k < 3 { alea.tirer(2) as usize } else { 2 };
        let vitesse = h as f32 / duree as f32;
        let var_vitesse = vitesse * 0.0625;
        let pas_phase = (alea.tirer(4) * 2 + 2) as f32 * std::f32::consts::PI * (1.0 / 180.0);
        let x_base = alea.tirer(0x40) as f32 * (l / 64) as f32;
        let y = if prechauffe { y0 as f32 } else { -FLOCONS[classe].3 as f32 };
        self.places[i] = Some(Place::Flocon(Flocon {
            prog,
            classe,
            phase: 0.0,
            pas_phase,
            vitesse,
            var_vitesse,
            x_base,
            y,
            ms_image,
            trace: (0, 0, 0),
        }));
    }

    /// Une image d'effets (FUN_0040cb40(1)) : temps `t`, durée de l'image `ms`.
    pub fn image(&mut self, t: u32, ms: u32, alea: &mut Alea) {
        for i in 0..self.places.len() {
            let Some(mut p) = self.places[i].take() else { continue };
            let garder = match &mut p {
                // FUN_0040e8e0 : un flocon quand l'heure est passée.
                Place::Neige(n) => {
                    if n.prochain < t {
                        // La place du générateur est occupée pendant la
                        // création : la remettre avant de chercher.
                        let iv = n.intervalle;
                        self.places[i] = Some(Place::Neige(Neige { prochain: t.wrapping_add(iv), intervalle: iv }));
                        self.creer_flocon(false, t, ms, alea);
                        continue;
                    }
                    true
                }
                Place::Flocon(f) => f.image(t, ms, alea),
                // FUN_0040ea80 : nb traits tirés à chaque image.
                Place::Pluie(r) => {
                    r.traits.clear();
                    for _ in 0..r.nb {
                        let x = alea.tirer(0x280);
                        let y = alea.tirer(0x1e0);
                        let k = alea.tirer(5);
                        r.traits.push((x, y, ((k + 1) * 0x280) / 100));
                    }
                    true
                }
            };
            if garder {
                self.places[i] = Some(p);
            }
        }
    }

    /// Dessin dans l'ordre des places (l'original dessine pendant la mise à
    /// jour) ; clé = pixel (0, 0) de l'image 15 (mode 0x400000).
    pub fn dessiner(&self, dst: &mut Surface, img: &Surface) {
        let cle = img.px.first().map(|p| p & 0xff_ffff);
        for p in self.places.iter().flatten() {
            match p {
                Place::Flocon(f) => {
                    let (sx, sy, w, h) = FLOCONS[f.classe];
                    let (x, y, a) = f.trace;
                    fondre_cle(dst, a, cle, x, y, img, sx, sy, w, h);
                }
                Place::Pluie(r) => {
                    let (sx, sy, w, h) = TRAIT_PLUIE;
                    for &(x, y, a) in &r.traits {
                        fondre_cle(dst, a, cle, x, y, img, sx, sy, w, h);
                    }
                }
                Place::Neige(_) => {}
            }
        }
    }
}

impl Flocon {
    /// FUN_0040e920 : rend faux quand le flocon disparaît (fin de vie ou
    /// sorti par le bas). Il est dessiné lors de cette dernière image.
    fn image(&mut self, t: u32, ms: u32, alea: &mut Alea) -> bool {
        let h = 480;
        let r = alea.tirer(4);
        self.phase += self.pas_phase;
        if r == 0 {
            let mut d = self.var_vitesse;
            if self.classe == 2 {
                d *= 0.5;
            }
            if alea.tirer(4) != 0 {
                self.vitesse += d;
            } else {
                self.vitesse -= d;
            }
            self.phase = ((alea.tirer(7) - 3) as f64 * 0.1 + self.phase as f64) as f32;
        }
        let dx = ((self.phase as f64).sin() * 10.0) as i32;
        if ms < 0xa0 {
            self.ms_image = ms;
        }
        let y = self.ms_image as f64 * self.vitesse as f64 + self.y as f64;
        self.y = y as f32;
        let iy = y as i32;
        let (v, finie) = self.prog.valeur(t);
        self.trace = (self.x_base as i32 + dx, iy, (v << 7) / 100);
        !(finie || iy > h)
    }
}

// ----- Puce (op 0x20 ; FUN_0040d760, FUN_0040d680, FUN_0040d820) -----

/// Suites d'images des puces : pointeurs à 0x439418 + 4k (lu ; k = 2 à 6,
/// les valeurs 0 et 1 ne désignent pas de suite valide). -1 termine la
/// suite, qui reprend au début.
pub fn suite_puce(k: i32) -> Option<&'static [i32]> {
    match k {
        2 => Some(&[0, 1, 2]),
        3 => Some(&[0, 1, 2, 1]),
        4 => Some(&[0]),
        5 => Some(&[1]),
        6 => Some(&[2]),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct Puce {
    pub image: i32,
    pub cle: i32,
    pub x: i32,
    pub y: i32,
    pub l: i32,
    pub h: i32,
    intervalle: u32,
    /// Heure de fin (0 : jamais).
    fin: u32,
    suite: &'static [i32],
    pos: usize,
    prochain: u32,
}

impl Puce {
    /// FUN_0040d760 : image, clé et taille d'image du descripteur de
    /// l'en-tête, position, suite, durée totale (0 = sans fin), intervalle.
    #[allow(clippy::too_many_arguments)]
    pub fn new(image: i32, cle: i32, l: i32, h: i32, x: i32, y: i32, suite: &'static [i32], duree: i32, intervalle: i32, t: u32) -> Puce {
        Puce {
            image,
            cle,
            x,
            y,
            l,
            h,
            intervalle: intervalle.max(0) as u32,
            fin: if duree != 0 { t.wrapping_add(duree as u32) } else { 0 },
            suite,
            pos: 0,
            prochain: 0,
        }
    }

    /// FUN_0040d680 : passe à l'image suivante quand l'heure est passée
    /// (dès le premier appel : la première image montrée est la 2e de la
    /// suite), rend l'image à dessiner et si la puce s'arrête après ce dessin.
    pub fn avancer(&mut self, t: u32) -> (i32, bool) {
        if self.prochain < t {
            self.prochain = self.intervalle.wrapping_add(t);
            self.pos += 1;
            if self.pos >= self.suite.len() {
                self.pos = 0;
            }
        }
        let k = self.suite.get(self.pos).copied().unwrap_or(0);
        (k, self.fin != 0 && self.fin < t)
    }
}

// ----- Secousse (op 0x15 ; FUN_0040d210, FUN_0040e0f0) -----

#[derive(Clone, Debug)]
pub struct Secousse {
    /// Copie de la scène au départ (FUN_0040a1e0 vers la surface `+0x7c`).
    pub copie: Surface,
    pub mode: i32,
    pub prog: Progression,
    signe: i32,
}

impl Secousse {
    /// FUN_0040d210(scène, a, b, c) : amplitude c décroissante sur une
    /// durée b × vitesse / 3 (déjà calculée par l'appelant).
    pub fn new(copie: Surface, a: i32, duree: u32, c: i32, t: u32) -> Secousse {
        Secousse { copie, mode: a, prog: Progression::new(-c, t, duree), signe: 1 }
    }

    /// FUN_0040e0f0 : décalage tiré au sort (a = -1) ou alterné en y (a = 0)
    /// ou en x (a = 1) ; la scène est remplie de noir puis la copie posée au
    /// décalage. Rend vrai quand l'effet est fini (dernier dessin à 0).
    pub fn image(&mut self, t: u32, scene: &mut Surface, alea: &mut Alea) -> bool {
        let (v, finie) = self.prog.valeur(t);
        let e = self.signe * v;
        let (mut dx, mut dy) = (0, 0);
        match self.mode {
            -1 => {
                dx = if alea.tirer(2) == 0 { -v } else { v };
                dy = if alea.tirer(2) == 0 { -v } else { v };
            }
            0 => dy = e,
            1 => dx = e,
            _ => {}
        }
        let (l, h) = (scene.l, scene.h);
        scene.remplir(0, 0, l, h, 0xff00_0000);
        scene.copier(dx, dy, &self.copie, 0, 0, l, h);
        self.signe = -self.signe;
        finie
    }
}

// ----- Fond animé (op 0x1e ; FUN_0040d5b0, FUN_0040e840) -----

#[derive(Clone, Debug)]
pub struct FondAnime {
    pub intervalle: u32,
    prochain: u32,
    compte: u32,
    /// Décalage de la 2e image dans l'image de fond : (640, 0) si elle est
    /// plus large que la scène, sinon (0, 480).
    pub decalage: (i32, i32),
}

impl FondAnime {
    pub fn new(intervalle: i32, largeur_fond: i32) -> FondAnime {
        let decalage = if 640 < largeur_fond { (640, 0) } else { (0, 480) };
        FondAnime { intervalle: intervalle.max(0) as u32, prochain: 0, compte: 0, decalage }
    }

    /// Rend le décalage à recopier dans la scène, ou rien si l'heure n'est
    /// pas venue. La première bascule a lieu `intervalle − 16` ms après.
    pub fn avancer(&mut self, t: u32) -> Option<(i32, i32)> {
        if self.prochain == 0 {
            self.prochain = t.wrapping_sub(16).wrapping_add(self.intervalle);
        }
        if t <= self.prochain {
            return None;
        }
        self.compte = self.compte.wrapping_add(1);
        self.prochain = t.wrapping_add(self.intervalle);
        Some(if self.compte & 1 != 0 { self.decalage } else { (0, 0) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alea_crt_microsoft() {
        // srand(1) : 41, 18467, 6334, 26500 (valeurs connues de la CRT).
        let mut a = Alea(1);
        let v: Vec<i32> = (0..4).map(|_| a.tirer(0x8000)).collect();
        assert_eq!(v, [41, 18467, 6334, 26500]);
    }

    #[test]
    fn progression_decroissante() {
        let p = Progression::new(-32, 1000, 333);
        assert_eq!(p.valeur(1000), (32, false));
        assert_eq!(p.valeur(1000 + 158), (32 - 15, false));
        assert_eq!(p.valeur(1000 + 317), (0, true));
    }

    #[test]
    fn puce_suite_et_fin() {
        let mut p = Puce::new(951, 0, 160, 32, 472, 340, suite_puce(3).unwrap(), 2000, 50, 0);
        // Premier appel : on passe déjà à la 2e image.
        assert_eq!(p.avancer(16), (1, false));
        assert_eq!(p.avancer(32), (1, false));
        assert_eq!(p.avancer(80), (2, false));
        assert_eq!(p.avancer(2001), (1, true));
        let mut q = Puce::new(953, 0, 160, 32, 0, 0, suite_puce(3).unwrap(), 0, 500, 0);
        assert!(!q.avancer(1_000_000).1);
    }

    #[test]
    fn fond_anime_bascule() {
        let mut f = FondAnime::new(60, 1280);
        assert_eq!(f.decalage, (640, 0));
        assert_eq!(f.avancer(1000), None);
        assert_eq!(f.avancer(1045), Some((640, 0)));
        assert_eq!(f.avancer(1100), None);
        assert_eq!(f.avancer(1106), Some((0, 0)));
        assert_eq!(FondAnime::new(60, 640).decalage, (0, 480));
    }

    #[test]
    fn neige_places_limitees() {
        let mut l = Liste1::default();
        let mut a = Alea(1);
        l.neige(1, 0, 0, 16, &mut a);
        assert_eq!(l.nb_flocons(), 118);
        let mut t = 0;
        for _ in 0..200 {
            t += 16;
            l.image(t, 16, &mut a);
        }
        assert!(l.nb_flocons() < PLACES_LISTE1 && l.a_type(0x16));
        l.neige(0, -1, t, 16, &mut a);
        assert!(!l.a_type(0x16) && l.nb_flocons() > 0);
        l.neige(1, -1, t, 16, &mut a);
        assert!(l.vide());
    }

    #[test]
    fn secousse_alternee() {
        let mut copie = Surface::new(4, 4, 0xff00_0000);
        copie.px[0] = 0xffff_ffff;
        let mut scene = copie.clone();
        let mut a = Alea(1);
        // a = 0 : décalage vertical de signe alterné, amplitude 2 sur 32 ms.
        let mut s = Secousse::new(copie, 0, 48, 2, 0);
        assert!(!s.image(0, &mut scene, &mut a));
        assert_eq!(scene.get(0, 2), 0xffff_ffff, "image 1 : dy = +2");
        assert!(!s.image(16, &mut scene, &mut a));
        assert_eq!(scene.px[0], 0xff00_0000, "image 2 : dy négatif, le pixel sort");
        assert!(s.image(32, &mut scene, &mut a), "fin à début + durée − 16");
        assert_eq!(scene.px[0], 0xffff_ffff, "dernier dessin sans décalage");
    }

    #[test]
    fn melange_a_cle() {
        let mut d = Surface::new(2, 1, 0xff00_0000);
        let mut s = Surface::new(2, 1, 0xffff_ffff);
        s.px[0] = 0xff00_0000;
        fondre_cle(&mut d, 64, Some(0), 0, 0, &s, 0, 0, 2, 1);
        assert_eq!(d.px[0], 0xff00_0000);
        assert_eq!(d.px[1], 0xff7f_7f7f);
    }
}
