//! Vidéos MPEG-1 (`PGOP.mpg`, `PGED.mpg` : flux système MPEG-1, image
//! MPEG-1 320×240 à 30 images/s (code de cadence 5 de l'en-tête de
//! séquence ; la cadence est lue dans le flux), son MPEG-1 couche II
//! 44,1 kHz stéréo).
//!
//! L'original les confie à DirectShow (FUN_00409680 : `RenderFile`, puis la
//! fenêtre vidéo devient une fenêtre fille de la fenêtre du jeu et
//! `SetWindowPosition(0, 0, largeur, hauteur)` l'étend à toute la zone
//! cliente : l'image 320×240 est agrandie à 640×480). Ici :
//! - démultiplexage du flux système écrit ici (en-têtes de paquet de la
//!   norme ISO/IEC 11172-1) ;
//! - image : `plmpeg` (Rust pur, BSD-3-Clause et MIT, issu de PL_MPEG) ;
//! - son : `symphonia` (couche II), décodé en entier à l'ouverture ;
//! - conversion YCbCr → RVB par les coefficients entiers de PL_MPEG
//!   (BT.601, plage réduite), agrandissement ×2 bilinéaire.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::image::Surface;
use crate::son::{self, Pcm};

/// Lecteur de paquets d'un flux système MPEG-1 (ou MPEG-2 PS).
struct Demux {
    r: BufReader<File>,
    fin: bool,
}

/// Paquet utile : flux (0xE0.. image, 0xC0.. son), PTS éventuel (90 kHz).
struct Paquet {
    flux: u8,
    pts: Option<u64>,
    donnees: Vec<u8>,
}

