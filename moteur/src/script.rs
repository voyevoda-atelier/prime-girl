//! Lecture du script `p_girl.scr` (moteur « Driver » de Falstaff).
//!
//! Format établi en décompilant l'exécutable d'origine (version 1.01) et
//! documenté dans `docs/file-formats.md` et `docs/original-engine.md` ; prototype Python de
//! référence : `outils/pg_script.py`. Le découpage produit ici doit être
//! identique à celui du prototype (test `tests/contre_python.rs`).
//!
//! Les adresses `FUN_00xxxxxx` citées sont celles de `P_GIRL.EXE` 1.01.

use std::fmt::Write as _;

#[derive(Debug)]
pub struct Erreur(pub String);

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Erreur {}

fn err<T>(m: impl Into<String>) -> Result<T, Erreur> {
    Err(Erreur(m.into()))
}

/// Opérande « valeur » de 4 octets (FUN_00412ba0). Les 7 bits de poids fort
/// portent la nature ; la forme d'écriture des négatifs (32 bits complets
/// ou 25 bits) est gardée pour pouvoir réécrire le script à l'identique.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Val {
    Imm(i32),
    Imm25(i32),
    G(u32),
    S(u32),
    R(u32),
    /// Nombre marqué « image » (op 0x13 : charger une image plutôt qu'une couleur).
    Cg(u32),
    /// Nombre marqué « opérateur » (comparaisons, mode de l'op 0x04).
    Op(u32),
}

impl Val {
    pub fn decoder(w: u32) -> Result<Val, Erreur> {
        let tag = w & 0xFE00_0000;
        let idx = w & 0x01FF_FFFF;
        Ok(match tag {
            0x1000_0000 => Val::G(idx),
            0x2000_0000 => Val::S(idx),
            0x4000_0000 => Val::R(idx),
            0x8000_0000 => Val::Cg(idx),
            0x0800_0000 => Val::Op(idx),
            0 if w & 0x0100_0000 == 0 => Val::Imm(w as i32),
            0xFE00_0000 if w & 0x0100_0000 != 0 => Val::Imm(w as i32),
            0 => Val::Imm25((w as i64 - (1i64 << 25)) as i32),
            _ => return err(format!("nature d'opérande inconnue 0x{w:08x}")),
        })
    }

    /// Valeur immédiate, image ou opérateur (sans variable).
    pub fn brute(self) -> Option<i32> {
        match self {
            Val::Imm(x) | Val::Imm25(x) => Some(x),
            Val::Cg(x) | Val::Op(x) => Some(x as i32),
            _ => None,
        }
    }

    pub fn est_variable(self) -> bool {
        matches!(self, Val::G(_) | Val::S(_) | Val::R(_))
    }

    /// Jeton canonique, même écriture que `outils/pg_canon.py`.
    pub fn canon(self) -> String {
        match self {
            Val::Imm(x) => format!("imm:{x}"),
            Val::Imm25(x) => format!("imm25:{x}"),
            Val::G(x) => format!("g:{x}"),
            Val::S(x) => format!("s:{x}"),
            Val::R(x) => format!("r:{x}"),
            Val::Cg(x) => format!("cg:{x}"),
            Val::Op(x) => format!("op:{x}"),
        }
    }
}

/// Élément d'un choix (op 0x18).
#[derive(Clone, Debug)]
pub struct ElementChoix {
    /// 0 : mot-clé du message précédent ; 1, 2 : texte ; 3 : partie d'image ; 4 : rectangle.
    pub genre: i8,
    pub cible: Val,
    pub x: Option<Val>,
    pub y: Option<Val>,
    pub texte: Option<Vec<u8>>,
    /// Genre 3 : rangée de la partie d'image.
    pub rangee: Option<i8>,
    /// Genre 4 : largeur et hauteur.
    pub taille: Option<(Val, Val)>,
}

#[derive(Clone, Debug)]
pub struct Choix {
    pub nb: i8,
    pub genre: i8,
    pub delai: Val,
    pub cible_delai: Val,
    pub partie: Option<i16>,
    pub elements: Vec<ElementChoix>,
}

