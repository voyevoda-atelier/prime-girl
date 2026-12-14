//! Parcours exploratoire sans fenêtre et mesure de couverture.
//!
//! Le jeu tourne seul (clics simulés, texte et effets instantanés) et
//! revient de lui-même au titre après chaque fin ; on ne relance donc
//! qu'une machine. À chaque choix par mots-clés et à chaque carte, la
//! politique prend l'élément le moins souvent pris jusque-là à cet endroit,
//! au hasard (graine fixe) entre les ex aequo : chaque partie diffère des
//! précédentes et les options délaissées finissent par être essayées.
//! La même politique vaut pour le titre : ses entrées vers les menus
//! système (`appel_sys`, pas encore écrits) reviennent aussitôt au titre,
//! celles des scénarios bonus débloqués sont ainsi parcourues.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use crate::jeu::{AudioMuet, Entree, Jeu};
use crate::script::{Cmd, Elem};

/// Options prises : (décalage du choix, rang) → nombre de fois.
pub type Prises = Rc<RefCell<HashMap<(usize, usize), u32>>>;

/// Générateur xorshift64* (reproductible, sans dépendance).
struct Hasard(u64);

impl Hasard {
    fn suivant(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
}

/// Installe la politique « option la moins prise » et rend le registre des
/// options prises.
pub fn installer_politique(jeu: &mut Jeu, graine: u64) -> Prises {
    let prises: Prises = Rc::default();
    let p = prises.clone();
    let mut h = Hasard(graine | 1);
    jeu.politique = Some(Box::new(move |off, n| {
        let mut m = p.borrow_mut();
        let min = (0..n).map(|i| m.get(&(off, i)).copied().unwrap_or(0)).min().unwrap_or(0);
        let ex: Vec<usize> = (0..n).filter(|&i| m.get(&(off, i)).copied().unwrap_or(0) == min).collect();
        let i = ex[(h.suivant() % ex.len() as u64) as usize];
        *m.entry((off, i)).or_default() += 1;
        i
    }));
    prises
}

/// Fait tourner le jeu `images` images (16 ms chacune) ; rend les nombres
/// de commandes couvertes relevés à chaque palier.
pub fn tourner(jeu: &mut Jeu, images: u64, palier: u64) -> Vec<(u64, usize)> {
    let mut audio = AudioMuet::default();
    let mut t = 0u32;
    let mut paliers = Vec::new();
    for n in 0..images {
        if jeu.fini {
            break;
        }
        jeu.avancer(t, &Entree::default(), &mut audio);
        t = t.wrapping_add(16);
        if palier > 0 && (n + 1) % palier == 0 {
            let c = jeu
                .elements()
                .iter()
                .zip(&jeu.couverture)
                .filter(|(e, k)| matches!(e.elem, Elem::Cmd(_)) && **k > 0)
                .count();
            paliers.push((n + 1, c));
        }
    }
    paliers
}

/// Couverture d'une partie de la population : (atteints, total).
#[derive(Debug, Default, Clone, Copy)]
pub struct Part(pub usize, pub usize);

impl std::fmt::Display for Part {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let pc = if self.1 == 0 { 0.0 } else { 100.0 * self.0 as f64 / self.1 as f64 };
        write!(f, "{} / {} ({pc:.1} %)", self.0, self.1)
    }
}

#[derive(Debug, Default)]
pub struct Couverture {
    pub commandes: Part,
    pub textes: Part,
    pub etiquettes: Part,
    pub choix: Part,
    pub options: Part,
    pub cartes: Part,
    pub lieux: Part,
    pub scenes: Part,
    pub fins: Part,
    /// Décalage du premier appel de l'aiguillage des fins reconnu.
    pub aiguillage_fins: Option<usize>,
    /// Rangs (1 à 13) des fins atteintes, dans l'ordre de l'aiguillage.
    pub fins_vues: Vec<usize>,
    /// Blocs jamais exécutés : (décalage de début, décalage de fin, éléments).
    pub blocs: Vec<(usize, usize, usize)>,
}