impl Demux {
    fn ouvrir(chemin: &Path) -> Result<Demux, String> {
        let f = File::open(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
        Ok(Demux { r: BufReader::with_capacity(1 << 16, f), fin: false })
    }

    fn octet(&mut self) -> Option<u8> {
        let mut b = [0u8; 1];
        match self.r.read_exact(&mut b) {
            Ok(()) => Some(b[0]),
            Err(_) => {
                self.fin = true;
                None
            }
        }
    }

    fn u16be(&mut self) -> Option<u16> {
        Some(((self.octet()? as u16) << 8) | self.octet()? as u16)
    }

    fn sauter(&mut self, n: usize) -> Option<()> {
        self.r.seek_relative(n as i64).ok()?;
        Some(())
    }

    /// Cherche le prochain code de départ 00 00 01 xx ; rend xx.
    fn code(&mut self) -> Option<u8> {
        let mut v: u32 = 0xffff_ffff;
        loop {
            let b = self.octet()?;
            v = (v << 8) | b as u32;
            if v & 0xffff_ff00 == 0x0000_0100 {
                return Some(b);
            }
        }
    }

    /// Paquet suivant des flux voulus (`garder(flux)`), les autres sont
    /// sautés sans être lus.
    fn suivant(&mut self, garder: &dyn Fn(u8) -> bool) -> Option<Paquet> {
        loop {
            let c = self.code()?;
            match c {
                0xb9 => {
                    // Fin du programme.
                    self.fin = true;
                    return None;
                }
                0xba => {
                    // En-tête de pack : MPEG-1 (0010xxxx) 8 octets après le
                    // code ; MPEG-2 (01xxxxxx) 10 octets + bourrage.
                    let b = self.octet()?;
                    if b & 0xc0 == 0x40 {
                        self.sauter(8)?;
                        let s = self.octet()? & 7;
                        self.sauter(s as usize)?;
                    } else {
                        self.sauter(7)?;
                    }
                }
                0xbb..=0xff => {
                    let lg = self.u16be()? as usize;
                    let audio = (0xc0..=0xdf).contains(&c);
                    let image = (0xe0..=0xef).contains(&c);
                    if !(audio || image) || !garder(c) {
                        self.sauter(lg)?;
                        continue;
                    }
                    let mut p = vec![0u8; lg];
                    self.r.read_exact(&mut p).ok()?;
                    let (pts, debut) = entete_pes(&p);
                    let donnees = p.get(debut..).unwrap_or(&[]).to_vec();
                    return Some(Paquet { flux: c, pts, donnees });
                }
                _ => {}
            }
        }
    }
}

/// En-tête d'un paquet MPEG-1 (bourrage 0xFF, tampon STD, PTS/DTS) ou
/// MPEG-2 ; rend le PTS et le début des données.
fn entete_pes(p: &[u8]) -> (Option<u64>, usize) {
    let pts_de = |b: &[u8]| -> Option<u64> {
        if b.len() < 5 {
            return None;
        }
        Some(
            (((b[0] >> 1) & 7) as u64) << 30
                | (b[1] as u64) << 22
                | ((b[2] >> 1) as u64) << 15
                | (b[3] as u64) << 7
                | (b[4] >> 1) as u64,
        )
    };
    let mut i = 0;
    if p.first().map(|b| b & 0xc0) == Some(0x80) {
        // MPEG-2 : drapeaux, longueur de l'en-tête.
        let lg = *p.get(2).unwrap_or(&0) as usize;
        let pts = if p.get(1).map(|b| b & 0x80 != 0).unwrap_or(false) { pts_de(&p[3.min(p.len())..]) } else { None };
        return (pts, 3 + lg);
    }
    while i < p.len() && p[i] == 0xff {
        i += 1;
    }
    if i < p.len() && p[i] & 0xc0 == 0x40 {
        i += 2;
    }
    let mut pts = None;
    if i < p.len() {
        match p[i] >> 4 {
            0x2 => {
                pts = pts_de(&p[i..]);
                i += 5;
            }
            0x3 => {
                pts = pts_de(&p[i..]);
                i += 10;
            }
            _ => i += 1,
        }
    }
    (pts, i.min(p.len()))
}

/// Vidéo ouverte : son entier décodé, image décodée au fil de l'eau.
pub struct Video {
    demux: Demux,
    dec: plmpeg::Decoder,
    /// Image courante agrandie à 640×480.
    pub image: Surface,
    /// Images affichées depuis le début.
    images: u64,
    fps: f64,
    /// Retard du premier PTS d'image sur le premier PTS de son (ms).
    decalage_ms: f64,
    flux_fini: bool,
    image_finie: bool,
    pub son: Pcm,
}

impl Video {
    pub fn ouvrir(chemin: &Path) -> Result<Video, String> {
        // 1er passage : le son seul (les paquets d'image sont sautés).
        let mut d = Demux::ouvrir(chemin)?;
        let mut mpa = Vec::new();
        let mut pts_son = None;
        while let Some(p) = d.suivant(&|c| (0xc0..=0xdf).contains(&c)) {
            if pts_son.is_none() {
                pts_son = p.pts;
            }
            mpa.extend_from_slice(&p.donnees);
        }
        let son = if mpa.is_empty() { Pcm::default() } else { son::decoder_mpa(mpa)? };
        let mut demux = Demux::ouvrir(chemin)?;
        demux.r.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        let mut v = Video {
            demux,
            dec: plmpeg::Decoder::new(),
            image: Surface::new(640, 480, 0xff00_0000),
            images: 0,
            fps: 30.0,
            decalage_ms: 0.0,
            flux_fini: false,
            image_finie: false,
            son,
        };
        // Première image (et premier PTS d'image).
        let mut pts_image = None;
        if !v.image_suivante(&mut pts_image) {
            return Err(format!("{} : aucune image MPEG-1", chemin.display()));
        }
        if let (Some(a), Some(b)) = (pts_son, pts_image) {
            v.decalage_ms = (b as f64 - a as f64) / 90.0;
        }
        if let Some(s) = v.dec.sequence() {
            v.fps = s.frame_rate.as_f64();
        }
        Ok(v)
    }

    /// Durée du son (ms), qui fixe la fin de la lecture.
    pub fn duree_son_ms(&self) -> u32 {
        self.son.duree_ms()
    }

    pub fn finie(&self, t_ms: u32) -> bool {
        self.image_finie && t_ms >= self.son.duree_ms()
    }

    /// Avance jusqu'à l'image à montrer à l'instant `t_ms` depuis le départ
    /// du son.
    pub fn avancer(&mut self, t_ms: u32) {
        let mut ignore = None;
        while !self.image_finie {
            let t_suivante = self.decalage_ms + self.images as f64 * 1000.0 / self.fps;
            if t_suivante > t_ms as f64 {
                break;
            }
            if !self.image_suivante(&mut ignore) {
                self.image_finie = true;
            }
        }
    }