/// Commande décodée. Les noms suivent `outils/pg_script.py` ; le sens de
/// chaque commande est dans la fiche du moteur.
#[derive(Clone, Debug)]
pub enum Cmd {
    ReinitPartie,
    AppelSys(Val),
    Aller(Val),
    MarqueLu(i16),
    SaufSi { cible: Val, mode: Val, conds: Vec<(Val, Val, Val)> },
    Calcul { k: i8, var: Val, v: Option<Val>, expr: Option<(Val, Val, Val)> },
    Appel { cible: i16, args: Vec<Val> },
    Retour,
    TexteInstant(i8),
    BoutonMenu(i8, i8),
    Regle1af8(Val),
    SautLu(Val),
    SceneVue(i16),
    FinRejeu(i8),
    SuiviB(i16),
    FinRejeuF(i8),
    Musique { mode: i8, v: Option<Val> },
    Voix { n: i16, a: i8, b: i8 },
    Son { n: i16, a: i8 },
    Fond([Val; 5]),
    Image([Val; 10]),
    Effet0b { a: i8, b: i16, c: i16 },
    Attente { v: Val, a: i8 },
    Chrono { n: i16, v: Val },
    Choix(Choix),
    Carte { v: Val, n: i16 },
    Effet { k: i8, a: Option<i8>, b: Option<i8> },
    Perso { a: i8, b: i8, sprite: i16, planche: i16, visage: i8, f: i8, g: i8, h: i8 },
    FenetreTexte(i8),
    Panoramique([i16; 5]),
    Effet15(i16),
    Video { v: Val, a: i8 },
    Puce { k: i8, v: Option<[Val; 6]> },
}

pub const NOMS: [&str; 33] = [
    "reinit_partie", "appel_sys", "aller", "marque_lu", "sauf_si", "calcul", "appel",
    "retour", "texte_instant", "bouton_menu", "regle_1af8", "saut_lu", "scene_vue",
    "fin_rejeu", "suivi_b", "fin_rejeu_f", "musique", "voix", "son", "fond", "image",
    "effet_0b", "attente", "chrono", "choix", "carte", "effet", "perso", "fenetre_texte",
    "panoramique", "effet_15", "video", "puce",
];

impl Cmd {
    pub fn op(&self) -> u8 {
        match self {
            Cmd::ReinitPartie => 0x00,
            Cmd::AppelSys(_) => 0x01,
            Cmd::Aller(_) => 0x02,
            Cmd::MarqueLu(_) => 0x03,
            Cmd::SaufSi { .. } => 0x04,
            Cmd::Calcul { .. } => 0x05,
            Cmd::Appel { .. } => 0x06,
            Cmd::Retour => 0x07,
            Cmd::TexteInstant(_) => 0x08,
            Cmd::BoutonMenu(..) => 0x09,
            Cmd::Regle1af8(_) => 0x0a,
            Cmd::SautLu(_) => 0x0b,
            Cmd::SceneVue(_) => 0x0c,
            Cmd::FinRejeu(_) => 0x0d,
            Cmd::SuiviB(_) => 0x0e,
            Cmd::FinRejeuF(_) => 0x0f,
            Cmd::Musique { .. } => 0x10,
            Cmd::Voix { .. } => 0x11,
            Cmd::Son { .. } => 0x12,
            Cmd::Fond(_) => 0x13,
            Cmd::Image(_) => 0x14,
            Cmd::Effet0b { .. } => 0x15,
            Cmd::Attente { .. } => 0x16,
            Cmd::Chrono { .. } => 0x17,
            Cmd::Choix(_) => 0x18,
            Cmd::Carte { .. } => 0x19,
            Cmd::Effet { .. } => 0x1a,
            Cmd::Perso { .. } => 0x1b,
            Cmd::FenetreTexte(_) => 0x1c,
            Cmd::Panoramique(_) => 0x1d,
            Cmd::Effet15(_) => 0x1e,
            Cmd::Video { .. } => 0x1f,
            Cmd::Puce { .. } => 0x20,
        }
    }