/// Relève la couverture après un parcours.
pub fn mesurer(jeu: &Jeu, prises: &Prises) -> Couverture {
    let el = jeu.elements();
    let cv = &jeu.couverture;
    let h = jeu.entete();
    let dc = h.debut_code;
    let mut c = Couverture::default();
    let vu = |i: usize| cv[i] > 0;

    for (i, e) in el.iter().enumerate() {
        match &e.elem {
            Elem::Cmd(cmd) => {
                c.commandes.1 += 1;
                c.commandes.0 += vu(i) as usize;
                match cmd {
                    Cmd::Choix(ch) => {
                        c.choix.1 += 1;
                        c.choix.0 += vu(i) as usize;
                        c.options.1 += ch.elements.len();
                    }
                    Cmd::Carte { .. } => {
                        c.cartes.1 += 1;
                        c.cartes.0 += vu(i) as usize;
                    }
                    _ => {}
                }
            }
            Elem::Texte { .. } => {
                c.textes.1 += 1;
                c.textes.0 += vu(i) as usize;
            }
            _ => {}
        }
    }
    // Options prises (choix par mots-clés ; les cartes sont comptées à part).
    let cartes_off: BTreeSet<usize> = el
        .iter()
        .filter(|e| matches!(e.elem, Elem::Cmd(Cmd::Carte { .. })))
        .map(|e| e.debut - dc)
        .collect();
    c.options.0 = prises.borrow().keys().filter(|k| !cartes_off.contains(&k.0)).count();

    // Étiquettes : l'élément qui commence à leur décalage a été exécuté.
    for &(o, _) in &h.etiquettes {
        c.etiquettes.1 += 1;
        if let Some(i) = jeu.index_absolu(dc + o as usize)
            && vu(i)
        {
            c.etiquettes.0 += 1;
        }
    }

    // Lieux : ceux que les cartes du script proposent, d'après la table.
    if let Some(t) = &jeu.cartes {
        let ids: BTreeSet<i32> = el
            .iter()
            .filter_map(|e| match &e.elem {
                Elem::Cmd(Cmd::Carte { v, .. }) => v.brute(),
                _ => None,
            })
            .collect();
        for id in &ids {
            if let Some((_, d)) = t.cartes.iter().find(|c| c.0 == *id) {
                c.lieux.1 += d.iter().filter(|&&x| x).count();
            }
        }
    }
    c.lieux.0 = jeu.journal.lieux.len();

    c.scenes = Part(jeu.scenes_vues(), h.nb_table64().max(0) as usize);

    // Fins : le plus long aiguillage « sauf_si ; appel X ; aller Y » répété
    // avec le même Y (l'aiguillage des fins), reconnu par la forme du code,
    // sans décalage écrit en dur ; chaque `appel` est une routine de fin.
    let mut meilleur: Vec<usize> = Vec::new();
    let mut w = 0;
    while w + 2 < el.len() {
        let mut run = Vec::new();
        let mut y0 = None;
        let mut k = w;
        while k + 2 < el.len() {
            match (&el[k].elem, &el[k + 1].elem, &el[k + 2].elem) {
                (Elem::Cmd(Cmd::SaufSi { .. }), Elem::Cmd(Cmd::Appel { .. }), Elem::Cmd(Cmd::Aller(v)))
                    if y0.is_none() || y0 == v.brute() =>
                {
                    y0 = v.brute();
                    run.push(k + 1);
                    k += 3;
                }
                _ => break,
            }
        }
        if run.len() > meilleur.len() {
            meilleur = run;
        }
        w = if k > w { k } else { w + 1 };
    }
    c.fins = Part(meilleur.iter().filter(|&&i| vu(i)).count(), meilleur.len());
    c.fins_vues = meilleur.iter().enumerate().filter(|(_, i)| vu(**i)).map(|(k, _)| k + 1).collect();
    c.aiguillage_fins = meilleur.first().map(|&i| el[i].debut - dc);

    // Blocs jamais exécutés (éléments consécutifs).
    let mut i = 0;
    while i < el.len() {
        if vu(i) {
            i += 1;
            continue;
        }
        let d = i;
        while i < el.len() && !vu(i) {
            i += 1;
        }
        c.blocs.push((el[d].debut - dc, el[i - 1].fin - dc, i - d));
    }
    c.blocs.sort_by(|a, b| b.2.cmp(&a.2));
    c
}

