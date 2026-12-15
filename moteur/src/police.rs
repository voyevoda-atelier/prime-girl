//! Police du texte. Le jeu d'origine dessine les répliques avec GDI
//! (`TextOutA`, FUN_00415e00) dans la police rangée en `+0x1b64` : créée par
//! FUN_004160d0 avec `CreateFontA(-[+0x1b68], …, SHIFTJIS_CHARSET)`, où
//! `[+0x1b68]` vaut 0x16 (22 pixels) à l'initialisation, poids 900 si le
//! réglage `+0x10` est mis (1 par défaut), 400 sinon ; « MS Gothic » par
//! défaut, nom modifiable dans les options. La police de 16 pixels créée
//! ailleurs (`-0x70ac`) sert à l'interface, pas aux répliques.
//! MS Gothic n'étant pas libre, le moteur prend une police japonaise grasse
//! du système ou celle que le joueur indique (`--police`).
//!
//! Script traduit : les caractères d'un octet (ASCII) peuvent être dessinés
//! avec une autre police (`--police-latine`), soit dans une cellule fixe de
//! 11 pixels comme les demi-chasses de MS Gothic (le glyphe est centré, ou
//! resserré s'il est plus large), soit à leur avance propre (police
//! proportionnelle, coupure par mots : `mise_en_page.rs`). Une police
//! maigre peut être épaissie comme le fait GDI pour un poids 900 sur une
//! police sans gras (`faux_gras` : glyphe redessiné un pixel à droite, avance
//! augmentée d'un pixel).

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, VariableFont};

use crate::image::Surface;

#[derive(Clone)]
pub struct Police {
    font: std::rc::Rc<FontVec>,
    echelle: PxScale,
    ascendante: f32,
    /// Gras simulé (voir l'en-tête du module).
    pub faux_gras: bool,
    /// Nom montré dans l'écran OPTION (nom du fichier, ou de la police
    /// livrée).
    nom: std::rc::Rc<str>,
}

/// Polices essayées dans l'ordre si le joueur n'en donne pas.
pub const CANDIDATES: &[&str] = &[
    "/System/Library/Fonts/ヒラギノ角ゴシック W7.ttc",
    "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc",
    "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/system/fonts/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "C:\\Windows\\Fonts\\msgothic.ttc",
];

/// Police latine livrée avec le moteur : Arimo (métrique d'Arial), fichier
/// d'origine du dépôt google/fonts (`ofl/arimo/Arimo[wght].ttf`, police
/// variable de 400 à 700), licence SIL OFL 1.1 dans `polices/OFL.txt`.
pub const ARIMO: &[u8] = include_bytes!("../polices/Arimo[wght].ttf");

impl Police {
    /// Charge une police (TTF, OTF ou TTC : première face) à `taille_em` pixels.
    pub fn charger(chemin: &str, taille_em: f32) -> Result<Police, String> {
        let octets = std::fs::read(chemin).map_err(|e| format!("{chemin} : {e}"))?;
        let mut p = Police::depuis_octets(octets, taille_em, None).map_err(|e| format!("{chemin} : {e}"))?;
        let nom = std::path::Path::new(chemin).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        p.nom = nom.into();
        Ok(p)
    }

    /// Nom de la police (écran OPTION).
    pub fn nom(&self) -> String {
        self.nom.to_string()
    }

    /// Arimo livrée avec le moteur, au poids donné (400 normal, 700 gras).
    pub fn arimo(taille_em: f32, poids: f32) -> Police {
        let mut p = Police::depuis_octets(ARIMO.to_vec(), taille_em, Some(poids)).expect("police Arimo intégrée illisible");
        p.nom = if poids >= 700.0 { "Arimo Bold".into() } else { "Arimo".into() };
        p
    }

    /// Police depuis ses octets ; `poids` règle l'axe `wght` d'une police
    /// variable.
    pub fn depuis_octets(octets: Vec<u8>, taille_em: f32, poids: Option<f32>) -> Result<Police, String> {
        let mut font = FontVec::try_from_vec_and_index(octets, 0).map_err(|e| e.to_string())?;
        if let Some(p) = poids {
            font.set_variation(b"wght", p);
        }
        // GDI : une hauteur négative donne la taille du cadratin.
        let upem = font.units_per_em().unwrap_or(1000.0);
        let h = font.height_unscaled();
        let echelle = PxScale::from(taille_em * h / upem);
        let ascendante = font.as_scaled(echelle).ascent();
        Ok(Police { font: std::rc::Rc::new(font), echelle, ascendante, faux_gras: false, nom: "".into() })
    }

    /// Même police à une autre taille (police d'interface de 16 pixels).
    pub fn a_la_taille(&self, taille_em: f32) -> Police {
        let upem = self.font.units_per_em().unwrap_or(1000.0);
        let echelle = PxScale::from(taille_em * self.font.height_unscaled() / upem);
        let ascendante = self.font.as_scaled(echelle).ascent();
        Police { font: self.font.clone(), echelle, ascendante, faux_gras: false, nom: self.nom.clone() }
    }

    /// Ligne de base : celle d'une autre police, pour que des caractères de
    /// deux polices s'alignent sur la même ligne.
    pub fn aligner_sur(&mut self, autre: &Police) {
        self.ascendante = autre.ascendante;
    }

    /// Ligne de base à 220/256 du cadratin sous le haut de la cellule, comme
    /// MS Gothic, la police de l'original (cadratin de 256 unités, ascendante
    /// 220, descendante 36 : 19 pixels pour 22). Le rectangle d'un mot-clé
    /// (hauteur de l'interligne depuis le haut de la cellule) suppose cette
    /// ligne de base. Sans elle, la ligne de base dépend de la police japonaise
    /// trouvée : 19 px avec Hiragino (Mac), 26 px avec Noto Sans CJK
    /// (Android, interligne compris dans son ascendante) ; les lettres y
    /// descendaient de 7 px sous leur rectangle.
    pub fn ligne_de_base_ms_gothic(&mut self) {
        let upem = self.font.units_per_em().unwrap_or(1000.0);
        let em = self.echelle.y * upem / self.font.height_unscaled();
        self.ascendante = em * 220.0 / 256.0;
    }

