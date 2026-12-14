//! Points de reprise et positions dans le script, indépendants de la langue.
//!
//! L'original enregistre dans `P_GIRL.sav` des décalages en octets (point de
//! reprise, adresses de retour) : une sauvegarde ne vaut que pour le script
//! exact qui l'a faite. Un script traduit change de taille à chaque
//! correction, alors que ses commandes restent les mêmes et dans le même
//! ordre (36 166 dans PRIME GIRL, vérifié par `pg_texte.py reinjecter`). Le
//! moteur réécrit enregistre donc une **ancre** : le rang de la commande, et
//! pour un texte, sa place dans le bloc de texte qui suit la commande
//! précédente. Les pages de texte de PRIME GIRL commencent toujours au début
//! d'un tel bloc (une page = une unité de traduction, jamais de commande ni
//! d'étiquette au milieu d'une unité), si bien qu'une ancre de texte a
//! toujours `texte = 0` et désigne le même endroit dans toutes les langues.
//!
//! Une **empreinte des commandes** (FNV-1a de leurs octets) identifie le jeu
//! d'instructions : identique pour le script japonais et ses traductions,
//! différente pour un autre script. Le décalage en octets reste enregistré
//! en plus : il sert quand le script est exactement le même.

use std::fmt::Write;

/// Position dans le script : rang de commande (voir l'en-tête du module).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ancre {
    /// Nombre de commandes avant la position.
    pub commande: u32,
    /// Éléments (lignes de texte) entre la commande précédente et la
    /// position ; 0 au début d'un bloc de texte.
    pub texte: u32,
    /// La position est la commande de rang `commande` elle-même.
    pub sur_commande: bool,
}

/// Copie de l'état au point de reprise (FUN_00412f60 et l'écriture d'un
/// emplacement, FUN_00406740) : ce qu'il faut pour reprendre la partie.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reprise {
    /// Élément où reprendre (rang dans le script chargé).
    pub elem: usize,
    pub g: Vec<i32>,
    pub r: [i32; 10],
    /// Adresses de retour (rangs d'élément).
    pub pile: Vec<usize>,
    /// Fond : (image, numéro après variante) ou (couleur, COLORREF).
    pub fond: (bool, i32),
    pub fond_xy: (i32, i32),
    /// Trois emplacements : id, sprite, planche, visage, f, g, h (op 0x1b,
    /// FUN_00414960) ; id = -1 emplacement libre.
    pub persos: [[i32; 7]; 3],
    /// Musique (`+0x1ae4`, `+0x1ae8`).
    pub musique: (i32, i32),
    /// Bruitage en boucle, -1 aucun.
    pub son_boucle: i32,
    /// Effet durable (`+0x1af4` et son argument).
    pub effet_durable: (i32, i32),
    pub plage_variante: i32,
    pub regle_1af8: i32,
    pub texte_instant: bool,
    pub boutons_menu: [i32; 3],
}

/// Erreur de lecture d'une sauvegarde, en français (journal) et en anglais
/// (boîtes de message d'une traduction).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Erreur {
    pub fr: String,
    pub en: String,
}

impl Erreur {
    pub fn new(fr: impl Into<String>, en: impl Into<String>) -> Erreur {
        Erreur { fr: fr.into(), en: en.into() }
    }

    /// Texte dans la langue des menus.
    pub fn texte(&self, anglais: bool) -> &str {
        if anglais { &self.en } else { &self.fr }
    }
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.fr)
    }
}

/// Bornes des valeurs lues (relecture R5) : une valeur abîmée hors de ces
/// bornes fait refuser la sauvegarde au lieu de figer ou de faire planter
/// le jeu.
#[derive(Clone, Copy, Debug)]
pub struct Bornes {
    /// Variables g du script.
    pub nb_g: usize,
    /// Entrées de `p_girl.se` (bruitages) et morceaux MIDI de l'en-tête.
    /// (Un numéro d'image de fond est seulement borné à 0..=0xffff : une
    /// image absente donne un fond noir, comme dans le jeu.)
    pub sons: usize,
    pub musiques: usize,
}

/// Tables de traduction entre rangs d'élément et ancres pour un script.
pub struct Rangs<'a> {
    /// Nombre de commandes avant chaque élément.
    pub rang_cmd: &'a [u32],
    /// Rang d'élément de chaque commande.
    pub elem_cmd: &'a [usize],
    pub nb_elements: usize,
}