// ----- Sauvegarde et rechargement comparés à la partie continue -----
//
// Relecture E1 : comparer l'état chargé à l'instantané enregistré ne voit
// pas une sauvegarde qui enregistre un état faux (ce qui est relu est bien
// ce qui a été écrit). On compare donc la partie rechargée à la **partie
// continue** : à un moment tiré au hasard, la partie C sauvegarde ; une
// seconde machine R charge ce fichier (avec le même script ou un autre de
// mêmes commandes) ; C continue jusqu'à quelques choix plus loin, R rejoue
// depuis le point de reprise les mêmes décisions ; après chaque décision,
// les états des deux machines (positions en rangs de commande) doivent être
// égaux.

use crate::reprise::{Ancre, Reprise};

/// État comparable d'un script à l'autre : positions en ancres.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EtatAncre {
    pub position: Ancre,
    pub pile: Vec<Ancre>,
    pub g: Vec<i32>,
    pub r: [i32; 10],
    pub fond: (bool, i32),
    pub fond_xy: (i32, i32),
    pub persos: [[i32; 7]; 3],
    pub musique: (i32, i32),
    pub son_boucle: i32,
    pub effet_durable: (i32, i32),
    pub plage_variante: i32,
    pub regle_1af8: i32,
    pub texte_instant: bool,
}

/// Point de reprise (ou état courant) exprimé en ancres du script de `j`.
pub fn ancrer(j: &Jeu, rep: &Reprise) -> EtatAncre {
    let rg = j.rangs();
    EtatAncre {
        position: rg.ancre(rep.elem),
        pile: rep.pile.iter().map(|&e| rg.ancre(e)).collect(),
        g: rep.g.clone(),
        r: rep.r,
        fond: rep.fond,
        fond_xy: rep.fond_xy,
        persos: rep.persos,
        musique: rep.musique,
        son_boucle: rep.son_boucle,
        effet_durable: rep.effet_durable,
        plage_variante: rep.plage_variante,
        regle_1af8: rep.regle_1af8,
        texte_instant: rep.texte_instant,
    }
}

/// Décisions prises : (rang de commande du choix, option).
pub type Decisions = Rc<RefCell<Vec<(u32, usize)>>>;

fn rangs_des_choix(j: &Jeu) -> HashMap<usize, u32> {
    let dc = j.entete().debut_code;
    let rg = j.rangs();
    j.elements()
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e.elem, Elem::Cmd(Cmd::Choix(_) | Cmd::Carte { .. })))
        .map(|(i, e)| (e.debut - dc, rg.ancre(i).commande))
        .collect()
}

/// Enveloppe la politique installée (sinon « option 0 ») : chaque décision
/// est notée par le rang de commande du choix, le même dans toutes les
/// langues.
pub fn noter_decisions(j: &mut Jeu) -> Decisions {
    let rang = rangs_des_choix(j);
    let mut dedans = j.politique.take().unwrap_or_else(|| Box::new(|_, _| 0));
    let d: Decisions = Rc::default();
    let d2 = d.clone();
    j.politique = Some(Box::new(move |off, n| {
        let i = dedans(off, n) % n.max(1);
        d2.borrow_mut().push((rang.get(&off).copied().unwrap_or(u32::MAX), i));
        i
    }));
    d
}

