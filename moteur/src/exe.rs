//! Données que le jeu d'origine garde dans son exécutable, lues dans le
//! `P_GIRL.EXE` du joueur (jamais recopiées dans le moteur).
//!
//! Table des cartes (FUN_00402e40) : à l'adresse 0x438190, des
//! enregistrements de 13 entiers (identifiant de carte, puis 12 drapeaux :
//! lieu proposé ou non), terminés par un identifiant -1 ; à 0x438608, les
//! coordonnées (x, y) des 12 lieux. Adresses de la version 1.01.

use std::path::Path;

/// Versions reconnues : (nom, taille, empreinte FNV-1a 64 bits du fichier).
/// Les adresses ci-dessous ne valent que pour elles ; tout autre exécutable
/// est refusé plutôt que lu au hasard.
const VERSIONS: &[(&str, u64, u64)] = &[("1.01", 278_528, 0x93f7_ef78_2923_22b4)];

const VA_CARTES: u32 = 0x0043_8190;
const VA_LIEUX: u32 = 0x0043_8608;
pub const NB_LIEUX: usize = 12;

#[derive(Clone, Debug)]
pub struct TableCartes {
    pub cartes: Vec<(i32, [bool; NB_LIEUX])>,
    pub lieux: [(i32, i32); NB_LIEUX],
}

struct Pe<'a> {
    d: &'a [u8],
    base: u32,
    sections: Vec<(u32, u32, u32, u32)>,
}

fn u16le(d: &[u8], p: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(p..p + 2)?.try_into().ok()?))
}

fn u32le(d: &[u8], p: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(p..p + 4)?.try_into().ok()?))
}

impl<'a> Pe<'a> {
    fn lire(d: &'a [u8]) -> Option<Pe<'a>> {
        if d.get(..2)? != b"MZ" {
            return None;
        }
        let pe = u32le(d, 0x3c)? as usize;
        if d.get(pe..pe + 4)? != b"PE\0\0" {
            return None;
        }
        let ns = u16le(d, pe + 6)? as usize;
        let taille_opt = u16le(d, pe + 20)? as usize;
        let base = u32le(d, pe + 24 + 28)?;
        let mut sections = Vec::new();
        let mut o = pe + 24 + taille_opt;
        for _ in 0..ns {
            // (adresse virtuelle, taille virtuelle, position brute, taille brute)
            sections.push((u32le(d, o + 12)?, u32le(d, o + 8)?, u32le(d, o + 20)?, u32le(d, o + 16)?));
            o += 40;
        }
        Some(Pe { d, base, sections })
    }

    fn i32_a(&self, va: u32) -> Option<i32> {
        let r = va.checked_sub(self.base)?;
        let &(sva, _, sra, srs) = self.sections.iter().find(|s| s.0 <= r && r < s.0 + s.1.max(s.3))?;
        let p = (sra + r - sva) as usize;
        if r - sva + 4 > srs {
            return None;
        }
        u32le(self.d, p).map(|x| x as i32)
    }

    /// Chaîne terminée par 00 à l'adresse virtuelle `va`.
    fn chaine_a(&self, va: u32) -> Option<&'a [u8]> {
        let r = va.checked_sub(self.base)?;
        let &(sva, _, sra, srs) = self.sections.iter().find(|s| s.0 <= r && r < s.0 + s.1.max(s.3))?;
        if r - sva >= srs {
            return None;
        }
        let p = (sra + r - sva) as usize;
        let fin = p + self.d.get(p..)?.iter().position(|&b| b == 0)?;
        Some(&self.d[p..fin])
    }
}

/// Lit des chaînes de l'exécutable du joueur (version 1.01 seulement) :
/// pour chaque adresse, la chaîne en Shift-JIS ; pour une table de
/// pointeurs, la chaîne pointée.
pub struct ChainesExe {
    d: Vec<u8>,
}

impl ChainesExe {
    pub fn lire(chemin: &Path) -> Result<ChainesExe, String> {
        let d = std::fs::read(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
        version(&d)?;
        Pe::lire(&d).ok_or("exécutable Windows illisible")?;
        Ok(ChainesExe { d })
    }

    pub fn chaine(&self, va: u32) -> Option<Vec<u8>> {
        Pe::lire(&self.d)?.chaine_a(va).map(|c| c.to_vec())
    }

    /// Chaîne pointée par l'entrée `k` de la table de pointeurs `table`.
    pub fn pointee(&self, table: u32, k: u32) -> Option<Vec<u8>> {
        let pe = Pe::lire(&self.d)?;
        let p = pe.i32_a(table + 4 * k)? as u32;
        pe.chaine_a(p).map(|c| c.to_vec())
    }
}

/// FNV-1a 64 bits (identification de l'exécutable, pas de sécurité).
pub fn fnv1a64(d: &[u8]) -> u64 {
    let mut h = Fnv::new();
    h.ajouter(d);
    h.fin()
}

/// FNV-1a 64 bits par morceaux.
pub struct Fnv(u64);

impl Fnv {
    pub fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    pub fn ajouter(&mut self, d: &[u8]) {
        for &b in d {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    pub fn fin(&self) -> u64 {
        self.0
    }
}

impl Default for Fnv {
    fn default() -> Self {
        Fnv::new()
    }
}

/// Nom de la version reconnue, ou une erreur qui décrit le fichier.
pub fn version(d: &[u8]) -> Result<&'static str, String> {
    let h = fnv1a64(d);
    VERSIONS
        .iter()
        .find(|v| v.1 == d.len() as u64 && v.2 == h)
        .map(|v| v.0)
        .ok_or_else(|| {
            format!(
                "version de P_GIRL.EXE non reconnue ({} octets, empreinte {h:016x}) : seule la 1.01 est connue",
                d.len()
            )
        })
}

impl TableCartes {
    pub fn lire(chemin: &Path) -> Result<TableCartes, String> {
        let d = std::fs::read(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
        version(&d)?;
        let pe = Pe::lire(&d).ok_or("exécutable Windows illisible")?;
        let lire = |va: u32| pe.i32_a(va).ok_or(format!("adresse 0x{va:x} hors de l'exécutable"));
        let mut cartes = Vec::new();
        for k in 0..64u32 {
            let base = VA_CARTES + k * 13 * 4;
            let id = lire(base)?;
            if id == -1 {
                break;
            }
            let mut drapeaux = [false; NB_LIEUX];
            for (i, d) in drapeaux.iter_mut().enumerate() {
                match lire(base + 4 * (i as u32 + 1))? {
                    0 => {}
                    1 => *d = true,
                    _ => return Err("table des cartes inattendue : autre version de P_GIRL.EXE ?".into()),
                }
            }
            cartes.push((id, drapeaux));
        }
        if cartes.is_empty() || cartes.len() >= 64 {
            return Err("table des cartes introuvable : autre version de P_GIRL.EXE ?".into());
        }
        let mut lieux = [(0, 0); NB_LIEUX];
        for (i, l) in lieux.iter_mut().enumerate() {
            let (x, y) = (lire(VA_LIEUX + 8 * i as u32)?, lire(VA_LIEUX + 8 * i as u32 + 4)?);
            if !(0..640).contains(&x) || !(0..480).contains(&y) {
                return Err("coordonnées des lieux inattendues : autre version de P_GIRL.EXE ?".into());
            }
            *l = (x, y);
        }
        Ok(TableCartes { cartes, lieux })
    }
}