impl Rangs<'_> {
    pub fn ancre(&self, elem: usize) -> Ancre {
        if elem >= self.nb_elements {
            return Ancre { commande: self.elem_cmd.len() as u32, texte: 0, sur_commande: false };
        }
        let c = self.rang_cmd[elem];
        if self.elem_cmd.get(c as usize) == Some(&elem) {
            return Ancre { commande: c, texte: 0, sur_commande: true };
        }
        let debut_bloc = if c == 0 { 0 } else { self.elem_cmd[c as usize - 1] + 1 };
        Ancre { commande: c, texte: (elem - debut_bloc) as u32, sur_commande: false }
    }

    /// Rang d'élément d'une ancre ; `exact` est faux si la place dans le
    /// bloc de texte n'existe pas dans ce script (repli : début du bloc).
    pub fn elem(&self, a: Ancre) -> Result<(usize, bool), Erreur> {
        let c = a.commande as usize;
        if c > self.elem_cmd.len() {
            return Err(Erreur::new(
                format!("commande {c} hors du script ({} commandes)", self.elem_cmd.len()),
                format!("position {c} is outside the script ({} commands)", self.elem_cmd.len()),
            ));
        }
        if a.sur_commande {
            return self
                .elem_cmd
                .get(c)
                .map(|&e| (e, true))
                .ok_or_else(|| Erreur::new(format!("commande {c} absente"), format!("position {c} is outside the script")));
        }
        let debut_bloc = if c == 0 { 0 } else { self.elem_cmd[c - 1] + 1 };
        let fin_bloc = self.elem_cmd.get(c).copied().unwrap_or(self.nb_elements);
        let e = debut_bloc + a.texte as usize;
        if e < fin_bloc || (a.texte == 0 && e <= fin_bloc) {
            Ok((e, true))
        } else {
            Ok((debut_bloc, false))
        }
    }
}

/// Écriture d'un point de reprise en lignes `clé valeurs…` (format du
/// moteur réécrit, texte ASCII).
pub fn ecrire(r: &Reprise, rangs: &Rangs, octet_elem: &dyn Fn(usize) -> usize, t: &mut String) {
    let anc = |a: Ancre| format!("{} {} {}", a.commande, a.texte, a.sur_commande as u8);
    let _ = writeln!(t, "position {}", anc(rangs.ancre(r.elem)));
    let _ = writeln!(t, "decalage {}", octet_elem(r.elem));
    let _ = writeln!(t, "g {}", liste(&r.g));
    let _ = writeln!(t, "r {}", liste(&r.r));
    let p: Vec<String> = r.pile.iter().map(|&e| anc(rangs.ancre(e))).collect();
    let _ = writeln!(t, "pile {}", p.join(" ; "));
    let po: Vec<String> = r.pile.iter().map(|&e| octet_elem(e).to_string()).collect();
    let _ = writeln!(t, "pile-decalages {}", po.join(" "));
    let _ = writeln!(t, "fond {} {} {} {}", r.fond.0 as u8, r.fond.1, r.fond_xy.0, r.fond_xy.1);
    for p in &r.persos {
        let _ = writeln!(t, "perso {}", liste(p));
    }
    let _ = writeln!(t, "musique {} {}", r.musique.0, r.musique.1);
    let _ = writeln!(t, "son-boucle {}", r.son_boucle);
    let _ = writeln!(t, "effet-durable {} {}", r.effet_durable.0, r.effet_durable.1);
    let _ = writeln!(t, "plage-variante {}", r.plage_variante);
    let _ = writeln!(t, "regle-1af8 {}", r.regle_1af8);
    let _ = writeln!(t, "texte-instant {}", r.texte_instant as u8);
    let _ = writeln!(t, "boutons-menu {}", liste(&r.boutons_menu));
}

pub fn liste<T: std::fmt::Display>(v: &[T]) -> String {
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")
}

/// Lignes `clé valeurs` d'un fichier (les clés répétées gardent leur ordre).
pub fn champs(texte: &str) -> Vec<(&str, &str)> {
    texte
        .lines()
        .filter_map(|l| {
            let l = l.trim_end();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            Some(l.split_once(' ').unwrap_or((l, "")))
        })
        .collect()
}

pub fn entiers(v: &str) -> Result<Vec<i32>, Erreur> {
    v.split_whitespace()
        .map(|x| x.parse().map_err(|_| Erreur::new(format!("nombre attendu : {x}"), format!("number expected: {x}"))))
        .collect()
}

fn illisible(champ: &str, v: &str) -> Erreur {
    let v: String = v.chars().take(40).collect();
    Erreur::new(format!("champ « {champ} » illisible : {v}"), format!("unreadable field \"{champ}\": {v}"))
}

/// `n` entiers exactement.
fn n_entiers(champ: &str, v: &str, n: usize) -> Result<Vec<i32>, Erreur> {
    let x = entiers(v).map_err(|_| illisible(champ, v))?;
    if x.len() != n {
        return Err(illisible(champ, v));
    }
    Ok(x)
}