/// Politique de R : rejoue `suite` ; un choix d'un autre rang que prévu ou
/// au-delà de la suite est noté (le rechargement ne suit pas la partie).
fn rejouer(j: &mut Jeu, suite: Vec<(u32, usize)>) -> (Decisions, Rc<RefCell<Option<String>>>) {
    let rang = rangs_des_choix(j);
    let d: Decisions = Rc::default();
    let ecart: Rc<RefCell<Option<String>>> = Rc::default();
    let (d2, e2) = (d.clone(), ecart.clone());
    j.politique = Some(Box::new(move |off, n| {
        let k = d2.borrow().len();
        let r = rang.get(&off).copied().unwrap_or(u32::MAX);
        let i = match suite.get(k) {
            Some(&(attendu, i)) => {
                if attendu != r && e2.borrow().is_none() {
                    *e2.borrow_mut() = Some(format!("décision {k} : choix de la commande {r} au lieu de {attendu}"));
                }
                i % n.max(1)
            }
            None => {
                if e2.borrow().is_none() {
                    *e2.borrow_mut() = Some(format!("décision {k} au-delà de la partie continue"));
                }
                0
            }
        };
        d2.borrow_mut().push((r, i));
        i
    }));
    (d, ecart)
}

/// Bilan des essais.
#[derive(Debug, Default)]
pub struct Comparaison {
    pub essais: u32,
    /// État relu différent du point de reprise enregistré.
    pub ecarts_relecture: u32,
    /// Partie rechargée différente de la partie continue.
    pub ecarts_continus: u32,
    pub decisions_comparees: u64,
    /// Points de reprise suivants comparés (pris aux mêmes rangs dans les
    /// deux machines).
    pub reprises_comparees: u64,
    /// Sauvegardes prises sur une carte, sur un choix à mots-clés, dans un
    /// appel (pile non vide), dans des appels imbriqués (2 niveaux ou plus).
    pub sur_carte: u32,
    /// Sauvegardes dont le point de reprise est un changement de fond.
    pub apres_fond: u32,
    pub sur_mots_cles: u32,
    pub dans_appel: u32,
    pub imbriques: u32,
    /// Essais sans décision après la sauvegarde (fin de parcours).
    pub sans_decision: u32,
    pub details: Vec<String>,
}

/// Fait avancer `j` d'une image ; met à jour le repère du point de
/// reprise : `l_rep` = nombre de décisions prises quand le point de reprise
/// courant a été pris.
fn image(j: &mut Jeu, t: &mut u32, audio: &mut AudioMuet, numero: &mut u64, l_rep: &mut usize, d: &Decisions) {
    j.avancer(*t, &Entree::default(), audio);
    *t = t.wrapping_add(16);
    if j.generation_reprise != *numero {
        *numero = j.generation_reprise;
        *l_rep = d.borrow().len();
    }
}

