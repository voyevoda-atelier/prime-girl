//! Sémantique de l'interpréteur sur de petits scripts fabriqués ici (aucun
//! fichier du jeu) : conditions, calculs, pile d'appels, choix selon r[0],
//! remise à zéro. Le dossier de jeu factice est écrit dans le répertoire
//! temporaire ; une police japonaise du système est nécessaire (sinon le
//! test est sauté avec un message).

use std::path::PathBuf;

use prime_girl::jeu::{AudioMuet, Entree, Jeu, Reglages};
use prime_girl::police::Police;

const G: u32 = 0x1000_0000;
const R: u32 = 0x4000_0000;
const OP: u32 = 0x0800_0000;

/// Assembleur minimal : octets du code et décalages des étiquettes.
#[derive(Default)]
struct Code {
    b: Vec<u8>,
    etiquettes: Vec<i32>,
}

impl Code {
    fn v(&mut self, w: u32) -> &mut Self {
        self.b.extend_from_slice(&w.to_le_bytes());
        self
    }
    fn s8(&mut self, x: i8) -> &mut Self {
        self.b.push(x as u8);
        self
    }
    fn s16(&mut self, x: i16) -> &mut Self {
        self.b.extend_from_slice(&x.to_le_bytes());
        self
    }
    fn op(&mut self, o: u8) -> &mut Self {
        self.b.extend_from_slice(&[b'#', o]);
        self
    }
    /// Pose l'étiquette n ici (les étiquettes sont posées dans l'ordre).
    fn etiquette(&mut self) -> i32 {
        self.etiquettes.push(self.b.len() as i32);
        self.etiquettes.len() as i32 - 1
    }
    /// var = a op b (op 0x05, k = 0).
    fn calcul(&mut self, var: u32, a: u32, op: u32, b: u32) -> &mut Self {
        self.op(0x05).s8(0).v(var).v(a).v(OP | op).v(b)
    }
    /// var = v (op 0x05, k = 3).
    fn affecter(&mut self, var: u32, v: u32) -> &mut Self {
        self.op(0x05).s8(3).v(var).v(v)
    }
    /// Saut à `cible` si la condition est fausse (mode 0).
    fn sauf_si(&mut self, cible: u32, a: u32, op: u32, b: u32) -> &mut Self {
        self.op(0x04).v(cible).s16(1).v(0).v(a).v(OP | op).v(b)
    }
    fn aller(&mut self, cible: u32) -> &mut Self {
        self.op(0x02).v(cible)
    }
    fn appel(&mut self, cible: i16) -> &mut Self {
        self.op(0x06).s16(cible).s8(0)
    }
    fn retour(&mut self) -> &mut Self {
        self.op(0x07)
    }
    /// Choix de type 4 (rectangles), sans délai.
    fn choix_rect(&mut self, cibles: &[u32]) -> &mut Self {
        self.op(0x18).s8(cibles.len() as i8).s8(4).v(0).v(u32::MAX);
        for (i, &c) in cibles.iter().enumerate() {
            self.s8(4).v(c).v(10 + 100 * i as u32).v(10).v(50).v(20);
        }
        self
    }
    fn reinit(&mut self) -> &mut Self {
        self.op(0x00)
    }
}

/// Écrit un dossier de jeu factice et ouvre le moteur dessus. Les
/// étiquettes non posées pointent au début du code.
fn jeu(code: &Code, nb_etiquettes: usize, nom: &str) -> Option<Jeu> {
    let police = match Police::trouver(None, 22.0) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("test sauté : {e}");
            return None;
        }
    };
    Some(jeu_avec(code, nb_etiquettes, nom, police))
}

