//! Coupure des lignes par mots, pour un script traduit en alphabet latin.
//!
//! L'exécutable d'origine ne coupe jamais une ligne : seul l'octet 00 passe
//! à la ligne (FUN_00411670) et le curseur avance sans être comparé à un
//! bord (FUN_004031e0). Les lignes japonaises du script finissent au plus à
//! x = 587 (21 caractères pleine chasse depuis x = 125) ; les boutons LOG
//! et SKIP sont dessinés à partir de x = 608. Le moteur réécrit coupe donc
//! par mots toute ligne qui dépasserait 587 : avec un script préparé par
//! `outils/pg_texte.py reinjecter --couper 40` et une avance fixe de
//! 11 pixels, cela n'arrive jamais ; avec une police proportionnelle, c'est
//! ce qui met le texte en page.
//!
//! Règles : on coupe seulement sur une espace hors d'un mot-clé `<…>` (un
//! mot-clé n'est jamais coupé), l'espace de la coupure n'est pas dessinée,
//! `<` et `>` n'avancent pas le curseur (comme dans l'original).

use crate::script::mbbtype;

/// Bord droit du texte : fin des plus longues lignes japonaises (125 + 462,
/// la largeur 462 étant rangée en `+0x30` de l'état du texte).
pub const BORD_DROIT: i32 = 587;

/// Découpe `octets` (une ligne du script, sans l'octet 00) en éléments :
/// (début, fin, est une espace de coupure possible).
fn mots(octets: &[u8]) -> Vec<(usize, usize)> {
    let mut res = Vec::new();
    let (mut i, mut debut, mut dans_mot_cle) = (0, 0, false);
    while i < octets.len() {
        let c = octets[i];
        let n = if mbbtype(c) == 1 && i + 1 < octets.len() { 2 } else { 1 };
        if n == 1 {
            match c {
                b'<' => dans_mot_cle = true,
                b'>' => dans_mot_cle = false,
                b' ' if !dans_mot_cle => {
                    res.push((debut, i));
                    debut = i + 1;
                }
                _ => {}
            }
        }
        i += n;
    }
    res.push((debut, octets.len()));
    res
}

/// Largeur d'un morceau de ligne. `avance(octets_du_caractère)` rend
/// l'avance d'un caractère ; `<`, `>` valent 0.
pub fn largeur(octets: &[u8], avance: &dyn Fn(&[u8]) -> i32) -> i32 {
    let (mut i, mut l) = (0, 0);
    while i < octets.len() {
        let c = octets[i];
        let n = if mbbtype(c) == 1 && i + 1 < octets.len() { 2 } else { 1 };
        if !(n == 1 && (c == b'<' || c == b'>')) {
            l += avance(&octets[i..i + n]);
        }
        i += n;
    }
    l
}

/// Positions (indices d'octet) des espaces où passer à la ligne pour que le
/// texte, commencé en `x0`, tienne avant `bord` ; les lignes suivantes
/// commencent en `x_suite`. Un mot plus large que la ligne entière reste
/// seul sur sa ligne et dépasse.
pub fn coupures(octets: &[u8], x0: i32, x_suite: i32, bord: i32, avance: &dyn Fn(&[u8]) -> i32) -> Vec<usize> {
    let ms = mots(octets);
    let espace = avance(b" ");
    let mut res = Vec::new();
    let mut x = x0;
    let mut debut_ligne = true;
    for (k, &(a, b)) in ms.iter().enumerate() {
        let l = largeur(&octets[a..b], avance);
        if k == 0 {
            x += l;
            debut_ligne = l == 0;
            continue;
        }
        if l == 0 {
            // Espaces de suite : jamais de coupure devant un mot vide, sinon
            // la ligne suivante commencerait par une espace. L'espace en trop
            // reste en fin de ligne (invisible).
            x += espace;
            continue;
        }
        if !debut_ligne && x + espace + l > bord {
            res.push(a - 1);
            x = x_suite + l;
        } else {
            x += espace + l;
        }
        debut_ligne = false;
    }
    res
}

/// Nombre de lignes affichées par une ligne du script après coupure, et
/// abscisse de fin de la plus large.
pub fn lignes(octets: &[u8], x0: i32, x_suite: i32, bord: i32, avance: &dyn Fn(&[u8]) -> i32) -> (usize, i32) {
    let c = coupures(octets, x0, x_suite, bord, avance);
    let mut bornes = vec![0];
    for &p in &c {
        bornes.push(p);
        bornes.push(p + 1);
    }
    bornes.push(octets.len());
    let mut x_max = 0;
    for (k, w) in bornes.chunks(2).enumerate() {
        let x = if k == 0 { x0 } else { x_suite };
        x_max = x_max.max(x + largeur(&octets[w[0]..w[1]], avance));
    }
    (c.len() + 1, x_max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixe(_: &[u8]) -> i32 {
        10
    }

    #[test]
    fn rien_a_couper() {
        assert!(coupures(b"Hello there", 0, 0, 200, &fixe).is_empty());
    }

    #[test]
    fn coupe_sur_l_espace() {
        // 10 px par caractère, bord à 70 : « aaaa bbbb cc » -> « aaaa » / « bbbb cc ».
        let t = b"aaaa bbbb cc";
        assert_eq!(coupures(t, 0, 0, 70, &fixe), vec![4]);
        assert_eq!(lignes(t, 0, 0, 70, &fixe), (2, 70));
    }

    #[test]
    fn mot_cle_jamais_coupe() {
        // Les chevrons ne comptent pas ; l'espace dans le mot-clé n'est pas
        // une coupure.
        let t = b"go <to the shop> now";
        let c = coupures(t, 0, 0, 100, &fixe);
        assert_eq!(c, vec![2, 16]);
        for p in c {
            assert_eq!(t[p], b' ');
        }
    }

    #[test]
    fn mot_trop_long_reste_seul() {
        let t = b"a bbbbbbbbbbbb c";
        assert_eq!(coupures(t, 0, 0, 50, &fixe), vec![1, 14]);
    }

    #[test]
    fn deux_espaces_jamais_en_debut_de_ligne() {
        // « aaaa  bbbb » au bord 75 : la coupure tombe sur la seconde espace,
        // la ligne suivante commence par « bbbb ».
        let t = b"aaaa  bbbb";
        let c = coupures(t, 0, 0, 75, &fixe);
        assert_eq!(c, vec![5]);
        assert_eq!(t[c[0] + 1], b'b');
    }

    #[test]
    fn suite_en_retrait() {
        // Première ligne depuis 102, suivantes depuis 125 (FUN_00411670).
        let t = b"aaaa bbbb";
        assert_eq!(coupures(t, 102, 125, 190, &fixe), vec![4]);
        assert_eq!(lignes(t, 102, 125, 190, &fixe).1, 165);
    }
}