/// Parcours avec sauvegardes et rechargements comparés à la partie
/// continue. `c` porte déjà sa politique ; `r` est une seconde machine
/// (même script ou traduction) ; `emp` : emplacement de `c` à employer
/// (`c` doit avoir un dossier de sauvegardes). `apres` : décisions
/// comparées après chaque sauvegarde.
pub fn sauver_charger(c: &mut Jeu, r: &mut Jeu, images: u64, moyenne: u64, graine: u64, apres: usize) -> Comparaison {
    let dec = noter_decisions(c);
    let mut h = graine.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut alea = move || {
        h ^= h << 13;
        h ^= h >> 7;
        h ^= h << 17;
        h
    };
    let mut audio = AudioMuet::default();
    let mut res = Comparaison::default();
    // Points de reprise pris à un changement de page (`texte_pas`) : ils
    // dépendent du remplissage de la page, qui n'est pas sauvegardé (au
    // chargement, la page repart vide au point de reprise, comme dans
    // l'original) ni le même d'une langue à l'autre. En texte instantané
    // (épilogue, pas d'attente de clic entre les répliques) ou quand R lit
    // l'autre langue, on ne compare que ceux pris par une commande `perso`
    // ou `fond`, qui ne dépendent pas de la mise en page.
    let autre_langue = c.empreinte_script != r.empreinte_script;
    let comparable = move |j: &Jeu, p: &crate::reprise::Reprise| {
        !(autre_langue || j.texte_instant)
            || (p.elem > 0 && matches!(j.elements()[p.elem - 1].elem, Elem::Cmd(Cmd::Fond(_)) | Elem::Cmd(Cmd::Perso { .. })))
    };
    let (mut t, mut numero, mut l_rep, mut fait) = (0u32, c.generation_reprise, 0usize, 0u64);
    let mut tr = 0u32;
    while fait < images && !c.fini {
        let k = (1 + alea() % (2 * moyenne.max(1))).min(images - fait);
        for _ in 0..k {
            image(c, &mut t, &mut audio, &mut numero, &mut l_rep, &dec);
        }
        fait += k;
        // Un essai sur trois attend un choix (mots-clés ou carte) : en mode
        // automatique, un choix ne reste affiché qu'une image ; un sur trois
        // attend un point de reprise pris par un changement de fond (cas de
        // la relecture E1).
        let apres_fond = |c: &Jeu| {
            c.reprise().is_some_and(|r| r.elem > 0 && matches!(c.elements()[r.elem - 1].elem, Elem::Cmd(Cmd::Fond(_))))
        };
        let mode = res.essais % 3;
        let mut garde = 0;
        while mode != 0 && !c.fini && garde < 100_000 && fait < images {
            if (mode == 1 && c.en_choix()) || (mode == 2 && apres_fond(c)) {
                break;
            }
            image(c, &mut t, &mut audio, &mut numero, &mut l_rep, &dec);
            fait += 1;
            garde += 1;
        }
        let Some(rep) = c.reprise().cloned() else { continue };
        res.essais += 1;
        let n = res.essais;
        let carte = c.en_carte();
        let mots = c.en_choix() && !carte && !c.en_menu_image();
        res.apres_fond += apres_fond(c) as u32;
        res.sur_carte += carte as u32;
        res.sur_mots_cles += mots as u32;
        res.dans_appel += (c.profondeur() >= 1) as u32;
        res.imbriques += (c.profondeur() >= 2) as u32;

        // Sauvegarde dans un fichier, relue par R.
        let emp = (alea() % crate::jeu::NB_EMPLACEMENTS as u64) as usize;
        let octets = match c.sauver_emplacement(emp).map_err(|e| e.to_string()).and_then(|()| c.octets_emplacement(emp)) {
            Ok(o) => o,
            Err(e) => {
                res.ecarts_relecture += 1;
                res.details.push(format!("essai {n} : sauvegarde impossible : {e}"));
                continue;
            }
        };
        r.copier_globales(c);
        if let Err(e) = r.charger_octets(&octets, &mut audio) {
            res.ecarts_relecture += 1;
            res.details.push(format!("essai {n} : chargement refusé : {e}"));
            continue;
        }
        let attendu = ancrer(c, &rep);
        let relu = ancrer(r, &r.etat_courant());
        if relu != attendu {
            res.ecarts_relecture += 1;
            if res.details.len() < 8 {
                res.details.push(format!("essai {n} : état relu différent\n  enregistré {attendu:?}\n  relu       {relu:?}"));
            }
        }

        // Partie continue : C avance jusqu'à `apres` décisions de plus.
        let l_save = dec.borrow().len();
        let l_rep_save = l_rep;
        let gen_rep = c.generation_reprise;
        let mut etats_c: Vec<(usize, EtatAncre)> = Vec::new();
        // Points de reprise suivants de C (rang k après celui de la
        // sauvegarde) : R doit prendre les mêmes, dans le même état.
        let mut reprises_c: Vec<(u64, EtatAncre)> = Vec::new();
        let mut gen_vu_c = gen_rep;
        let mut garde = 0u32;
        while dec.borrow().len() < l_save + apres && !c.fini && garde < 300_000 && fait < images {
            let avant = dec.borrow().len();
            image(c, &mut t, &mut audio, &mut numero, &mut l_rep, &dec);
            fait += 1;
            garde += 1;
            let apres_n = dec.borrow().len();
            if apres_n > avant {
                etats_c.push((apres_n, ancrer(c, &c.etat_courant())));
            }
            if c.generation_reprise != gen_vu_c
                && let Some(p) = c.reprise()
                && comparable(c, p)
            {
                gen_vu_c = c.generation_reprise;
                let e = ancrer(c, p);
                // Un point de reprise repris à la même position que le
                // précédent (page reprise après un effet, ou au chargement)
                // ne compte pas : les deux machines n'en prennent pas
                // forcément autant.
                let prec = reprises_c.last().map(|x| x.1.position).unwrap_or(attendu.position);
                if e.position != prec {
                    reprises_c.push((reprises_c.len() as u64 + 1, e));
                }
            }
        }
        if etats_c.is_empty() {
            res.sans_decision += 1;
            continue;
        }
        let l_fin = dec.borrow().len();
        let suite: Vec<(u32, usize)> = dec.borrow()[l_rep_save..l_fin].to_vec();
        let attendues = suite.len();
        let (dec_r, ecart_r) = rejouer(r, suite);
        let mut etats_r: HashMap<usize, EtatAncre> = HashMap::new();
        let mut reprises_r: HashMap<u64, EtatAncre> = HashMap::new();
        let mut gen_vu_r = r.generation_reprise;
        let mut prec_r = attendu.position;
        let mut garde = 0u32;
        while dec_r.borrow().len() < attendues && !r.fini && garde < 400_000 {
            let avant = dec_r.borrow().len();
            r.avancer(tr, &Entree::default(), &mut audio);
            tr = tr.wrapping_add(16);
            garde += 1;
            let k = dec_r.borrow().len();
            if k > avant {
                etats_r.insert(l_rep_save + k, ancrer(r, &r.etat_courant()));
            }
            if r.generation_reprise != gen_vu_r
                && let Some(p) = r.reprise()
                && comparable(r, p)
            {
                gen_vu_r = r.generation_reprise;
                let e = ancrer(r, p);
                if e.position != prec_r {
                    prec_r = e.position;
                    let k = reprises_r.len() as u64 + 1;
                    reprises_r.insert(k, e);
                }
            }
        }
        let mut ecart = ecart_r.borrow().clone();
        if ecart.is_none() {
            for (k, ec) in &reprises_c {
                if let Some(er) = reprises_r.get(k) {
                    res.reprises_comparees += 1;
                    if er != ec {
                        ecart = Some(format!("au point de reprise {k} après la sauvegarde\n  continue   {ec:?}\n  rechargée  {er:?}"));
                        break;
                    }
                }
            }
        }
        if ecart.is_none() {
            for (idx, ec) in &etats_c {
                res.decisions_comparees += 1;
                match etats_r.get(idx) {
                    None => {
                        ecart = Some(format!("décision {idx} jamais atteinte après le rechargement"));
                        break;
                    }
                    Some(er) if er != ec => {
                        ecart = Some(format!("après la décision {idx}\n  continue   {ec:?}\n  rechargée  {er:?}"));
                        break;
                    }
                    _ => {}
                }
            }
        }
        if let Some(e) = ecart {
            res.ecarts_continus += 1;
            if res.details.len() < 8 {
                res.details.push(format!(
                    "essai {n} (reprise à la commande {}, {}{}pile {}) : {e}",
                    attendu.position.commande,
                    if carte { "carte, " } else { "" },
                    if mots { "mots-clés, " } else { "" },
                    attendu.pile.len()
                ));
            }
        }
    }
    res
}