/// Comme `jeu`, avec la police des répliques donnée.
fn jeu_avec(code: &Code, nb_etiquettes: usize, nom: &str, police: Police) -> Jeu {
    let dir: PathBuf = std::env::temp_dir().join(format!("prime-girl-test-{nom}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = vec![0x49, 0x00, 0x90, 0x00];
    let mut champs = [0i32; 26];
    champs[0] = nb_etiquettes as i32; // 0x10
    champs[1] = 40; // 0x14 : nombre de g
    champs[2] = 4; // 0x18 : nombre de s
    for c in champs {
        s.extend_from_slice(&c.to_le_bytes());
    }
    for i in 0..nb_etiquettes {
        let o = code.etiquettes.get(i).copied().unwrap_or(0);
        s.extend_from_slice(&o.to_le_bytes());
        s.extend_from_slice(&1i32.to_le_bytes());
    }
    s.extend(std::iter::repeat_n(0u8, 4 * 44)); // g puis s initiaux
    s.extend_from_slice(&0i32.to_le_bytes()); // pas de bloc optionnel
    s.extend_from_slice(&(code.b.len() as i32).to_le_bytes());
    s.extend_from_slice(&code.b);
    std::fs::write(dir.join("p_girl.scr"), s).unwrap();
    for a in ["p_girl.dat", "p_girl.se", "p_girl.vc"] {
        std::fs::write(dir.join(a), 4u32.to_le_bytes()).unwrap();
    }
    let reglages = Reglages { auto: true, ..Reglages::default() };
    let j = Jeu::ouvrir(&dir, police, reglages).expect("ouverture du jeu factice");
    // Le script est en mémoire et les archives restent ouvertes : le
    // dossier temporaire peut partir tout de suite.
    let _ = std::fs::remove_dir_all(&dir);
    j
}

fn jouer(j: &mut Jeu) {
    let mut a = AudioMuet::default();
    for t in 0..1000u32 {
        if j.fini {
            break;
        }
        j.avancer(t * 16, &Entree::default(), &mut a);
    }
    assert!(j.fini, "le script factice ne s'est pas terminé");
}

#[test]
fn calculs_et_conditions() {
    let mut c2 = Code::default();
    // sauf_si saute quand la condition est FAUSSE ; la cible 0 est
    // l'étiquette posée après les deux tests.
    c2.affecter(G, 7)
        .calcul(G + 1, G, 2, 6)
        .calcul(G + 2, G + 1, 3, 5)
        .calcul(G + 3, 5, 1, G + 1)
        .calcul(G + 4, 0, 8, 0)
        .calcul(G + 5, 12, 5, 10)
        .calcul(G + 6, 12, 7, 10)
        .calcul(G + 7, 3, 4, 9)
        .sauf_si(0, G, 13, 7)
        .affecter(G + 10, 1)
        .sauf_si(0, G, 9, 100)
        .affecter(G + 11, 1);
    c2.etiquette();
    c2.affecter(G + 12, 1);
    let Some(mut j) = jeu(&c2, 1, "calculs") else { return };
    jouer(&mut j);
    let g = j.variables_g();
    assert_eq!(&g[0..8], &[7, 42, 8, -37, -1, 8, 6, 9]);
    assert_eq!(g[10], 1, "condition vraie : pas de saut");
    assert_eq!(g[11], 0, "condition fausse : saut par-dessus");
    assert_eq!(g[12], 1);
}

#[test]
fn appels_et_retours() {
    // L0 : sous-programme qui incrémente g0 ; programme : appel ×2, puis fin.
    let mut c = Code::default();
    c.appel(0).appel(0).affecter(G + 1, G).aller(1);
    c.etiquette(); // L0
    c.calcul(G, G, 0, 1).retour();
    c.etiquette(); // L1 : fin
    c.affecter(G + 2, 1);
    let Some(mut j) = jeu(&c, 2, "appels") else { return };
    jouer(&mut j);
    let g = j.variables_g();
    assert_eq!(g[0], 2);
    assert_eq!(g[1], 2, "retour juste après l'appel");
    assert_eq!(g[2], 1);
    assert_eq!(j.profondeur(), 0);
}

#[test]
fn choix_selon_r0() {
    // r[0] = 0 : le clic saute à l'étiquette de l'élément (L0 ou L1).
    let mut c = Code::default();
    c.choix_rect(&[0, 1]).affecter(G + 9, 1).aller(2);
    c.etiquette(); // L0
    c.affecter(G, 10).aller(2);
    c.etiquette(); // L1
    c.affecter(G, 11).aller(2);
    c.etiquette(); // L2
    c.affecter(G + 1, 1);
    let Some(mut j) = jeu(&c, 3, "choix0") else { return };
    jouer(&mut j);
    assert_eq!(j.variables_g()[0], 10, "mode 0 : saut à la cible du 1er élément");
    assert_eq!(j.variables_g()[9], 0, "mode 0 : la suite du choix n'est pas exécutée");
    assert_eq!(j.registres()[5], 0);

    // r[0] = 1 : r[5] = cible + 1, pas de saut, l'exécution continue.
    let mut c = Code::default();
    c.affecter(R, 1).choix_rect(&[4, 7]).affecter(G + 9, 1).aller(1);
    c.etiquette(); // L0 (jamais atteinte)
    c.affecter(G, 99);
    c.etiquette(); // L1
    c.affecter(G + 1, 1);
    let Some(mut j) = jeu(&c, 2, "choix1") else { return };
    j.politique = Some(Box::new(|_, _| 1));
    jouer(&mut j);
    assert_eq!(j.registres()[5], 8, "mode 1 : r[5] = cible du 2e élément + 1");
    assert_eq!(j.variables_g()[9], 1, "mode 1 : pas de saut");
    assert_eq!(j.variables_g()[0], 0);
}

#[test]
fn reinit_remet_r0_et_la_pile() {
    let mut c = Code::default();
    c.affecter(R, 5).affecter(G, 3).appel(0);
    c.etiquette(); // L0 : appelé, ne revient pas
    c.reinit().affecter(G + 1, R);
    let Some(mut j) = jeu(&c, 1, "reinit") else { return };
    jouer(&mut j);
    assert_eq!(j.registres()[0], 0, "reinit_partie remet r[0] à 0 (FUN_00412600)");
    assert_eq!(j.profondeur(), 0, "reinit_partie vide la pile");
    assert_eq!(j.variables_g()[0], 0, "g revient aux valeurs initiales");
    assert_eq!(j.variables_g()[1], 0);
}

#[test]
fn rang_de_completion() {
    use prime_girl::jeu::{pourcentage_images, rang_completion};
    // FUN_00405390 : seuils 25, 51, 71, 91 ; 5 exige 100 % et les 13 fins.
    assert_eq!(rang_completion(24, 13), 0);
    assert_eq!(rang_completion(25, 0), 1);
    assert_eq!(rang_completion(51, 0), 2);
    assert_eq!(rang_completion(71, 0), 3);
    assert_eq!(rang_completion(91, 0), 4);
    assert_eq!(rang_completion(100, 12), 4);
    assert_eq!(rang_completion(100, 13), 5);
    // FUN_00411970 : 1 % dès qu'une image est vue.
    let mut v = vec![0u8; 205];
    assert_eq!(pourcentage_images(&v), 0);
    v[0] = 1;
    assert_eq!(pourcentage_images(&v), 1);
    v.iter_mut().for_each(|x| *x = 1);
    assert_eq!(pourcentage_images(&v), 100);
}

/// Sortie sonore de test : la musique joue jusqu'à son arrêt ; volumes et
/// arrêts sont notés.
#[derive(Default)]
struct AudioNote {
    musique: bool,
    volumes: Vec<i32>,
    arrets: u32,
}

impl prime_girl::jeu::Audio for AudioNote {
    fn jouer(&mut self, _: prime_girl::jeu::Canal, _: &prime_girl::son::Pcm, _: bool) {}
    fn arreter(&mut self, _: prime_girl::jeu::Canal) {}
    fn en_cours(&self, _: prime_girl::jeu::Canal) -> bool {
        false
    }
    fn niveau_voix(&self, _: i32) -> i32 {
        -1
    }
    fn musique_jouer(&mut self, _: &[u8], _: bool) {
        self.musique = true;
    }
    fn musique_arreter(&mut self) {
        self.musique = false;
        self.arrets += 1;
    }
    fn musique_en_cours(&self) -> bool {
        self.musique
    }
    fn musique_volume(&mut self, cb: i32) {
        self.volumes.push(cb);
    }
}

#[test]
fn fondu_de_la_musique_bloque_le_script() {
    // musique mode 3 (fondu de sortie, FUN_00403b90 → état 3), puis g[0] = 1.
    let mut c = Code::default();
    c.op(0x10).s8(3).affecter(G, 1);
    let Some(mut j) = jeu(&c, 0, "fondu-musique") else { return };
    let mut a = AudioNote { musique: true, ..Default::default() };
    let mut images = 0;
    for t in 0..200u32 {
        j.avancer(t * 16, &Entree::default(), &mut a);
        if j.variables_g()[0] == 1 {
            images = t;
            break;
        }
    }
    // 1re image : la commande ; puis 23 pas de 16 ms (70 → −298, refusé
    // sous −9600 cB) ; le script reprend à l'image suivante.
    assert_eq!(images, 24, "durée du fondu en images");
    assert_eq!(a.arrets, 1);
    assert!(!a.musique);
    assert_eq!(a.volumes.first(), Some(&-1150), "70 − 16 = 54 → (54 − 100) × 25");
    assert_eq!(a.volumes.last(), Some(&-750), "volume réglé rétabli après l'arrêt");
    // Mode 0 : arrêt immédiat, sans attente.
    let mut c = Code::default();
    c.op(0x10).s8(0).affecter(G, 1);
    let Some(mut j) = jeu(&c, 0, "arret-musique") else { return };
    let mut a = AudioNote { musique: true, ..Default::default() };
    j.avancer(0, &Entree::default(), &mut a);
    j.avancer(16, &Entree::default(), &mut a);
    assert_eq!(j.variables_g()[0], 1);
    assert_eq!((a.arrets, a.volumes.len()), (1, 0));
}

#[test]
fn neige_et_attente_des_flocons() {
    // effet 0x17 a = 1, b = 0 : 118 flocons d'avance ; puis arrêt du
    // générateur (b = -1, a = 0 : les flocons restent) ; attente de type 0x17.
    let mut c = Code::default();
    c.op(0x1a).s8(0x17).s8(1).s8(0).affecter(G, 1);
    c.op(0x1a).s8(0x17).s8(0).s8(-1);
    c.op(0x1a).s8(0x13).s8(0x17).affecter(G + 1, 1);
    let Some(mut j) = jeu(&c, 0, "neige") else { return };
    let mut a = AudioMuet::default();
    j.avancer(0, &Entree::default(), &mut a);
    assert_eq!(j.flocons(), 118);
    assert_eq!(j.effet_durable, (0x17, 0));
    let mut fin = None;
    let mut sans_flocon = 0;
    for t in 1..2000u32 {
        j.avancer(t * 16, &Entree::default(), &mut a);
        if j.variables_g()[1] == 1 {
            fin = Some(t);
            break;
        }
        if j.flocons() == 0 {
            sans_flocon += 1;
        }
    }
    // Le dernier flocon part pendant la liste 1 ; l'attente (liste 0) le
    // constate à l'image suivante.
    assert_eq!(sans_flocon, 1);
    let fin = fin.expect("attente sans fin");
    assert_eq!(j.effet_durable, (0x17, -1), "argument b gardé pour les sauvegardes");
    // Durée de vie maximale d'un flocon : 3 × 3000 + 5000 ms.
    assert!(fin * 16 <= 14_000 + 32, "fin à {fin} images");
    assert_eq!(j.flocons(), 0);
}

/// Script traduit : un mot-clé en ASCII a un rectangle à sa vraie largeur
/// (l'original ne l'étendait que sur les caractères doubles) et le clic
/// dessus choisit l'élément ; une ligne trop large est coupée par mots.
#[test]
fn mot_cle_ascii_et_coupure_par_mots() {
    let mut c = Code::default();
    c.b.extend_from_slice(b"ab <cd ef> gh\0");
    // Choix par mots-clés : 1 élément de genre 0 vers L0, type 0, sans délai.
    c.op(0x18).s8(1).s8(0).v(0).v(u32::MAX).s8(0).v(0);
    c.aller(1);
    c.etiquette(); // L0
    c.affecter(G + 9, 1);
    c.etiquette(); // L1
    let Some(mut j) = jeu(&c, 2, "motcle") else { return };
    j.reglages.auto = false;
    let mut a = AudioMuet::default();
    for t in 0..20u32 {
        j.avancer(t * 16, &Entree::default(), &mut a);
    }
    assert!(j.en_choix(), "le choix attend le joueur");
    // Ligne sans nom : départ en x = 102 ; « ab » et l'espace = 3 cellules.
    assert_eq!(j.rectangles_mots_cles(), vec![(102 + 3 * 11, 385, 5 * 11, 23)]);
    let e = Entree { souris: (102 + 3 * 11 + 50, 400), clic: true, mouvement: true, ..Entree::default() };
    j.avancer(20 * 16, &e, &mut a);
    for t in 21..60u32 {
        j.avancer(t * 16, &Entree::default(), &mut a);
    }
    assert_eq!(j.variables_g()[9], 1, "clic sur le bout droit du mot-clé ASCII");

    // 20 mots de 4 lettres (99 demi-chasses) : 44 tiennent sur la 1re ligne
    // (102 + 44 × 11 = 586), 42 sur les suivantes ; 3 lignes, 2 coupures.
    let mut c = Code::default();
    let ligne = vec!["word"; 20].join(" ");
    c.b.extend_from_slice(ligne.as_bytes());
    c.b.push(0);
    c.op(0x16).v(0).s8(0);
    let Some(mut j) = jeu(&c, 0, "coupure") else { return };
    j.reglages.auto = false;
    // Les caractères d'un octet s'affichent un à un, comme les doubles.
    for t in 0..200u32 {
        j.avancer(t * 16, &Entree::default(), &mut a);
    }
    assert!(j.attend_clic());
    assert_eq!(j.lignes_page(), 3);
    assert_eq!(j.journal.coupures, 2);
    assert!(j.x_max_page() <= prime_girl::mise_en_page::BORD_DROIT);
}

/// Mot-clé survolé avec la géométrie du téléphone : police japonaise dont
/// l'ascendante (25,5 px pour 22, comme Noto Sans CJK sur Android) dépasse
/// celle de MS Gothic (19 px), lettres Arimo grasses lissées avec leur
/// ombre, mise en page proportionnelle, lignes voisines à jambages. Les
/// pixels sont ceux du dessin réel. Le rouge doit couvrir toutes les lettres
/// du mot et elles seules, et un appui sur le bas du mot doit le choisir.
/// Défaut du 14/12 au soir : le rectangle restait 7 px au-dessus des lettres
/// (haut des lettres rouge, bas cyan, bas de la ligne du dessus rouge).
#[test]
fn mot_cle_survole_rouge_sur_toutes_ses_lettres() {
    let mut c = Code::default();
    c.b.extend_from_slice(b"Gypsy jog, quietly.\0");
    c.b.extend_from_slice(b"<happy gypsy pug>\0");
    c.b.extend_from_slice(b"Jolly ghost, yes.\0");
    // Choix par mots-clés : 1 élément de genre 0 vers L0, type 0, sans délai.
    c.op(0x18).s8(1).s8(0).v(0).v(u32::MAX).s8(0).v(0);
    c.aller(1);
    c.etiquette(); // L0
    c.affecter(G + 9, 1);
    c.etiquette(); // L1
    // Police des répliques à grande ascendante : Arimo, ligne de base prise
    // sur Arimo à 28,2 px (19,92 × 28,2 / 22 = 25,5).
    let mut pj = Police::arimo(22.0, 700.0);
    pj.aligner_sur(&Police::arimo(28.2, 400.0));
    let mut j = jeu_avec(&c, 2, "survol", pj);
    j.police_latine(Police::arimo(22.0, 700.0));
    j.reglages.latin_proportionnel = true;
    j.reglages.ombre = true;
    j.reglages.auto = false;
    let mut a = AudioMuet::default();
    let mut t = 0u32;
    while !j.en_choix() && t < 400 {
        j.avancer(t * 16, &Entree::default(), &mut a);
        t += 1;
    }
    assert!(j.en_choix(), "le choix attend le joueur");
    let r = j.rectangles_mots_cles();
    assert_eq!(r.len(), 1);
    let (rx, ry, rl, rh) = r[0];
    j.avancer(t * 16, &Entree { souris: (-1, -1), ..Entree::default() }, &mut a);
    let normale = j.composer().clone();
    let e = Entree { souris: (rx + rl / 2, ry + rh / 2), mouvement: true, ..Entree::default() };
    j.avancer(t * 16, &e, &mut a);
    let survol = j.composer().clone();
    let rvb = |p: u32| ((p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff);
    // Fond noir (jeu factice sans images) : un pixel de lettre du mot-clé
    // est cyan assombri par sa couverture (rouge nul, vert = bleu), une
    // lettre ordinaire grise ou blanche, l'ombre noire.
    let (mut cyan, mut rouges, mut autres_changes) = (0, 0, 0);
    let (mut y_min, mut y_max, mut x_min, mut x_max) = (i32::MAX, 0, i32::MAX, 0);
    for (k, (&n, &s)) in normale.px.iter().zip(&survol.px).enumerate() {
        let (nr, nv, nb) = rvb(n);
        let est_cyan = nr == 0 && nb > 0 && nv == nb;
        if est_cyan {
            cyan += 1;
            let (x, y) = (k as i32 % normale.l, k as i32 / normale.l);
            (y_min, y_max, x_min, x_max) = (y_min.min(y), y_max.max(y), x_min.min(x), x_max.max(x));
            let (sr, sv, sb) = rvb(s);
            if sr > 0 && sv == 0 && sb == 0 {
                rouges += 1;
            }
        } else if s != n {
            autres_changes += 1;
        }
    }
    assert!(cyan > 300, "lettres du mot-clé trouvées : {cyan}");
    assert_eq!(rouges, cyan, "pixels du mot restés cyan au survol : {}", cyan - rouges);
    assert_eq!(autres_changes, 0, "pixels hors du mot changés au survol");
    // Appui au doigt sur le bas des lettres (aux trois quarts de leur
    // hauteur, au milieu du mot).
    let p = ((x_min + x_max) / 2, y_min + (y_max - y_min) * 3 / 4);
    j.avancer(t * 16, &Entree { souris: p, clic: true, mouvement: true, ..Entree::default() }, &mut a);
    for u in 1..60u32 {
        j.avancer((t + u) * 16, &Entree::default(), &mut a);
    }
    assert_eq!(j.variables_g()[9], 1, "appui en {p:?} sur le bas du mot-clé (rectangle {:?})", r[0]);
}