    pub fn nom(&self) -> &'static str {
        NOMS[self.op() as usize]
    }

    /// Opérandes nommés au format canonique de `outils/pg_canon.py`.
    pub fn canon(&self) -> String {
        let mut o: Vec<String> = Vec::new();
        let mut p = |n: &str, v: String| o.push(format!("{n}={v}"));
        let t3 = |t: &(Val, Val, Val)| format!("({} {} {})", t.0.canon(), t.1.canon(), t.2.canon());
        match self {
            Cmd::ReinitPartie | Cmd::Retour => {}
            Cmd::Aller(v) => p("cible", v.canon()),
            Cmd::AppelSys(v) | Cmd::Regle1af8(v) | Cmd::SautLu(v) => p("v", v.canon()),
            Cmd::MarqueLu(n) | Cmd::SceneVue(n) | Cmd::SuiviB(n) | Cmd::Effet15(n) => {
                p("n", n.to_string())
            }
            Cmd::SaufSi { cible, mode, conds } => {
                p("cible", cible.canon());
                p("mode", mode.canon());
                for c in conds {
                    p("cond", t3(c));
                }
            }
            Cmd::Calcul { k, var, v, expr } => {
                p("k", k.to_string());
                p("var", var.canon());
                if let Some(v) = v {
                    p("v", v.canon());
                }
                if let Some(e) = expr {
                    p("expr", t3(e));
                }
            }
            Cmd::Appel { cible, args } => {
                p("cible", cible.to_string());
                for a in args {
                    p("arg", a.canon());
                }
            }
            Cmd::TexteInstant(n) | Cmd::FinRejeu(n) | Cmd::FinRejeuF(n) | Cmd::FenetreTexte(n) => {
                p("n", n.to_string())
            }
            Cmd::BoutonMenu(a, b) => {
                p("a", a.to_string());
                p("b", b.to_string());
            }
            Cmd::Musique { mode, v } => {
                p("mode", mode.to_string());
                if let Some(v) = v {
                    p("v", v.canon());
                }
            }
            Cmd::Voix { n, a, b } => {
                p("n", n.to_string());
                p("a", a.to_string());
                p("b", b.to_string());
            }
            Cmd::Son { n, a } => {
                p("n", n.to_string());
                p("a", a.to_string());
            }
            Cmd::Fond(v) => {
                for (i, x) in v.iter().enumerate() {
                    p(&format!("v{i}"), x.canon());
                }
            }
            Cmd::Image(v) => {
                for (i, x) in v.iter().enumerate() {
                    p(&format!("v{i}"), x.canon());
                }
            }
            Cmd::Effet0b { a, b, c } => {
                p("a", a.to_string());
                p("b", b.to_string());
                p("c", c.to_string());
            }
            Cmd::Attente { v, a } | Cmd::Video { v, a } => {
                p("v", v.canon());
                p("a", a.to_string());
            }
            Cmd::Chrono { n, v } => {
                p("n", n.to_string());
                p("v", v.canon());
            }
            Cmd::Choix(c) => {
                p("nb", c.nb.to_string());
                p("type", c.genre.to_string());
                p("v0", c.delai.canon());
                p("v1", c.cible_delai.canon());
                if let Some(pa) = c.partie {
                    p("partie", pa.to_string());
                }
                for e in &c.elements {
                    let mut t = vec![e.genre.to_string(), e.cible.canon()];
                    if let Some(x) = e.x {
                        t.push(x.canon());
                    }
                    if let Some(y) = e.y {
                        t.push(y.canon());
                    }
                    if let Some(z) = &e.texte {
                        t.push(format!("z:{}", hex(z)));
                    }
                    if let Some(r) = e.rangee {
                        t.push(r.to_string());
                    }
                    if let Some((w, h)) = e.taille {
                        t.push(w.canon());
                        t.push(h.canon());
                    }
                    p("item", format!("({})", t.join(" ")));
                }
            }
            Cmd::Carte { v, n } => {
                p("v", v.canon());
                p("n", n.to_string());
            }
            Cmd::Effet { k, a, b } => {
                p("k", k.to_string());
                if let Some(a) = a {
                    p("a", a.to_string());
                }
                if let Some(b) = b {
                    p("b", b.to_string());
                }
            }
            Cmd::Perso { a, b, sprite, planche, visage, f, g, h } => {
                p("a", a.to_string());
                p("b", b.to_string());
                p("sprite", sprite.to_string());
                p("planche", planche.to_string());
                p("visage", visage.to_string());
                p("f", f.to_string());
                p("g", g.to_string());
                p("h", h.to_string());
            }
            Cmd::Panoramique(v) => {
                for (i, x) in v.iter().enumerate() {
                    p(&format!("v{i}"), x.to_string());
                }
            }
            Cmd::Puce { k, v } => {
                p("k", k.to_string());
                if let Some(v) = v {
                    for (i, x) in v.iter().enumerate() {
                        p(&format!("v{i}"), x.canon());
                    }
                }
            }
        }
        o.join(" ")
    }
}