    /// Ligne de base en pixels sous le haut de la cellule (avant arrondi).
    pub fn ascendante(&self) -> f32 {
        self.ascendante
    }

    pub fn trouver(explicite: Option<&str>, taille_em: f32) -> Result<Police, String> {
        if let Some(c) = explicite {
            return Police::charger(c, taille_em);
        }
        for c in CANDIDATES {
            if std::path::Path::new(c).exists()
                && let Ok(p) = Police::charger(c, taille_em)
            {
                return Ok(p);
            }
        }
        Err("aucune police japonaise trouvée : indiquer un fichier avec --police".into())
    }

    /// Avance d'un caractère en pixels (GetTextExtentPoint32A).
    pub fn avance(&self, c: char) -> i32 {
        let s = self.font.as_scaled(self.echelle);
        s.h_advance(self.font.glyph_id(c)).round() as i32 + self.faux_gras as i32
    }

    /// Largeur d'une chaîne (somme des avances).
    pub fn largeur(&self, s: &str) -> i32 {
        s.chars().map(|c| self.avance(c)).sum()
    }

    /// Dessine une chaîne en (x, y) sur une surface opaque (menus : le
    /// glyphe est mélangé au fond selon sa couverture) ; rend l'abscisse de
    /// fin.
    pub fn ecrire(&self, dst: &mut Surface, x: i32, y: i32, s: &str, couleur: u32) -> i32 {
        let mut x = x;
        for c in s.chars() {
            let g = self.font.glyph_id(c).with_scale_and_position(
                self.echelle,
                ab_glyph::point(x as f32, y as f32 + self.ascendante.round()),
            );
            if let Some(o) = self.font.outline_glyph(g) {
                let b = o.px_bounds();
                let (bx, by) = (b.min.x as i32, b.min.y as i32);
                o.draw(|gx, gy, cov| {
                    let (px, py) = (bx + gx as i32, by + gy as i32);
                    if px < 0 || py < 0 || px >= dst.l || py >= dst.h || cov <= 0.0 {
                        return;
                    }
                    let k = (py * dst.l + px) as usize;
                    let a = cov.min(1.0);
                    let d = dst.px[k];
                    let m = |sh: u32| {
                        let (cs, cd) = (((couleur >> sh) & 0xff) as f32, ((d >> sh) & 0xff) as f32);
                        ((cs * a + cd * (1.0 - a)).round() as u32) << sh
                    };
                    dst.px[k] = 0xff00_0000 | m(16) | m(8) | m(0);
                });
            }
            x += self.avance(c);
        }
        x
    }

    /// Avance sans arrondi ni gras simulé.
    fn avance_brute(&self, c: char) -> f32 {
        self.font.as_scaled(self.echelle).h_advance(self.font.glyph_id(c))
    }

    /// Dessine `c` dans une cellule de `cellule` pixels commençant en x : le
    /// glyphe est centré, ou resserré horizontalement s'il est plus large.
    /// Rend `cellule`.
    pub fn dessiner_cellule(&self, dst: &mut Surface, x: i32, y: i32, c: char, couleur: u32, cellule: i32) -> i32 {
        let a = self.avance_brute(c) + self.faux_gras as i32 as f32;
        let (k, dx) = if a > cellule as f32 && a > 0.0 {
            (cellule as f32 / a, 0.0)
        } else {
            (1.0, (cellule as f32 - a) / 2.0)
        };
        let echelle = PxScale { x: self.echelle.x * k, y: self.echelle.y };
        self.tracer(dst, x as f32 + dx, y, c, couleur, echelle);
        cellule
    }

    /// Dessine `c` dans la couche `dst` (ARGB, alpha = couverture), coin haut
    /// gauche de la cellule en (x, y) comme `TextOutA`. Rend l'avance.
    pub fn dessiner(&self, dst: &mut Surface, x: i32, y: i32, c: char, couleur: u32) -> i32 {
        self.tracer(dst, x as f32, y, c, couleur, self.echelle);
        self.avance(c)
    }

    fn tracer(&self, dst: &mut Surface, x: f32, y: i32, c: char, couleur: u32, echelle: PxScale) {
        self.tracer_une(dst, x, y, c, couleur, echelle);
        if self.faux_gras {
            self.tracer_une(dst, x + 1.0, y, c, couleur, echelle);
        }
    }

    fn tracer_une(&self, dst: &mut Surface, x: f32, y: i32, c: char, couleur: u32, echelle: PxScale) {
        let g = self.font.glyph_id(c).with_scale_and_position(
            echelle,
            ab_glyph::point(x, y as f32 + self.ascendante.round()),
        );
        if let Some(o) = self.font.outline_glyph(g) {
            let b = o.px_bounds();
            let (bx, by) = (b.min.x as i32, b.min.y as i32);
            o.draw(|gx, gy, cov| {
                let (px, py) = (bx + gx as i32, by + gy as i32);
                if px < 0 || py < 0 || px >= dst.l || py >= dst.h || cov <= 0.0 {
                    return;
                }
                let k = (py * dst.l + px) as usize;
                let a = (cov.min(1.0) * 255.0) as u32;
                let ancien = dst.px[k] >> 24;
                if a >= ancien {
                    dst.px[k] = (a << 24) | (couleur & 0xff_ffff);
                }
            });
        }
    }
}
