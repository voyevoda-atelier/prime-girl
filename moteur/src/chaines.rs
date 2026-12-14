//! Chaînes affichées par l'exécutable (hors script) : libellés des
//! emplacements de sauvegarde, confirmations.
//!
//! En japonais, elles sont lues dans le `P_GIRL.EXE` 1.01 du joueur, aux
//! adresses de `TABLE_DATES`, `TABLE_CRENEAUX` et `CHAINES_EXE` ci-dessous
//! (docs/file-formats.md, section 5). Une traduction les remplace par la
//! table `chaines.tsv` livrée avec le correctif : une ligne `identifiant<TAB>texte`, en UTF-8,
//! `\n`, `\t` et `\\` échappés ; produite par `outils/pg_correctif.py`.
//!
//! Gabarits (voir docs/translation-patch.md, section 6) : `exe.format.emplacement` reçoit
//! le jour du jeu, le créneau, puis la date et l'heure réelles ; les espaces
//! finales des dates sont voulues. Une confirmation de chargement ou
//! d'écrasement est `exe.format.numero` appliqué au numéro et à la phrase
//! (en japonais : un entier `%2d` suivi d'une chaîne `%s`) ; si ce gabarit
//! est vide (anglais), la
//! phrase reçoit elle-même le numéro (`%d`).

use std::collections::HashMap;
use std::path::Path;

/// Adresses dans l'exécutable 1.01 (tables de pointeurs ou chaînes).
const TABLE_DATES: u32 = 0x438e38;
const TABLE_CRENEAUX: u32 = 0x438ea8;
const CHAINES_EXE: &[(&str, u32)] = &[
    ("exe.format.emplacement", 0x4391c0),
    ("exe.format.numero", 0x439944),
    ("exe.confirmer.quitter", 0x4394e4),
    ("exe.titre.quitter", 0x43950c),
    ("exe.confirmer.charger", 0x439578),
    ("exe.titre.charger", 0x439938),
    ("exe.confirmer.ecraser", 0x4395a0),
    ("exe.titre.sauvegarder", 0x439950),
    ("exe.erreur.fichier-sauvegarde", 0x439518),
    ("exe.erreur.ecriture", 0x4395c8),
    ("exe.erreur.sauvegarde-inutilisable", 0x4396f0),
    ("exe.titre.message", 0x4399a0),
];

/// Identifiant de la date du jour `k` du jeu (0 = 24 décembre).
pub fn id_date(k: i32) -> String {
    if k < 8 { format!("exe.date.12{:02}", 24 + k) } else { format!("exe.date.01{:02}", k - 7) }
}

#[derive(Default)]
pub struct Chaines {
    t: HashMap<String, String>,
}

impl Chaines {
    /// Chaînes japonaises de l'exécutable du joueur.
    pub fn depuis_exe(exe: &Path) -> Result<Chaines, String> {
        let e = crate::exe::ChainesExe::lire(exe)?;
        let sjis = |b: Vec<u8>| encoding_rs::SHIFT_JIS.decode(&b).0.into_owned();
        let mut t = HashMap::new();
        for k in 0..28 {
            if let Some(b) = e.pointee(TABLE_DATES, k) {
                t.insert(id_date(k as i32), sjis(b));
            }
        }
        for k in 1..9 {
            if let Some(b) = e.pointee(TABLE_CRENEAUX, k) {
                t.insert(format!("exe.creneau.{k}"), sjis(b));
            }
        }
        for (id, va) in CHAINES_EXE {
            if let Some(b) = e.chaine(*va) {
                t.insert(id.to_string(), sjis(b));
            }
        }
        Ok(Chaines { t })
    }

    /// Ajoute (ou remplace par) les chaînes d'une table `chaines.tsv`.
    pub fn completer(&mut self, tsv: &Path) -> Result<usize, String> {
        let texte = std::fs::read_to_string(tsv).map_err(|e| format!("{} : {e}", tsv.display()))?;
        let mut n = 0;
        for l in texte.lines() {
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            let Some((id, v)) = l.split_once('\t') else { continue };
            self.t.insert(id.to_string(), desechapper(v));
            n += 1;
        }
        Ok(n)
    }

    pub fn get(&self, id: &str) -> &str {
        self.t.get(id).map(|s| s.as_str()).or_else(|| defaut_moteur(id)).unwrap_or("")
    }

    /// Libellé d'un emplacement de sauvegarde (FUN_00405490).
    pub fn libelle(&self, jour: i32, creneau: i32, d: &DateHeure) -> String {
        let jour = self.get(&id_date(jour)).to_string();
        let creneau = if (1..=8).contains(&creneau) { self.get(&format!("exe.creneau.{creneau}")).to_string() } else { String::new() };
        let mut f = self.get("exe.format.emplacement");
        if f.is_empty() {
            f = "%s%s  %4d/%2d/%2d  %2d:%.2d:%.2d";
        }
        printf(f, &[Arg::S(jour), Arg::S(creneau), Arg::D(d.an), Arg::D(d.mois), Arg::D(d.jour), Arg::D(d.heure), Arg::D(d.minute), Arg::D(d.seconde)])
    }

    /// Phrase de confirmation pour l'emplacement `n` (1 à 16).
    pub fn confirmation(&self, id: &str, n: i32) -> String {
        let phrase = self.get(id);
        let numero = self.get("exe.format.numero");
        if numero.is_empty() {
            printf(phrase, &[Arg::D(n)])
        } else {
            printf(numero, &[Arg::D(n), Arg::S(phrase.to_string())])
        }
    }
}

