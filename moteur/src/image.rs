//! Surfaces 32 bits et opérations de dessin du moteur d'origine.
//!
//! Pixels en `u32` 0xAARRGGBB (même ordre en mémoire que les DIB 32 bits
//! du jeu, B G R A). Les couleurs passées par le script ou lues dans
//! l'exécutable sont des COLORREF Windows (0x00BBGGRR) : `colorref()` les
//! convertit. Chaque opération cite la fonction d'origine qu'elle reproduit.

#[derive(Clone, Debug)]
pub struct Surface {
    pub l: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

/// COLORREF (0x00BBGGRR) vers 0x00RRGGBB.
pub fn colorref(c: u32) -> u32 {
    ((c & 0xff) << 16) | (c & 0xff00) | ((c >> 16) & 0xff)
}

/// Rectangle source/destination découpé aux bords des deux surfaces.
fn decouper(
    dl: i32, dh: i32, mut dx: i32, mut dy: i32, sl: i32, sh: i32, mut sx: i32, mut sy: i32, mut w: i32,
    mut h: i32,
) -> Option<(i32, i32, i32, i32, i32, i32)> {
    if w <= 0 {
        w = sl;
    }
    if h <= 0 {
        h = sh;
    }
    if sx < 0 {
        w += sx;
        dx -= sx;
        sx = 0;
    }
    if sy < 0 {
        h += sy;
        dy -= sy;
        sy = 0;
    }
    if dx < 0 {
        w += dx;
        sx -= dx;
        dx = 0;
    }
    if dy < 0 {
        h += dy;
        sy -= dy;
        dy = 0;
    }
    w = w.min(dl - dx).min(sl - sx);
    h = h.min(dh - dy).min(sh - sy);
    if w <= 0 || h <= 0 {
        return None;
    }
    Some((dx, dy, sx, sy, w, h))
}

impl Surface {
    pub fn new(l: i32, h: i32, couleur: u32) -> Surface {
        Surface { l, h, px: vec![couleur; (l.max(0) * h.max(0)) as usize] }
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u32 {
        self.px[(y * self.l + x) as usize]
    }

    /// Remplissage d'un rectangle (FUN_00409d90).
    pub fn remplir(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.l), (y + h).min(self.h));
        for yy in y0..y1 {
            let r = (yy * self.l) as usize;
            self.px[r + x0 as usize..r + x1 as usize].fill(c);
        }
    }

    /// Copie opaque (FUN_0040a1e0).
    #[allow(clippy::too_many_arguments)]
    pub fn copier(&mut self, dx: i32, dy: i32, src: &Surface, sx: i32, sy: i32, w: i32, h: i32) {
        let Some((dx, dy, sx, sy, w, h)) = decouper(self.l, self.h, dx, dy, src.l, src.h, sx, sy, w, h) else {
            return;
        };
        for j in 0..h {
            let d = ((dy + j) * self.l + dx) as usize;
            let s = ((sy + j) * src.l + sx) as usize;
            self.px[d..d + w as usize].copy_from_slice(&src.px[s..s + w as usize]);
        }
    }

    /// Copie avec couleur transparente (FUN_0040a250) : les pixels égaux à
    /// `cle` (0x00RRGGBB, alpha ignoré) ne sont pas copiés.
    #[allow(clippy::too_many_arguments)]
    pub fn copier_cle(&mut self, cle: u32, dx: i32, dy: i32, src: &Surface, sx: i32, sy: i32, w: i32, h: i32) {
        let Some((dx, dy, sx, sy, w, h)) = decouper(self.l, self.h, dx, dy, src.l, src.h, sx, sy, w, h) else {
            return;
        };
        let cle = cle & 0xff_ffff;
        for j in 0..h {
            let d = ((dy + j) * self.l + dx) as usize;
            let s = ((sy + j) * src.l + sx) as usize;
            for i in 0..w as usize {
                let p = src.px[s + i];
                if p & 0xff_ffff != cle {
                    self.px[d + i] = p | 0xff00_0000;
                }
            }
        }
    }

