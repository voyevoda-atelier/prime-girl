//! Archives `p_girl.dat`, `.se`, `.vc` : table de `u32` (décalages absolus),
//! le premier donne la taille de la table ; l'entrée n va de `table[n]` à
//! `table[n+1]` (FUN_004157e0). La dernière entrée vaut la taille du fichier.
//! Le numéro cité par le script est directement le rang dans l'archive.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct Archive {
    chemin: PathBuf,
    fichier: File,
    table: Vec<u32>,
}

impl Archive {
    pub fn ouvrir(chemin: &Path) -> std::io::Result<Archive> {
        let mut f = File::open(chemin)?;
        let taille = f.metadata()?.len();
        let mut b = [0u8; 4];
        f.read_exact(&mut b)?;
        let n = (u32::from_le_bytes(b) / 4) as usize;
        f.seek(SeekFrom::Start(0))?;
        let mut t = vec![0u8; 4 * n];
        f.read_exact(&mut t)?;
        let table: Vec<u32> = t.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let ok = table.last().map(|&x| x as u64 == taille).unwrap_or(false)
            && table.windows(2).all(|w| w[0] <= w[1]);
        if !ok {
            return Err(std::io::Error::other(format!("{} : table d'archive inattendue", chemin.display())));
        }
        Ok(Archive { chemin: chemin.to_path_buf(), fichier: f, table })
    }

    /// Nombre d'entrées utiles (sans la sentinelle).
    pub fn len(&self) -> usize {
        self.table.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn lire(&mut self, n: usize) -> std::io::Result<Vec<u8>> {
        if n >= self.len() {
            return Err(std::io::Error::other(format!("{} : entrée {n} hors de l'archive ({})", self.chemin.display(), self.len())));
        }
        let (a, b) = (self.table[n] as u64, self.table[n + 1] as u64);
        let mut v = vec![0u8; (b - a) as usize];
        self.fichier.seek(SeekFrom::Start(a))?;
        self.fichier.read_exact(&mut v)?;
        Ok(v)
    }
}