/// Chaînes propres au moteur réécrit (absentes de l'exécutable), en anglais,
/// prises quand la table du correctif ne les donne pas (`chaines.tsv`
/// ancien, ou jeu en japonais : aucun texte japonais n'est écrit dans le
/// moteur). `outils/pg_correctif.py` les recopie dans la table livrée.
pub const CHAINES_MOTEUR: &[(&str, &str)] = &[
    ("moteur.titre.titre", "Confirm Return to Title"),
    ("moteur.confirmer.titre", "You are about to return to the title screen.\nAre you sure?"),
];

fn defaut_moteur(id: &str) -> Option<&'static str> {
    CHAINES_MOTEUR.iter().find(|(k, _)| *k == id).map(|(_, v)| *v)
}

fn desechapper(v: &str) -> String {
    let mut r = String::new();
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => r.push('\n'),
                Some('t') => r.push('\t'),
                Some(o) => r.push(o),
                None => r.push('\\'),
            }
        } else {
            r.push(c);
        }
    }
    r
}

/// Date et heure locales (fournies par la plateforme).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateHeure {
    pub an: i32,
    pub mois: i32,
    pub jour: i32,
    pub heure: i32,
    pub minute: i32,
    pub seconde: i32,
}

impl DateHeure {
    /// Heure UTC du système (repli quand la plateforme ne donne pas l'heure
    /// locale).
    pub fn utc() -> DateHeure {
        let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        DateHeure::depuis_unix(s)
    }

    pub fn depuis_unix(s: i64) -> DateHeure {
        let jours = s.div_euclid(86_400);
        let r = s.rem_euclid(86_400);
        // Algorithme « civil_from_days » (H. Hinnant, domaine public).
        let z = jours + 719_468;
        let ere = z.div_euclid(146_097);
        let doe = z - ere * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let jour = doy - (153 * mp + 2) / 5 + 1;
        let mois = if mp < 10 { mp + 3 } else { mp - 9 };
        let an = yoe + ere * 400 + (mois <= 2) as i64;
        DateHeure {
            an: an as i32,
            mois: mois as i32,
            jour: jour as i32,
            heure: (r / 3600) as i32,
            minute: (r / 60 % 60) as i32,
            seconde: (r % 60) as i32,
        }
    }
}

pub enum Arg {
    S(String),
    D(i32),
}

/// `wsprintfA` réduit : `%s`, `%d` avec largeur et précision (`%2d`,
/// `%.2d`, `%4d`), `%%`.
pub fn printf(f: &str, args: &[Arg]) -> String {
    let mut r = String::new();
    let mut it = f.chars().peekable();
    let mut k = 0;
    while let Some(c) = it.next() {
        if c != '%' {
            r.push(c);
            continue;
        }
        let mut largeur = 0usize;
        let mut precision = 0usize;
        let mut zero = false;
        if it.peek() == Some(&'0') {
            zero = true;
        }
        while let Some(d) = it.peek().and_then(|c| c.to_digit(10)) {
            largeur = largeur * 10 + d as usize;
            it.next();
        }
        if it.peek() == Some(&'.') {
            it.next();
            while let Some(d) = it.peek().and_then(|c| c.to_digit(10)) {
                precision = precision * 10 + d as usize;
                it.next();
            }
        }
        match it.next() {
            Some('%') => r.push('%'),
            Some('s') => {
                if let Some(Arg::S(s)) = args.get(k) {
                    r.push_str(s);
                }
                k += 1;
            }
            Some('d') => {
                if let Some(Arg::D(n)) = args.get(k) {
                    let mut s = format!("{:0p$}", n.abs(), p = precision);
                    if *n < 0 {
                        s.insert(0, '-');
                    }
                    let pad = if zero { '0' } else { ' ' };
                    while s.chars().count() < largeur {
                        s.insert(0, pad);
                    }
                    r.push_str(&s);
                }
                k += 1;
            }
            Some(o) => {
                r.push('%');
                r.push(o);
            }
            None => r.push('%'),
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gabarits() {
        let d = DateHeure { an: 2026, mois: 12, jour: 3, heure: 9, minute: 5, seconde: 7 };
        let f = "%s%s  %4d/%2d/%2d  %2d:%.2d:%.2d";
        let s = printf(f, &[Arg::S("Dec 24 (SUNDAY) ".into()), Arg::S("NIGHT1".into()), Arg::D(d.an), Arg::D(d.mois), Arg::D(d.jour), Arg::D(d.heure), Arg::D(d.minute), Arg::D(d.seconde)]);
        assert_eq!(s, "Dec 24 (SUNDAY) NIGHT1  2026/12/ 3   9:05:07");
        assert_eq!(printf("No. %2d.", &[Arg::D(3)]), "No.  3.");
        assert_eq!(desechapper("a\\nb\\\\c"), "a\nb\\c");
        assert_eq!(id_date(0), "exe.date.1224");
        assert_eq!(id_date(8), "exe.date.0101");
        assert_eq!(DateHeure::depuis_unix(0), DateHeure { an: 1970, mois: 1, jour: 1, heure: 0, minute: 0, seconde: 0 });
        assert_eq!(DateHeure::depuis_unix(1_800_000_000).an, 2027);
    }
}