/// Une valeur dans `[min, max]`.
fn borne(champ: &str, x: i32, min: i32, max: i32) -> Result<i32, Erreur> {
    if x < min || x > max {
        return Err(Erreur::new(
            format!("champ « {champ} » hors des bornes : {x} (de {min} à {max})"),
            format!("field \"{champ}\" out of range: {x} ({min} to {max})"),
        ));
    }
    Ok(x)
}

fn ancre_lue(v: &str) -> Result<Ancre, Erreur> {
    let n = n_entiers("position", v, 3)?;
    if n[0] < 0 || n[1] < 0 || !(0..=1).contains(&n[2]) {
        return Err(illisible("position", v));
    }
    Ok(Ancre { commande: n[0] as u32, texte: n[1] as u32, sur_commande: n[2] != 0 })
}

/// Champs qu'écrit `ecrire`, tous exigés à la lecture (relecture R1) ;
/// `perso` trois fois exactement, les autres une fois.
pub const CHAMPS_EXIGES: [&str; 16] = [
    "position",
    "decalage",
    "g",
    "r",
    "pile",
    "pile-decalages",
    "fond",
    "perso",
    "musique",
    "son-boucle",
    "effet-durable",
    "plage-variante",
    "regle-1af8",
    "texte-instant",
    "boutons-menu",
    "empreinte-commandes",
];

/// Résultat d'une relecture.
#[derive(Debug)]
pub struct Lecture {
    pub reprise: Reprise,
    /// Positions retrouvées seulement au début de leur bloc de texte.
    pub inexactes: usize,
    /// Sauvegarde faite avec un script dont les commandes diffèrent (autre
    /// version du correctif) : positions prises par leurs ancres, à
    /// signaler au joueur (relecture R8).
    pub autre_script: bool,
}