pub fn hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 2);
    for x in b {
        let _ = write!(s, "{x:02x}");
    }
    s
}

struct Lecteur<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Lecteur<'a> {
    fn prendre(&mut self, n: usize) -> Result<&'a [u8], Erreur> {
        if self.p + n > self.b.len() {
            return err("lecture au-delà de la fin du script");
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }
    fn s8(&mut self) -> Result<i8, Erreur> {
        Ok(self.prendre(1)?[0] as i8)
    }
    fn s16(&mut self) -> Result<i16, Erreur> {
        let s = self.prendre(2)?;
        Ok(i16::from_le_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Result<u32, Erreur> {
        let s = self.prendre(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn v(&mut self) -> Result<Val, Erreur> {
        Val::decoder(self.u32()?)
    }
    fn l(&mut self) -> Result<Val, Erreur> {
        let v = self.v()?;
        if !v.est_variable() {
            return err("référence de variable invalide");
        }
        Ok(v)
    }
    fn v3(&mut self) -> Result<(Val, Val, Val), Erreur> {
        Ok((self.v()?, self.v()?, self.v()?))
    }
    fn chaine(&mut self) -> Result<Vec<u8>, Erreur> {
        let reste = &self.b[self.p..];
        let Some(fin) = reste.iter().position(|&c| c == 0) else {
            return err("chaîne sans 00");
        };
        let s = reste[..fin].to_vec();
        self.p += fin + 1;
        Ok(s)
    }
}

/// Lit les opérandes d'une commande (gestionnaires de la table 0x855714).
fn lire_commande(r: &mut Lecteur, op: u8) -> Result<Cmd, Erreur> {
    Ok(match op {
        0x00 => Cmd::ReinitPartie,
        0x01 => Cmd::AppelSys(r.v()?),
        0x02 => Cmd::Aller(r.v()?),
        0x03 => Cmd::MarqueLu(r.s16()?),
        0x04 => {
            let cible = r.v()?;
            let n = r.s16()?;
            let mode = r.v()?;
            let mut conds = Vec::new();
            for _ in 0..n.max(0) {
                conds.push(r.v3()?);
            }
            Cmd::SaufSi { cible, mode, conds }
        }
        0x05 => {
            let k = r.s8()?;
            let var = r.l()?;
            if k == 3 {
                Cmd::Calcul { k, var, v: Some(r.v()?), expr: None }
            } else {
                Cmd::Calcul { k, var, v: None, expr: Some(r.v3()?) }
            }
        }
        0x06 => {
            let cible = r.s16()?;
            let n = r.s8()?;
            let mut args = Vec::new();
            for _ in 0..n.max(0) {
                args.push(r.v()?);
            }
            Cmd::Appel { cible, args }
        }
        0x07 => Cmd::Retour,
        0x08 => Cmd::TexteInstant(r.s8()?),
        0x09 => Cmd::BoutonMenu(r.s8()?, r.s8()?),
        0x0a => Cmd::Regle1af8(r.v()?),
        0x0b => Cmd::SautLu(r.v()?),
        0x0c => Cmd::SceneVue(r.s16()?),
        0x0d => Cmd::FinRejeu(r.s8()?),
        0x0e => Cmd::SuiviB(r.s16()?),
        0x0f => Cmd::FinRejeuF(r.s8()?),
        0x10 => {
            let mode = r.s8()?;
            let v = if mode == 1 || mode == 2 { Some(r.v()?) } else { None };
            Cmd::Musique { mode, v }
        }
        0x11 => Cmd::Voix { n: r.s16()?, a: r.s8()?, b: r.s8()? },
        0x12 => Cmd::Son { n: r.s16()?, a: r.s8()? },
        0x13 => Cmd::Fond([r.v()?, r.v()?, r.v()?, r.v()?, r.v()?]),
        0x14 => {
            let mut v = [Val::Imm(0); 10];
            for x in v.iter_mut() {
                *x = r.v()?;
            }
            Cmd::Image(v)
        }
        0x15 => Cmd::Effet0b { a: r.s8()?, b: r.s16()?, c: r.s16()? },
        0x16 => Cmd::Attente { v: r.v()?, a: r.s8()? },
        0x17 => Cmd::Chrono { n: r.s16()?, v: r.v()? },
        0x18 => {
            let nb = r.s8()?;
            let genre = r.s8()?;
            let delai = r.v()?;
            let cible_delai = r.v()?;
            let partie = if genre == 3 { Some(r.s16()?) } else { None };
            let mut elements = Vec::new();
            for _ in 0..nb.max(0) {
                let g = r.s8()?;
                let cible = r.v()?;
                let mut e = ElementChoix {
                    genre: g,
                    cible,
                    x: None,
                    y: None,
                    texte: None,
                    rangee: None,
                    taille: None,
                };
                match g {
                    1 | 2 => {
                        e.x = Some(r.v()?);
                        e.y = Some(r.v()?);
                        e.texte = Some(r.chaine()?);
                    }
                    3 => {
                        e.x = Some(r.v()?);
                        e.y = Some(r.v()?);
                        e.rangee = Some(r.s8()?);
                    }
                    4 => {
                        e.x = Some(r.v()?);
                        e.y = Some(r.v()?);
                        e.taille = Some((r.v()?, r.v()?));
                    }
                    _ => {}
                }
                elements.push(e);
            }
            Cmd::Choix(Choix { nb, genre, delai, cible_delai, partie, elements })
        }
        0x19 => Cmd::Carte { v: r.v()?, n: r.s16()? },
        0x1a => {
            let k = r.s8()?;
            let (a, b) = match k {
                0x13 | 0x18 => (Some(r.s8()?), None),
                0x17 => (Some(r.s8()?), Some(r.s8()?)),
                _ => (None, None),
            };
            Cmd::Effet { k, a, b }
        }
        0x1b => Cmd::Perso {
            a: r.s8()?,
            b: r.s8()?,
            sprite: r.s16()?,
            planche: r.s16()?,
            visage: r.s8()?,
            f: r.s8()?,
            g: r.s8()?,
            h: r.s8()?,
        },
        0x1c => Cmd::FenetreTexte(r.s8()?),
        0x1d => Cmd::Panoramique([r.s16()?, r.s16()?, r.s16()?, r.s16()?, r.s16()?]),
        0x1e => Cmd::Effet15(r.s16()?),
        0x1f => Cmd::Video { v: r.v()?, a: r.s8()? },
        0x20 => {
            let k = r.s8()?;
            let v = if k == 0 {
                Some([r.v()?, r.v()?, r.v()?, r.v()?, r.v()?, r.v()?])
            } else {
                None
            };
            Cmd::Puce { k, v }
        }
        _ => return err(format!("opcode inconnu 0x{op:02x}")),
    })
}

/// Champs de l'en-tête rangés aux décalages 0x10..0x74 de la structure du
/// script (FUN_004101e0). Voir la fiche moteur pour le sens de chacun.
#[derive(Clone, Debug, Default)]
pub struct Entete {
    pub champs: [i32; 26],
    pub etiquettes: Vec<(i32, i32)>,
    pub table64: Vec<i32>,
    pub init_g: Vec<i32>,
    pub init_s: Vec<i32>,
    pub parties: Vec<(i32, i32, i16, i16)>,
    pub puces: Vec<(i32, i16, i16)>,
    pub anims: Vec<[i32; 9]>,
    pub videos: Vec<String>,
    pub midi: Vec<String>,
    pub debut_code: usize,
    pub fin_code: usize,
}

impl Entete {
    /// Champ de l'en-tête par son décalage dans la structure (0x10..0x74).
    pub fn champ(&self, off: usize) -> i32 {
        self.champs[(off - 0x10) / 4]
    }
    pub fn nb_etiquettes(&self) -> usize {
        self.champ(0x10) as usize
    }
    pub fn nb_g(&self) -> usize {
        self.champ(0x14) as usize
    }
    pub fn nb_s(&self) -> usize {
        self.champ(0x18) as usize
    }
    pub fn img_parties(&self) -> i32 {
        self.champ(0x30)
    }
    pub fn img_puces(&self) -> i32 {
        self.champ(0x34)
    }
    pub fn img_anims(&self) -> i32 {
        self.champ(0x38)
    }
    pub fn galerie_debut(&self) -> i32 {
        self.champ(0x5c)
    }
    pub fn nb_galerie(&self) -> i32 {
        self.champ(0x60)
    }
    pub fn nb_table64(&self) -> i32 {
        self.champ(0x64)
    }
    /// Plages de fonds à variantes (FUN_00412b20) : (début, nombre).
    pub fn plages_variantes(&self) -> [(i32, i32); 2] {
        [(self.champ(0x4c), self.champ(0x54)), (self.champ(0x50), self.champ(0x58))]
    }
}

/// Script chargé : octets décodés (xor 0xFF annulé) et en-tête.
pub struct Script {
    pub octets: Vec<u8>,
    pub entete: Entete,
}

fn i32_at(b: &[u8], p: usize) -> Result<i32, Erreur> {
    b.get(p..p + 4)
        .map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| Erreur("en-tête tronqué".into()))
}

fn u16_at(b: &[u8], p: usize) -> Result<u16, Erreur> {
    b.get(p..p + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| Erreur("en-tête tronqué".into()))
}

fn i16_at(b: &[u8], p: usize) -> Result<i16, Erreur> {
    Ok(u16_at(b, p)? as i16)
}

impl Script {
    /// Accepte le fichier d'origine (chaque octet inversé, FUN_00415b00) ou
    /// une copie déjà décodée ; reconnaît la signature 0x49 / 0x90.
    pub fn charger(mut octets: Vec<u8>) -> Result<Script, Erreur> {
        const SIG: [u8; 4] = [0x49, 0x00, 0x90, 0x00];
        if octets.get(..4) != Some(&SIG) {
            for b in octets.iter_mut() {
                *b = !*b;
            }
        }
        if octets.get(..4) != Some(&SIG) {
            return err("signature 0x49/0x90 absente : ce n'est pas p_girl.scr");
        }
        let entete = lire_entete(&octets)?;
        Ok(Script { octets, entete })
    }

    /// Décode l'élément qui commence au décalage absolu `p`, en suivant la
    /// boucle de l'interpréteur (FUN_00411030). Rend l'élément et sa fin.
    pub fn element_a(&self, p: usize) -> (Elem, usize) {
        let b = &self.octets;
        let fin = self.entete.fin_code;
        let c = b[p];
        let t = mbbtype(c);
        if t == -1 {
            return (Elem::Ignore(c), p + 1);
        }
        if t == 0 && c == b'#' {
            let op = b.get(p + 1).copied().unwrap_or(0);
            let mut r = Lecteur { b: &b[..fin], p: p + 2 };
            return match lire_commande(&mut r, op) {
                Ok(cmd) => (Elem::Cmd(cmd), r.p),
                Err(_) => (Elem::Erreur(op), p + 2),
            };
        }
        // Texte : suite de caractères jusqu'à un 00 (consommé), une commande
        // ou un octet ignoré.
        let mut q = p;
        let mut texte = Vec::new();
        loop {
            let c = b[q];
            let t = mbbtype(c);
            if t == -1 || (t == 0 && c == b'#') {
                return (Elem::Texte { octets: texte, nul: false }, q);
            }
            let n = if t == 1 || c == b'$' { 2 } else { 1 };
            let n = n.min(fin - q);
            texte.extend_from_slice(&b[q..q + n]);
            q += n;
            if q >= fin {
                return (Elem::Texte { octets: texte, nul: false }, q);
            }
            if b[q] == 0 {
                return (Elem::Texte { octets: texte, nul: true }, q + 1);
            }
        }
    }

    /// Parcours linéaire du code entier.
    pub fn parcourir(&self) -> Vec<Element> {
        let mut v = Vec::new();
        let mut p = self.entete.debut_code;
        while p < self.entete.fin_code {
            let (e, q) = self.element_a(p);
            v.push(Element { debut: p, fin: q, elem: e });
            p = q;
        }
        v
    }
}

#[derive(Clone, Debug)]
pub enum Elem {
    Cmd(Cmd),
    Texte { octets: Vec<u8>, nul: bool },
    Ignore(u8),
    Erreur(u8),
}

#[derive(Clone, Debug)]
pub struct Element {
    /// Décalage absolu dans le fichier.
    pub debut: usize,
    pub fin: usize,
    pub elem: Elem,
}

impl Element {
    /// Ligne canonique (décalage relatif au début du code), même format que
    /// `outils/pg_canon.py`.
    pub fn canon(&self, debut_code: usize) -> String {
        let off = self.debut - debut_code;
        match &self.elem {
            Elem::Cmd(c) => {
                let a = c.canon();
                if a.is_empty() {
                    format!("{off:06x} C {:02x}", c.op())
                } else {
                    format!("{off:06x} C {:02x} {a}", c.op())
                }
            }
            Elem::Texte { octets, nul } => {
                format!("{off:06x} T {} {}", hex(octets), *nul as u8)
            }
            Elem::Ignore(c) => format!("{off:06x} I {c:02x}"),
            Elem::Erreur(op) => format!("{off:06x} E {op:02x}"),
        }
    }
}

/// Classement d'un octet comme `_mbbtype(c, 0)` sous la page 932
/// (FUN_0042a9cf) : -1 ignoré, 0 caractère simple, 1 octet de tête.
pub fn mbbtype(c: u8) -> i8 {
    match c {
        0x81..=0x9F | 0xE0..=0xFC => 1,
        0x20..=0x7E | 0xA1..=0xDF => 0,
        _ => -1,
    }
}

fn lire_entete(b: &[u8]) -> Result<Entete, Erreur> {
    let mut h = Entete::default();
    let mut p = 4;
    for i in 0..26 {
        h.champs[i] = i32_at(b, p)?;
        p += 4;
    }
    let n_etiq = h.nb_etiquettes();
    for i in 0..n_etiq {
        h.etiquettes.push((i32_at(b, p + 8 * i)?, i32_at(b, p + 8 * i + 4)?));
    }
    p += 8 * n_etiq;
    let n64 = h.champ(0x64).max(0) as usize;
    for i in 0..n64 {
        h.table64.push(i32_at(b, p + 4 * i)?);
    }
    p += 4 * n64;
    for i in 0..h.nb_g() {
        h.init_g.push(i32_at(b, p + 4 * i)?);
    }
    p += 4 * h.nb_g();
    for i in 0..h.nb_s() {
        h.init_s.push(i32_at(b, p + 4 * i)?);
    }
    p += 4 * h.nb_s();
    for i in 0..h.champ(0x1c).max(0) as usize {
        let d = p + 12 * i;
        h.parties.push((i32_at(b, d)?, i32_at(b, d + 4)?, i16_at(b, d + 8)?, i16_at(b, d + 10)?));
    }
    p += 12 * h.champ(0x1c).max(0) as usize;
    for i in 0..h.champ(0x20).max(0) as usize {
        let d = p + 8 * i;
        h.puces.push((i32_at(b, d)?, i16_at(b, d + 4)?, i16_at(b, d + 6)?));
    }
    p += 8 * h.champ(0x20).max(0) as usize;
    for i in 0..h.champ(0x24).max(0) as usize {
        let d = p + 20 * i;
        let mut a = [0i32; 9];
        a[0] = i32_at(b, d)?;
        for k in 0..8 {
            a[k + 1] = i16_at(b, d + 4 + 2 * k)? as i32;
        }
        h.anims.push(a);
    }
    p += 20 * h.champ(0x24).max(0) as usize;
    for (n, liste) in [(h.champ(0x28), 0), (h.champ(0x2c), 1)] {
        if n > 0 {
            let lg = u16_at(b, p)? as usize;
            let d = p + 2;
            let mut noms = Vec::new();
            for i in 0..n as usize {
                let o = u16_at(b, d + 2 * i)? as usize;
                let s = &b[d + o..];
                let fin = s.iter().position(|&c| c == 0).unwrap_or(s.len());
                noms.push(String::from_utf8_lossy(&s[..fin]).into_owned());
            }
            if liste == 0 {
                h.videos = noms;
            } else {
                h.midi = noms;
            }
            p += 2 + lg;
        }
    }
    let drapeau = i32_at(b, p)?;
    p += 4;
    if drapeau != 0 {
        // Jamais vu dans PRIME GIRL ; forme lue dans le chargeur.
        let n = u16_at(b, p)? as usize;
        p += 2 + n;
        if n_etiq > 0 {
            let k = i32_at(b, p)?.max(0) as usize;
            p += 4 + k * n_etiq;
        }
    }
    let taille = i32_at(b, p)?.max(0) as usize;
    p += 4;
    h.debut_code = p;
    h.fin_code = (p + taille).min(b.len());
    Ok(h)
}