    /// Décode une image ; rend faux à la fin du flux.
    fn image_suivante(&mut self, pts: &mut Option<u64>) -> bool {
        loop {
            match self.dec.decode() {
                Ok(plmpeg::DecodeStatus::FrameReady) => {
                    if let Some(f) = self.dec.frame() {
                        convertir(f, &mut self.image);
                    }
                    self.images += 1;
                    return true;
                }
                Ok(plmpeg::DecodeStatus::EndOfStream) => return false,
                Ok(plmpeg::DecodeStatus::NeedMoreData) => {
                    if self.flux_fini {
                        return false;
                    }
                    match self.demux.suivant(&|c| (0xe0..=0xef).contains(&c)) {
                        Some(p) => {
                            if pts.is_none() {
                                *pts = p.pts;
                            }
                            let _ = p.flux;
                            if self.dec.push(&p.donnees).is_err() {
                                return false;
                            }
                        }
                        None => {
                            self.flux_fini = true;
                            self.dec.finish();
                        }
                    }
                }
                Err(_) => return false,
            }
        }
    }
}

/// YCbCr 4:2:0 → RVB (coefficients de `plm_frame_to_rgb` de PL_MPEG), puis
/// agrandissement ×2 bilinéaire vers la surface 640×480.
fn convertir(f: &plmpeg::Frame, dst: &mut Surface) {
    let (w, h) = (f.width, f.height);
    let mut rvb = vec![0u32; w * h];
    for y in 0..h {
        for x in 0..w {
            let yv = f.y.data[y * f.y.width + x] as i32;
            let ci = (y / 2) * f.cb.width + x / 2;
            let cb = f.cb.data[ci] as i32 - 128;
            let cr = f.cr.data[(y / 2) * f.cr.width + x / 2] as i32 - 128;
            let r = (cr * 104597) >> 16;
            let g = (cb * 25674 + cr * 53278) >> 16;
            let b = (cb * 132201) >> 16;
            let yy = ((yv - 16) * 76309) >> 16;
            let c = |v: i32| v.clamp(0, 255) as u32;
            rvb[y * w + x] = 0xff00_0000 | c(yy + r) << 16 | c(yy - g) << 8 | c(yy + b);
        }
    }
    agrandir(&rvb, w, h, dst);
}

/// Agrandissement bilinéaire (centres de pixels alignés) d'une image w×h
/// vers toute la surface.
fn agrandir(src: &[u32], w: usize, h: usize, dst: &mut Surface) {
    let (dl, dh) = (dst.l as usize, dst.h as usize);
    if w == 0 || h == 0 {
        return;
    }
    for j in 0..dh {
        // Position source en 1/256 de pixel.
        let sy = ((((j as i64 * 2 + 1) * h as i64 * 256) / (dh as i64 * 2)) - 128).max(0);
        let y0 = ((sy >> 8) as usize).min(h - 1);
        let y1 = (y0 + 1).min(h - 1);
        let fy = (sy & 255) as u32;
        for i in 0..dl {
            let sx = ((((i as i64 * 2 + 1) * w as i64 * 256) / (dl as i64 * 2)) - 128).max(0);
            let x0 = ((sx >> 8) as usize).min(w - 1);
            let x1 = (x0 + 1).min(w - 1);
            let fx = (sx & 255) as u32;
            let (a, b, c, d) = (src[y0 * w + x0], src[y0 * w + x1], src[y1 * w + x0], src[y1 * w + x1]);
            let m = |dec: u32| -> u32 {
                let p = |v: u32| (v >> dec) & 0xff;
                let haut = p(a) * (256 - fx) + p(b) * fx;
                let bas = p(c) * (256 - fx) + p(d) * fx;
                ((haut * (256 - fy) + bas * fy) >> 16) << dec
            };
            dst.px[j * dl + i] = 0xff00_0000 | m(16) | m(8) | m(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pes_mpeg1() {
        // Bourrage, tampon STD, PTS = 90000.
        let pts = 90000u64;
        let p = [
            0xff,
            0xff,
            0x40,
            0x20,
            0x21 | (((pts >> 30) & 7) as u8) << 1,
            (pts >> 22) as u8,
            (((pts >> 15) & 0x7f) as u8) << 1 | 1,
            (pts >> 7) as u8,
            ((pts & 0x7f) as u8) << 1 | 1,
            0xaa,
        ];
        let (t, d) = entete_pes(&p);
        assert_eq!(t, Some(90000));
        assert_eq!(&p[d..], &[0xaa]);
        assert_eq!(entete_pes(&[0x0f, 0xbb]), (None, 1));
    }

    #[test]
    fn agrandissement_uniforme() {
        let src = vec![0xff12_3456u32; 4];
        let mut d = Surface::new(4, 4, 0);
        agrandir(&src, 2, 2, &mut d);
        assert!(d.px.iter().all(|&p| p == 0xff12_3456));
    }
}