/// Relit un point de reprise. `meme_script` : le script chargé est celui qui
/// a écrit la sauvegarde (empreinte du script entier égale) ; on prend alors
/// les décalages en octets, sinon les ancres. Chaque champ est exigé, une
/// fois (`perso` trois fois), et chaque valeur bornée ; rien n'est pris à
/// moitié : la moindre anomalie fait refuser la sauvegarde.
pub fn lire(
    texte: &str, rangs: &Rangs, meme_script: bool, elem_octet: &dyn Fn(usize) -> Option<usize>, b: &Bornes,
) -> Result<(Reprise, usize), Erreur> {
    let mut r = Reprise {
        elem: 0,
        g: vec![0; b.nb_g],
        r: [0; 10],
        pile: Vec::new(),
        fond: (false, 0),
        fond_xy: (0, 0),
        persos: [[-1; 7]; 3],
        musique: (-1, 0),
        son_boucle: -1,
        effet_durable: (-1, 0),
        plage_variante: 0,
        regle_1af8: 0,
        texte_instant: false,
        boutons_menu: [0; 3],
    };
    let mut vus: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let mut inexactes = 0;
    let mut position = None;
    let mut decalage = None;
    let mut pile = Vec::new();
    let mut pile_dec = Vec::new();
    let mut k_perso = 0;
    let i8_ = (i8::MIN as i32, i8::MAX as i32);
    let i16_ = (i16::MIN as i32, i16::MAX as i32);
    for (k, v) in champs(texte) {
        if let Some(c) = CHAMPS_EXIGES.iter().find(|c| **c == k) {
            let n = vus.entry(c).or_default();
            *n += 1;
            let max = if k == "perso" { 3 } else { 1 };
            if *n > max {
                return Err(Erreur::new(format!("champ « {k} » répété"), format!("field \"{k}\" repeated")));
            }
        }
        match k {
            "position" => position = Some(ancre_lue(v)?),
            "decalage" => decalage = Some(v.trim().parse::<usize>().map_err(|_| illisible(k, v))?),
            "g" => r.g = n_entiers(k, v, b.nb_g)?,
            "r" => r.r.copy_from_slice(&n_entiers(k, v, 10)?),
            "pile" => {
                for a in v.split(';').map(str::trim).filter(|a| !a.is_empty()) {
                    if pile.len() >= 10 {
                        return Err(Erreur::new("pile de plus de 10 niveaux", "call stack deeper than 10 levels"));
                    }
                    pile.push(ancre_lue(a)?);
                }
            }
            "pile-decalages" => {
                pile_dec = v.split_whitespace().map(|x| x.parse::<usize>().map_err(|_| illisible(k, v))).collect::<Result<_, _>>()?;
            }
            "fond" => {
                let x = n_entiers(k, v, 4)?;
                let image = borne(k, x[0], 0, 1)? != 0;
                let n = if image { borne(k, x[1], 0, 0xffff)? } else { borne(k, x[1], 0, 0xff_ffff)? };
                r.fond = (image, n);
                r.fond_xy = (borne(k, x[2], -4096, 4096)?, borne(k, x[3], -4096, 4096)?);
            }
            "perso" => {
                let x = n_entiers(k, v, 7)?;
                let id = borne(k, x[0], -1, i8_.1)?;
                if id >= 0 {
                    borne(k, x[1], i16_.0, i16_.1)?;
                    borne(k, x[2], i16_.0, i16_.1)?;
                    for &y in &x[3..] {
                        borne(k, y, i8_.0, i8_.1)?;
                    }
                }
                r.persos[k_perso].copy_from_slice(&x);
                k_perso += 1;
            }
            "musique" => {
                let x = n_entiers(k, v, 2)?;
                r.musique = (borne(k, x[0], -1, b.musiques as i32 - 1)?, borne(k, x[1], i8_.0, i8_.1)?);
            }
            "son-boucle" => r.son_boucle = borne(k, n_entiers(k, v, 1)?[0], -1, b.sons as i32 - 1)?,
            "effet-durable" => {
                let x = n_entiers(k, v, 2)?;
                r.effet_durable = match x[0] {
                    -1 => (-1, x[1]),
                    0x15 => (0x15, borne(k, x[1], i16_.0, i16_.1)?),
                    0x17 | 0x18 => (x[0], borne(k, x[1], i8_.0, i8_.1)?),
                    _ => return Err(illisible(k, v)),
                };
            }
            "plage-variante" => r.plage_variante = borne(k, n_entiers(k, v, 1)?[0], 0, 2)?,
            "regle-1af8" => r.regle_1af8 = n_entiers(k, v, 1)?[0],
            "texte-instant" => r.texte_instant = borne(k, n_entiers(k, v, 1)?[0], 0, 1)? != 0,
            "boutons-menu" => {
                let x = n_entiers(k, v, 3)?;
                for (d, &y) in r.boutons_menu.iter_mut().zip(&x) {
                    *d = borne(k, y, 0, 1)?;
                }
            }
            _ => {}
        }
    }
    for c in CHAMPS_EXIGES {
        let attendu = if c == "perso" { 3 } else { 1 };
        if vus.get(c).copied().unwrap_or(0) != attendu {
            return Err(Erreur::new(
                format!("sauvegarde incomplète (champ « {c} » absent)"),
                format!("the save file is incomplete (field \"{c}\" missing)"),
            ));
        }
    }
    if pile_dec.len() != pile.len() {
        return Err(illisible("pile-decalages", ""));
    }
    let position = position.expect("position exigée");
    let mut resoudre = |a: Ancre, octet: Option<usize>| -> Result<usize, Erreur> {
        let (e, exact) = rangs.elem(a)?;
        if meme_script {
            // Même script : décalage en octets et ancre doivent désigner le
            // même élément (un fichier retouché ou abîmé est refusé).
            return match octet.and_then(elem_octet) {
                Some(o) if o == e && exact => Ok(e),
                _ => Err(Erreur::new("position incohérente (décalage et rang de commande)", "inconsistent position in the save file")),
            };
        }
        if !exact {
            inexactes += 1;
        }
        Ok(e)
    };
    r.elem = resoudre(position, decalage)?;
    for (i, a) in pile.iter().enumerate() {
        let e = resoudre(*a, pile_dec.get(i).copied())?;
        r.pile.push(e);
    }
    Ok((r, inexactes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ancres_aller_retour() {
        // Éléments : T T C T C C T T T (C = commande).
        let est_cmd = [false, false, true, false, true, true, false, false, false];
        let mut rang_cmd = Vec::new();
        let mut elem_cmd = Vec::new();
        for (i, &c) in est_cmd.iter().enumerate() {
            rang_cmd.push(elem_cmd.len() as u32);
            if c {
                elem_cmd.push(i);
            }
        }
        let r = Rangs { rang_cmd: &rang_cmd, elem_cmd: &elem_cmd, nb_elements: est_cmd.len() };
        for e in 0..est_cmd.len() {
            let a = r.ancre(e);
            assert_eq!(r.elem(a).unwrap(), (e, true), "élément {e}, ancre {a:?}");
        }
        assert_eq!(r.ancre(3), Ancre { commande: 1, texte: 0, sur_commande: false });
        assert_eq!(r.ancre(4), Ancre { commande: 1, texte: 0, sur_commande: true });
        assert_eq!(r.ancre(7), Ancre { commande: 3, texte: 1, sur_commande: false });
        // Un script où le dernier bloc n'a qu'une ligne : repli au début du bloc.
        let rang2 = [0u32, 0, 0, 1, 1, 2, 3];
        let cmd2 = [2usize, 4, 5];
        let r2 = Rangs { rang_cmd: &rang2, elem_cmd: &cmd2, nb_elements: 7 };
        assert_eq!(r2.elem(Ancre { commande: 3, texte: 2, sur_commande: false }).unwrap(), (6, false));
    }
}