    /// Mélange par l'alpha de la source (FUN_0040a450) : a' = alpha / 2,
    /// porté à 128 pour un alpha de 254 ou 255 ; résultat (s·a' + d·(128−a')) / 128.
    #[allow(clippy::too_many_arguments)]
    pub fn fondre_alpha(&mut self, dx: i32, dy: i32, src: &Surface, sx: i32, sy: i32, w: i32, h: i32) {
        let Some((dx, dy, sx, sy, w, h)) = decouper(self.l, self.h, dx, dy, src.l, src.h, sx, sy, w, h) else {
            return;
        };
        for j in 0..h {
            let d = ((dy + j) * self.l + dx) as usize;
            let s = ((sy + j) * src.l + sx) as usize;
            for i in 0..w as usize {
                let p = src.px[s + i];
                let mut a = p >> 25;
                if a == 0x7f {
                    a = 0x80;
                }
                if a == 0 {
                    continue;
                }
                let q = self.px[d + i];
                let m = |dec: u32| -> u32 {
                    let (sv, dv) = ((p >> dec) & 0xff, (q >> dec) & 0xff);
                    ((sv * a + dv * (128 - a)) >> 7).min(255) << dec
                };
                self.px[d + i] = 0xff00_0000 | m(16) | m(8) | m(0);
            }
        }
    }

    /// Rapproche un rectangle d'une couleur (FUN_0040a870, FUN_0040ab00) :
    /// p + ((c − p)·niveau) >> 7, `couleur` en 0x00RRGGBB. Avec `cle`, les
    /// pixels de cette couleur sont laissés (FUN_0040b860).
    #[allow(clippy::too_many_arguments)]
    pub fn rapprocher(&mut self, niveau: i32, couleur: u32, cle: Option<u32>, x: i32, y: i32, w: i32, h: i32) {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.l), (y + h).min(self.h));
        let n = niveau.clamp(0, 128);
        for yy in y0..y1 {
            for xx in x0..x1 {
                let k = (yy * self.l + xx) as usize;
                let p = self.px[k];
                if let Some(c) = cle
                    && p & 0xff_ffff == c & 0xff_ffff
                {
                    continue;
                }
                let m = |dec: u32| -> u32 {
                    let (pv, cv) = (((p >> dec) & 0xff) as i32, ((couleur >> dec) & 0xff) as i32);
                    ((pv + (((cv - pv) * n) >> 7)).clamp(0, 255) as u32) << dec
                };
                self.px[k] = (p & 0xff00_0000) | m(16) | m(8) | m(0);
            }
        }
    }

    /// Fondu enchaîné : `self` = a + (b − a)·t, t de 0 à 256.
    pub fn melanger(&mut self, a: &Surface, b: &Surface, t: u32) {
        let t = t.min(256);
        for ((d, &pa), &pb) in self.px.iter_mut().zip(&a.px).zip(&b.px) {
            let m = |dec: u32| -> u32 {
                let (x, y) = ((pa >> dec) & 0xff, (pb >> dec) & 0xff);
                ((x * (256 - t) + y * t) >> 8) << dec
            };
            *d = 0xff00_0000 | m(16) | m(8) | m(0);
        }
    }

    /// Mélange une couche ARGB (texte) sur la surface, alpha 0..255.
    pub fn poser_couche(&mut self, couche: &Surface) {
        for (d, &s) in self.px.iter_mut().zip(&couche.px) {
            let a = s >> 24;
            if a == 0 {
                continue;
            }
            let m = |dec: u32| -> u32 {
                let (x, y) = ((s >> dec) & 0xff, (*d >> dec) & 0xff);
                ((x * a + y * (255 - a)) / 255) << dec
            };
            *d = 0xff00_0000 | m(16) | m(8) | m(0);
        }
    }
}

/// Décode une image de `p_girl.dat` (PNG ou BMP).
pub fn decoder(b: &[u8]) -> Result<Surface, String> {
    if b.starts_with(b"\x89PNG") {
        decoder_png(b)
    } else if b.starts_with(b"BM") {
        decoder_bmp(b)
    } else {
        Err("format d'image inconnu".into())
    }
}

fn decoder_png(b: &[u8]) -> Result<Surface, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(b));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; r.output_buffer_size().ok_or("PNG trop grand")?];
    let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (l, h) = (info.width as i32, info.height as i32);
    let mut s = Surface::new(l, h, 0);
    let ligne = info.line_size;
    use png::ColorType::*;
    for y in 0..h as usize {
        let row = &buf[y * ligne..];
        for x in 0..l as usize {
            let (r, g, bl, a) = match info.color_type {
                Rgb => (row[3 * x], row[3 * x + 1], row[3 * x + 2], 255),
                Rgba => (row[4 * x], row[4 * x + 1], row[4 * x + 2], row[4 * x + 3]),
                Grayscale => (row[x], row[x], row[x], 255),
                GrayscaleAlpha => (row[2 * x], row[2 * x], row[2 * x], row[2 * x + 1]),
                Indexed => return Err("PNG indexé non développé".into()),
            };
            s.px[y * l as usize + x] = (a as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | bl as u32;
        }
    }
    Ok(s)
}

fn u32le(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]])
}

fn decoder_bmp(b: &[u8]) -> Result<Surface, String> {
    if b.len() < 54 {
        return Err("BMP tronqué".into());
    }
    let debut = u32le(b, 10) as usize;
    let taille_entete = u32le(b, 14) as usize;
    let l = u32le(b, 18) as i32;
    let hh = u32le(b, 22) as i32;
    let bits = u16::from_le_bytes([b[28], b[29]]);
    let compression = u32le(b, 30);
    if compression != 0 {
        return Err(format!("BMP compressé ({compression}) non géré"));
    }
    let (h, bas_en_haut) = if hh < 0 { (-hh, false) } else { (hh, true) };
    let mut nb_couleurs = u32le(b, 46) as usize;
    if nb_couleurs == 0 && bits <= 8 {
        nb_couleurs = 1 << bits;
    }
    let pal_deb = 14 + taille_entete;
    let palette: Vec<u32> = (0..nb_couleurs)
        .map(|i| {
            let p = pal_deb + 4 * i;
            0xff00_0000 | (b[p + 2] as u32) << 16 | (b[p + 1] as u32) << 8 | b[p] as u32
        })
        .collect();
    let ligne = ((l as usize * bits as usize + 31) / 32) * 4;
    let mut s = Surface::new(l, h, 0xff00_0000);
    for y in 0..h as usize {
        let yy = if bas_en_haut { h as usize - 1 - y } else { y };
        let row = b.get(debut + yy * ligne..debut + (yy + 1) * ligne).ok_or("BMP tronqué")?;
        for x in 0..l as usize {
            let c = match bits {
                8 => *palette.get(row[x] as usize).unwrap_or(&0xff00_0000),
                4 => *palette.get(((row[x / 2] >> (4 * (1 - x % 2))) & 0xf) as usize).unwrap_or(&0xff00_0000),
                24 => 0xff00_0000 | (row[3 * x + 2] as u32) << 16 | (row[3 * x + 1] as u32) << 8 | row[3 * x] as u32,
                32 => 0xff00_0000 | (row[4 * x + 2] as u32) << 16 | (row[4 * x + 1] as u32) << 8 | row[4 * x] as u32,
                _ => return Err(format!("BMP {bits} bits non géré")),
            };
            s.px[y * l as usize + x] = c;
        }
    }
    Ok(s)
}

/// Écrit une image RVB 8 bits au format PNG (captures, outils de contrôle).
pub fn ecrire_png(chemin: &std::path::Path, l: u32, h: u32, rvb: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), l, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(rvb).map_err(|e| e.to_string())
}

impl Surface {
    /// Pixels en RVB 8 bits (alpha ignoré).
    pub fn rvb(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.px.len() * 3);
        for &p in &self.px {
            v.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
        v
    }
}
