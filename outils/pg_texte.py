#!/usr/bin/env python3
"""Extraction et réinjection du texte de PRIME GIRL (p_girl.scr) pour la traduction.

S'appuie sur pg_script.py (désassembleur validé) pour le découpage du script.
Format des fichiers de travail : translation/README.md ; détails du moteur :
docs/translation-patch.md et docs/original-engine.md (fenêtre de texte).

Usage (Python lancé avec -I) :
  pg_texte.py extraire   <p_girl.scr> <dossier> [--forcer]
  pg_texte.py controler  <p_girl.scr> <dossier> [--glossaire G] [--couper N]
  pg_texte.py reinjecter <p_girl.scr> <dossier> <sortie.scr> [--glossaire G] [--couper N]
  pg_texte.py comparer   <p_girl.scr> <autre.scr>
  pg_texte.py flot       <p_girl.scr> <dossier>      (écrit <dossier>/flot/<lot>.md)
  pg_texte.py rejeu      <p_girl.scr> <dossier> <sortie.tsv>
                         (unités affichées par chaque scène à revoir, sans
                          toucher aux lots ; compare au champ replay des lots)
  pg_texte.py essai      <p_girl.scr> <sortie.scr> identite|longueurs [--jeu DOSSIER_DU_JEU]
  pg_texte.py exporter   <dossier> <traduction publiée> --glossaire G
                         [--chaines chaines.jsonl] [--images images-en.tsv]
                         [--archive PLAGES.tsv]
                         (écrit la traduction publiable : id, locuteur
                          anglais, anglais ; aucun texte japonais du script ;
                          les unités des plages données vont dans
                          l'archive <sortie>/<nom des plages>.zip)
  pg_texte.py fusionner  <dossier extrait> <traduction> [<traduction>…] [--sans-archive]
                         (remplit « en » des fichiers de travail extraits
                          par `extraire` avec la traduction publiée, en une
                          ou plusieurs parties : fichiers .jsonl, archives
                          .zip ou dossiers lus en entier, archives comprises
                          sauf --sans-archive ; une unité absente garde son
                          texte d'origine)

<dossier> est le dossier de traduction du jeu (script/*.jsonl, lots.tsv…).
Les commandes controler et reinjecter acceptent aussi le dossier de la
traduction publiée quand elle est complète (script/*.jsonl sans champ
« ja », locuteur en anglais) : le japonais est alors lu dans le p_girl.scr du
joueur. Pour une traduction partielle ou en plusieurs parties, passer par
extraire puis fusionner (ce que fait pg_construire.py).
Le fichier .scr d'origine n'est jamais écrit ; la sortie garde son codage
(inversé xor 0xFF si l'entrée l'était).

Unité de traduction : un bloc de locuteur dans une page de la fenêtre de
texte. Une page se vide à la fin d'une attente (commande 0x16), d'un choix
(0x18) ou d'une voix à attente (0x11, a ≠ 0) ; à l'intérieur, chaque ligne
« 【nom】 » ouvre une nouvelle unité. Dans le script de PRIME GIRL 1.01, chaque
page n'a qu'une unité et aucune commande ne se trouve entre deux lignes d'une
même unité (l'analyse refuse le script si c'était le cas).

Décalages recalculés à la réinjection : étiquettes, table64, champ d'en-tête
0x74 (entrée de l'écran titre) et taille du code ; les cibles de saut des commandes
sont des numéros d'étiquette.

Champs ajoutés aux unités : page, place (lignes libres sous le nom), jour,
route (jours à deux routes), voice, kw et choice (mots-clés <…> et choix
qu'ils alimentent), replay (scène à revoir), unused (jamais affiché :
« system-voice » ou « cut »). kind : dialogue, choice (invite + options).

« --couper N » coupe les lignes traduites par mots à N demi-chasses (pour
l'exécutable d'origine, qui ne coupe pas lui-même) ; sans cette option,
chaque ligne de « en » (séparée par \\n) devient une ligne du script.
"""
import bisect
import datetime
import hashlib
import json
import os
import re
import struct
import sys
from collections import Counter, defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pg_script as P  # noqa: E402

CROCHET_G, CROCHET_D = "【", "】"       # 0x8179, 0x817a en page 932
MOT_CLE = re.compile(r"<([^<>\n]*)>")

# Fenêtre de texte de P_GIRL.EXE 1.01 (FUN_00401450, FUN_004031e0, FUN_00411670) :
# origine (102, 385), hauteur 92 px, interligne 23 px, donc 4 lignes par page ;
# les lignes après la première commencent 23 px plus à droite. Police 22 px.
# Aucun contrôle de largeur dans le code. Les lignes japonaises finissent au
# plus à 587 px (21 caractères pleine chasse depuis x = 125 ; « < » et « > »
# n'avancent pas le curseur), soit la largeur 462 rangée en +0x30 ; les
# boutons LOG et SKIP couvrent le texte à partir de x = 608 (0x402d72).
# Estimation pour une police à chasse fixe de 11 px par demi-chasse (MS
# Gothic 22 px ; en gras simulé une lettre peut faire 12 px : non vérifié).
OFF_CHAMP_74 = 4 + (0x74 - 0x10)   # position du champ dans le fichier
LIGNES_PAR_PAGE = 4
BORD_DROIT = 587
COLONNES_PREMIERE = 44      # (587 - 102) // 11
COLONNES_SUIVANTES = 42     # (587 - 125) // 11
OCTETS_SAUTES = {0x80, 0xa0, 0xfd, 0xfe, 0xff}   # _mbbtype : ni texte ni commande
INVITE_MENU = None          # 1re ligne commune des menus, relevée par analyser()

# Repères propres au script de PRIME GIRL 1.01 (contrôlés à l'exécution : si
# le motif n'est pas trouvé, l'ordre retombe sur celui du fichier).
ETIQ_BOUCLE = 6             # tête de la boucle principale
ETIQ_REPARTITEUR = 5972     # début de la chaîne « sauf_si (g[0] == jour) »
DEBUT_DATES = (12, 24)      # g[0] = 0 : 24 décembre (calendrier du jeu, supposé)
ROUTES = {2: "kiriko", 3: "ryo"}   # g[3] aux jours 22 à 27 (deux routes)

LOT_MIN, LOT_MAX = 120, 400


class Erreur(Exception):
    pass


# --- Analyse du script ---------------------------------------------------
class Unite:
    __slots__ = ("rang", "premier", "dernier", "nom_el", "lignes", "speaker",
                 "voix", "page", "choix", "kw", "jour", "region", "rejeu", "place",
                 "route", "inutilise", "menu")

    def __init__(self):
        self.nom_el = None
        self.lignes = []         # indices des éléments de texte (hors nom)
        self.speaker = ""
        self.voix = None
        self.choix = None
        self.kw = 0
        self.rejeu = None
        self.route = None
        self.inutilise = None
        self.menu = False


def est_nom(s):
    return len(s) > 4 and s[:2] == b"\x81\x79" and s[-2:] == b"\x81\x7a"


def analyser(b, h):
    """Découpe le script en unités. Rend (E, unites, infos)."""
    E = P.parcourir(b, h)
    cs = h["debut_code"]
    mauvais = [e for e in E if e[2] not in ("cmd", "texte")]
    if mauvais:
        raise Erreur("éléments non reconnus dans le code : %r" % mauvais[:3])
    # Fausse ligne « exit » derrière le dernier « retour » : jamais atteinte.
    i_exit = None
    d, f, g, c = E[-1]
    if g == "texte" and c[0] == b"exit" and E[-2][2] == "cmd" and E[-2][3][0] == 0x07:
        i_exit = len(E) - 1
    unites, pages, pb = [], [], []
    page_units, cur, entre, voix, debut_page = [], None, [], None, None
    for i, (d, f, g, c) in enumerate(E):
        if i == i_exit:
            continue
        if g == "texte":
            s = c[0]
            if debut_page is None:
                debut_page = i
            if est_nom(s) or cur is None:
                cur = Unite()
                cur.premier = cur.dernier = i
                cur.page = E[debut_page][0] - cs
                if est_nom(s):
                    cur.nom_el = i
                    cur.speaker = s[2:-2].decode("cp932")
                else:
                    cur.lignes.append(i)
                cur.voix, voix = voix, None
                page_units.append(cur)
                unites.append(cur)
            else:
                if entre:
                    pb.append("commande dans une unité (0x%x)" % (E[entre[0]][0] - cs))
                cur.lignes.append(i)
                cur.dernier = i
            entre = []
        else:
            op, args = c
            if op in (0x16, 0x18):
                if page_units:
                    pages.append((page_units, i))
                    if op == 0x18:
                        for u in page_units:
                            u.choix = d - cs
                page_units, cur, entre, voix, debut_page = [], None, [], None, None
                continue
            if cur is not None:
                entre.append(i)
            if op == 0x11:
                dv = dict(args)
                if page_units and dv["a"] != 0:
                    # Voix à attente après du texte : elle dit ce texte, et la
                    # page se vide quand elle finit (0x403c99 -> 0x411ac0 ;
                    # 0x401cf5 -> 0x411600, drapeau de page en 0x411630).
                    if cur is not None and cur.voix is None:
                        cur.voix = dv["n"]
                    else:
                        pb.append("voix à attente 0x%x sans unité libre" % (d - cs))
                    pages.append((page_units, i))
                    page_units, cur, entre, voix, debut_page = [], None, [], None, None
                    continue
                voix = dv["n"]
            elif op in (0x02, 0x04, 0x06, 0x07):
                voix = None             # pas de voix à travers un saut
    if page_units:
        pages.append((page_units, len(E)))

    for r, u in enumerate(unites, 1):
        u.rang = r
        u.kw = sum(E[j][3][0].count(b"<") for j in u.lignes)

    # Contrôles de structure : mots-clés <…> = éléments du choix qui suit.
    for page, i_fin in pages:
        nkw = sum(u.kw for u in page)
        fin = E[i_fin] if i_fin < len(E) else None
        a_mots_cles = False
        if fin is not None and fin[3][0] == 0x18:
            items = [v for n, v in fin[3][1] if n == "item"]
            a_mots_cles = dict(fin[3][1])["type"] == 0 and items and \
                all(it[0] == 0 for it in items)
            if a_mots_cles and nkw != len(items):
                pb.append("page 0x%x : %d mots-clés pour %d éléments de choix"
                          % (page[0].page, nkw, len(items)))
        if nkw and not a_mots_cles:
            pb.append("page 0x%x : mots-clés sans choix à mots-clés" % page[0].page)
        if not a_mots_cles:
            for u in page:
                u.choix = None
    debut_unite = {u.premier for u in unites}
    pos = {e[0]: i for i, e in enumerate(E)}
    for nom, offs in (("étiquette", [o for o, _ in h["etiquettes"]]), ("table64", h["table64"]),
                      ("champ d'en-tête 0x74", [h["champ_74"]])):
        for n, o in enumerate(offs):
            i = pos.get(cs + o)
            if i is None:
                pb.append("%s %d hors d'un début d'élément (0x%x)" % (nom, n, o))
            elif E[i][2] == "texte" and i not in debut_unite and i != i_exit:
                pb.append("%s %d au milieu d'une unité (0x%x)" % (nom, n, o))
    # Menus : unité sans nom suivie d'un choix à mots-clés, dont chaque ligne
    # sauf la première (l'invite) est un mot-clé entier.
    global INVITE_MENU
    invites = Counter()
    for u in unites:
        if u.nom_el is None and u.choix is not None and len(u.lignes) >= 2 and all(
                MOT_CLE.fullmatch(E[j][3][0].decode("cp932")) for j in u.lignes[1:]):
            u.menu = True
            invites[E[u.lignes[0]][3][0].decode("cp932")] += 1
    INVITE_MENU = invites.most_common(1)[0][0] if len(invites) == 1 else None
    for u in unites:
        if not u.lignes:
            pb.append("unité sans ligne de texte (0x%x)" % (E[u.premier][0] - cs))
        for j in u.lignes:
            s = E[j][3][0]
            if s.count(b"<") != s.count(b">") or MOT_CLE.sub("", s.decode("cp932")).count("<"):
                pb.append("ligne 0x%x : mot-clé mal formé" % (E[j][0] - cs))
    if pb:
        raise Erreur("structure inattendue :\n  " + "\n  ".join(pb[:20]))
    # Place disponible : 4 lignes par page, moins les autres unités de la page
    # et la ligne du nom.
    for page, i_fin in pages:
        total = sum((u.nom_el is not None) + len(u.lignes) for u in page)
        for u in page:
            autres = total - (u.nom_el is not None) - len(u.lignes)
            u.place = max(1, LIGNES_PAR_PAGE - autres - (u.nom_el is not None))
    infos = {"i_exit": i_exit, "pages": pages, "invites_menu": invites}
    ordre_du_jeu(E, h, unites, infos)
    marquer_rejeu(E, h, unites)
    return E, unites, infos


def successeurs(E, L, i):
    d, f, g, c = E[i]
    if g != "cmd":
        return [i + 1]
    op, args = c
    dv = dict(args)
    if op == 0x07:
        return []
    if op == 0x02:
        return [L(dv["cible"][1])]
    if op == 0x04:
        return [i + 1, L(dv["cible"][1])]
    if op == 0x06:
        return [L(dv["cible"]), i + 1]
    if op == 0x18:
        r = [L(v[1][1]) for n, v in args if n == "item"]
        if dv["v1"] != ("imm", -1):
            r.append(L(dv["v1"][1]))
        return r + [i + 1]
    return [i + 1]


def ordre_du_jeu(E, h, unites, infos):
    """Range chaque unité dans le premier jour qui l'atteint (heuristique).

    Le jour est g[0] ; la boucle principale (étiquette ETIQ_BOUCLE) aiguille
    vers le contenu de chaque jour par une chaîne de « sauf_si (g[0] == k) ».
    On parcourt le flot de contrôle depuis chaque entrée de jour sans repasser
    par le répartiteur. Clés : 0..27 jours, 28 fins (branches du répartiteur
    hors jours), 29 bonus (atteint seulement depuis le menu titre : « TRIAL &
    DEMO VER. », « URAIME GIRL »), 30 jamais atteint."""
    cs = h["debut_code"]
    pos = {e[0]: i for i, e in enumerate(E)}

    def L(n):
        return pos[cs + h["etiquettes"][n][0]]

    def atteint(depart, stop):
        vus, pile = set(), [depart]
        while pile:
            x = pile.pop()
            if x in vus or x >= len(E) or x in stop:
                continue
            vus.add(x)
            pile.extend(successeurs(E, L, x))
        return vus

    jour = {}
    try:
        tete, i = L(ETIQ_BOUCLE), L(ETIQ_REPARTITEUR)
        entrees = []
        while i < len(E):
            d, f, g, c = E[i]
            if g == "cmd" and c[0] == 0x04:
                conds = [v for n, v in c[1] if n == "cond"]
                if conds[0][0] == ("g", 0) and conds[0][1] == ("op", 13):
                    j = i + 1
                    while not (E[j][2] == "cmd" and E[j][3][0] == 0x02):
                        j += 1
                    # Deuxième condition g[3] == 2 ou 3 : route (Kiriko, Ryo).
                    route = None
                    if len(conds) > 1 and conds[1][0] == ("g", 3) and conds[1][1] == ("op", 13):
                        route = ROUTES.get(conds[1][2][1], "g3=%d" % conds[1][2][1])
                    entrees.append((conds[0][2][1], L(dict(E[j][3][1])["cible"][1]), route))
                    i = L(dict(c[1])["cible"][1])
                    continue
                break
            i += 1
        if len(entrees) < 10 or tete >= i:
            raise Erreur("répartiteur non reconnu")
        stop = set(range(tete, i))
        routes_de = defaultdict(set)
        for k, e, route in sorted(entrees, key=lambda t: t[0]):
            for x in atteint(e, stop):
                jour.setdefault(x, k)
                if route:
                    routes_de[x].add(route)
        fins = sorted({L(dict(E[x][3][1])["cible"][1]) for x in stop
                       if E[x][2] == "cmd" and E[x][3][0] == 0x02} - stop)
        # Le menu titre (atteint depuis le début du code) avant les fins :
        # celles-ci y reviennent, et ses modes bonus ne sont pas des fins.
        for x in atteint(0, stop):
            jour.setdefault(x, 29)
        for e in fins:
            for x in atteint(e, stop):
                jour.setdefault(x, 28)
        infos["jours_entrees"] = len(entrees)
        infos["entrees"] = entrees
        infos["boucle"] = (tete, i)          # boucle principale et répartiteur
    except (Erreur, KeyError, IndexError) as ex:
        infos["jours_entrees"] = 0
        infos["jours_erreur"] = str(ex)
        jour, routes_de = {}, defaultdict(set)
    # Jamais affiché : ni le début du code, ni une entrée de table64 (scènes à
    # revoir), ni le champ 0x74 (entrée de l'écran titre) n'y mènent.
    departs = [0] + [pos[cs + o] for o in h["table64"]] + [pos[cs + h["champ_74"]]]
    tout = set()
    for x in departs:
        tout |= atteint(x, set())
    # Deux sortes : le texte de voix que le jeu joue ailleurs sans texte
    # (écran titre, menus) et le reste (scène coupée).
    voix_jouees = {dict(E[x][3][1])["n"] for x in tout
                   if E[x][2] == "cmd" and E[x][3][0] == 0x11}
    # Rangé par suite continue d'unités jamais affichées : une suite dont une
    # voix est jouée ailleurs est du texte de voix système.
    suites, prec = [], None
    for u in unites:
        if u.premier not in tout:
            if prec is None or prec.rang != u.rang - 1 or prec.premier in tout:
                suites.append([])
            suites[-1].append(u)
        prec = u
    for suite in suites:
        genre = "system-voice" if any(u.voix in voix_jouees for u in suite) else "cut"
        for u in suite:
            u.inutilise = genre
    # Régions : du début d'un sous-programme (cible d'appel) au suivant ; une
    # région prend le jour le plus précoce de ses unités.
    appeles = sorted({h["etiquettes"][dict(c[1])["cible"]][0]
                      for d, f, g, c in E if g == "cmd" and c[0] == 0x06})
    for u in unites:
        u.jour = jour.get(u.premier, 30 if jour else 0)
        u.region = bisect.bisect_right(appeles, E[u.premier][0] - cs)
    jr, rr, vivante = {}, defaultdict(set), set()
    for u in unites:
        if not u.inutilise:
            vivante.add(u.region)
            jr[u.region] = min(jr.get(u.region, 99), u.jour)
        rr[u.region] |= routes_de.get(u.premier, set())
    for u in unites:
        if u.inutilise == "system-voice" or u.region not in vivante:
            u.jour = 31                 # jamais affiché, hors de toute scène
        else:
            u.jour = jr[u.region]
        if 22 <= u.jour <= 27:
            r = rr[u.region]
            u.route = "+".join(sorted(r)) if r else "commune"


OPS_EVAL = {9: lambda a, b: a > b, 10: lambda a, b: a >= b, 11: lambda a, b: a < b,
            12: lambda a, b: a <= b, 13: lambda a, b: a == b, 14: lambda a, b: a != b}


def evaluer_r0(cond, r0):
    """Valeur d'une condition qui ne porte que sur r[0] et des constantes,
    sinon None."""
    def v(x):
        if x == ("r", 0):
            return r0
        if x[0] in ("imm", "imm25"):
            return x[1]
        return None
    a, o, b = cond
    va, vb = v(a), v(b)
    if va is None or vb is None or o[0] not in ("op", "imm") or o[1] not in OPS_EVAL:
        return None
    return OPS_EVAL[o[1]](va, vb)


def saut_r0(args, r0):
    """Décision d'un sauf_si (op 0x04, FUN_00413140) quand r[0] vaut r0 :
    True saut, False pas de saut, None indécidable. Le saut a lieu quand la
    condition est fausse ; mode <= 0 : 1re condition seule ; 5 : saut si
    l'une est fausse ; 6 : saut si toutes sont fausses ; autre mode > 0 :
    jamais de saut."""
    dv = dict(args)
    if r0 is None or dv["mode"][0] not in ("op", "imm", "imm25"):
        return None
    m = dv["mode"][1]
    conds = [v for n, v in args if n == "cond"]
    if m <= 0:
        conds = conds[:1]
    elif m not in (5, 6):
        return False
    vals = [evaluer_r0(c, r0) for c in conds]
    if not vals or None in vals:
        return None
    if m == 6:
        return not any(vals)
    return not all(vals)


def scenes_rejeu(E, h):
    """Éléments exécutés en mode « revoir une scène », par entrée de table64.

    Depuis chaque entrée (r[0] = 3), on suit le flot de contrôle comme
    `successeurs` : sauts, branches de chaque choix, et sous-programmes
    appelés (appel : corps de l'appelé puis la suite ; retour : fin du
    corps). On s'arrête aux commandes fin_rejeu (0x0d / 0x0f), à la boucle
    principale et au répartiteur des jours. Les tests sur r[0] seul sont
    évalués (une affectation de r[0] par une constante est suivie,
    reinit_partie le remet à 0 ; une valeur posée dans un appelé n'est pas
    remontée à l'appelant) ; les autres tests prennent les deux branches.
    Rend {indice d'élément: ensemble des numéros d'entrée}."""
    cs = h["debut_code"]
    pos = {e[0]: i for i, e in enumerate(E)}

    def L(n):
        return pos[cs + h["etiquettes"][n][0]]

    arret = set()
    for n in (ETIQ_BOUCLE, ETIQ_REPARTITEUR):
        try:
            arret.add(L(n))
        except (IndexError, KeyError):
            pass
    scenes = defaultdict(set)
    for n, o in enumerate(h["table64"]):
        vus, pile = set(), [(pos[cs + o], 3)]
        while pile:
            i, r0 = pile.pop()
            if (i, r0) in vus or i >= len(E) or i in arret:
                continue
            vus.add((i, r0))
            scenes[i].add(n)
            d, f, g, c = E[i]
            if g == "cmd":
                op, args = c
                if op in (0x0d, 0x0f):
                    continue
                if op == 0x00:
                    pile.append((i + 1, 0))
                    continue
                if op == 0x05 and dict(args)["var"] == ("r", 0):
                    dv = dict(args)
                    v = dv.get("v") if dv["k"] == 3 else None
                    pile.append((i + 1, v[1] if v and v[0] in ("imm", "imm25") else None))
                    continue
                if op == 0x04:
                    saut = saut_r0(args, r0)
                    if saut is not None:
                        pile.append((L(dict(args)["cible"][1]) if saut else i + 1, r0))
                        continue
            for j in successeurs(E, L, i):
                pile.append((j, r0))
    return scenes


def marquer_rejeu(E, h, unites):
    """Champ `replay` : numéro de la première entrée de table64 (scène à
    revoir) depuis laquelle l'unité est affichée (voir `scenes_rejeu`).
    Première version (jusqu'au 13/12/2026) : en ligne droite de l'entrée à
    la fin_rejeu suivante, sans suivre sauts ni appels (champ incomplet)."""
    scenes = scenes_rejeu(E, h)
    for u in unites:
        if u.premier in scenes:
            u.rejeu = min(scenes[u.premier])


def ja_unite(E, u):
    """Texte japonais de l'unité, lignes séparées par \\n."""
    return "\n".join(E[j][3][0].decode("cp932") for j in u.lignes)


def nom_jour(k):
    if k == 28:
        return "fins"
    if k == 29:
        return "bonus"
    if k == 30:
        return "non-atteint"
    if k == 31:
        return "non-affiche"
    d = datetime.date(2000, *DEBUT_DATES) + datetime.timedelta(days=k)
    return "%02d%02d" % (d.month, d.day)


def id_unite(E, h, u):
    return "%05x_%05d" % (E[u.premier][0] - h["debut_code"], u.rang)


def tranche(u):
    """Clé de rangement : les jours à deux routes sont groupés par route
    (toute la route de Kiriko, puis toute celle de Ryo), chacune dans l'ordre
    des jours ; le reste dans l'ordre des jours."""
    if u.route is None:
        return (u.jour, "", 0)
    return (22, u.route, u.jour)


def faire_lots(unites):
    """Groupe les régions par jour (et par route) puis en lots de
    LOT_MIN..LOT_MAX unités ; une route ou une section finale (fins, bonus,
    jamais affiché) ne partage jamais un lot."""
    regions = defaultdict(list)
    for u in unites:
        regions[(u.region, u.jour, u.route)].append(u)
    ordre = sorted(regions, key=lambda r: (tranche(regions[r][0]), regions[r][0].premier))
    lots, cur = [], []
    for r in ordre:
        us = regions[r]
        if cur:
            meme_jour = tranche(us[0]) == tranche(cur[-1])
            autre_bloc = tranche(us[0])[:2] != tranche(cur[-1])[:2] and (
                us[0].route or cur[-1].route or max(us[0].jour, cur[-1].jour) >= 28)
            if autre_bloc or (not meme_jour and len(cur) >= LOT_MIN) or \
               (len(cur) + len(us) > LOT_MAX and len(cur) >= LOT_MIN):
                lots.append(cur)
                cur = []
        cur = cur + us
    if cur:
        lots.append(cur)
    noms = []
    for lot in lots:
        jours = sorted({u.jour for u in lot})
        routes = sorted({u.route for u in lot if u.route})
        noms.append(nom_jour(jours[0]) + ("-" + nom_jour(jours[-1]) if len(jours) > 1 else "")
                    + ("_" + "-".join(routes) if routes else ""))
    total, vus, res = Counter(noms), Counter(), []
    for n, (lot, base) in enumerate(zip(lots, noms), 1):
        if total[base] > 1:
            vus[base] += 1
            base += "abcdefghijklmnopqrstuvwxyz"[vus[base] - 1]
        res.append(("%02d_%s" % (n, base), sorted(lot, key=lambda u: u.premier)))
    return res


def entree_json(E, h, u):
    o = {"id": id_unite(E, h, u), "speaker": u.speaker, "ja": ja_unite(E, u),
         "en": "", "note": "",
         "kind": "dialogue" if u.nom_el is not None else ("choice" if u.menu else "narration"),
         "page": "%05x" % u.page, "place": u.place, "jour": nom_jour(u.jour)}
    if u.route:
        o["route"] = u.route
    if u.inutilise:
        o["unused"] = u.inutilise
    if u.voix is not None:
        o["voice"] = u.voix
    if u.kw:
        o["kw"] = u.kw
    if u.choix is not None:
        o["choice"] = "%05x" % u.choix
    if u.rejeu is not None:
        o["replay"] = u.rejeu
    return o


# --- Extraction ----------------------------------------------------------
def extraire(chemin_scr, dossier, forcer=False):
    brut = open(chemin_scr, "rb").read()
    b = P.charger(chemin_scr)
    h = P.lire_entete(b)
    E, unites, infos = analyser(b, h)
    dscript = os.path.join(dossier, "script")
    if os.path.isdir(dscript) and not forcer:
        for nom in os.listdir(dscript):
            if nom.endswith(".jsonl"):
                for o in lire_jsonl(os.path.join(dscript, nom)):
                    if o.get("en") or o.get("note"):
                        raise Erreur("%s contient déjà du travail (en/note) : --forcer pour écraser"
                                     % nom)
    os.makedirs(dscript, exist_ok=True)
    for nom in os.listdir(dscript):
        if nom.endswith(".jsonl"):
            os.remove(os.path.join(dscript, nom))
    lots = faire_lots(unites)
    resume = []
    for nom, lot in lots:
        with open(os.path.join(dscript, nom + ".jsonl"), "w", encoding="utf-8") as f:
            for u in lot:
                f.write(json.dumps(entree_json(E, h, u), ensure_ascii=False) + "\n")
        resume.append((nom, len(lot), sum(len(u.lignes) for u in lot),
                       sum(len(ja_unite(E, u).replace("\n", "")) for u in lot),
                       sum(1 for u in lot if u.nom_el is not None),
                       sum(1 for u in lot if u.kw), sum(1 for u in lot if u.rejeu is not None),
                       ",".join(nom_jour(j) for j in sorted({u.jour for u in lot}))))
    with open(os.path.join(dossier, "lots.tsv"), "w", encoding="utf-8") as f:
        f.write("lot\tunites\tlignes_ja\tcaracteres_ja\tdialogues\tavec_mots_cles\t"
                "scenes_a_revoir\tjours\n")
        for r in resume:
            f.write("\t".join(str(x) for x in r) + "\n")
    # Inventaire des locuteurs (champ b de la voix : personnage, supposé).
    voix_b = {}
    for d, f, g, c in E:
        if g == "cmd" and c[0] == 0x11:
            dv = dict(c[1])
            voix_b[dv["n"]] = dv["b"]
    pers = defaultdict(lambda: {"u": 0, "l": 0, "c": 0, "v": [], "b": Counter()})
    for u in unites:
        p = pers[u.speaker or ("(menu)" if u.menu else "(narration)")]
        p["u"] += 1
        p["l"] += len(u.lignes)
        p["c"] += len(ja_unite(E, u).replace("\n", ""))
        if u.voix is not None:
            p["v"].append(u.voix)
            p["b"][voix_b[u.voix]] += 1
    with open(os.path.join(dossier, "personnages.tsv"), "w", encoding="utf-8") as f:
        f.write("speaker\tunites\tlignes\tcaracteres\tunites_voisees\tvoix_min\tvoix_max\t"
                "champ_b_de_la_voix\n")
        for nom, p in sorted(pers.items(), key=lambda x: -x[1]["u"]):
            v = p["v"]
            f.write("%s\t%d\t%d\t%d\t%d\t%s\t%s\t%s\n" % (
                nom, p["u"], p["l"], p["c"], len(v), min(v) if v else "", max(v) if v else "",
                " ".join("%d:%d" % kv for kv in sorted(p["b"].items()))))
    meta = {"source_sha256": hashlib.sha256(brut).hexdigest(),
            "unites": len(unites), "pages": len(infos["pages"]),
            "lignes": sum(len(u.lignes) for u in unites),
            "lignes_nom": sum(1 for u in unites if u.nom_el is not None),
            "lots": len(lots), "ligne_exit_ecartee": infos["i_exit"] is not None,
            "jours_reconnus": infos.get("jours_entrees", 0),
            "outil": "pg_texte.py extraire"}
    with open(os.path.join(dossier, "extraction.json"), "w", encoding="utf-8") as f:
        json.dump(meta, f, ensure_ascii=False, indent=1)
    print("%d unités (%d pages, %d lignes de texte + %d lignes de nom) en %d lots dans %s"
          % (meta["unites"], meta["pages"], meta["lignes"], meta["lignes_nom"],
             len(lots), dscript))
    return 0


def lire_jsonl(chemin):
    out = []
    with open(chemin, encoding="utf-8") as f:
        for n, l in enumerate(f, 1):
            if l.strip():
                try:
                    out.append(json.loads(l))
                except json.JSONDecodeError as e:
                    raise Erreur("%s ligne %d : JSON invalide (%s)" % (chemin, n, e.msg))
    return out


def lire_travail(dossier):
    dscript = os.path.join(dossier, "script")
    res = {}
    for nom in sorted(os.listdir(dscript)):
        if nom.endswith(".jsonl"):
            for o in lire_jsonl(os.path.join(dscript, nom)):
                if o.get("id") in res:
                    raise Erreur("id en double : %s" % o.get("id"))
                res[o.get("id")] = o
    return res


def lire_glossaire(chemin):
    """glossaire.tsv : terme_ja ⇥ terme_en ⇥ catégorie ⇥ remarque ; seules les
    lignes dont terme_en est rempli comptent."""
    g = {}
    if not chemin:
        return g
    if not os.path.isfile(chemin):
        raise Erreur("glossaire introuvable : %s" % chemin)
    with open(chemin, encoding="utf-8") as f:
        for n, l in enumerate(f, 1):
            l = l.rstrip("\n")
            if not l or l.startswith("#") or (n == 1 and l.startswith(("terme_ja", "term_ja"))):
                continue
            ch = l.split("\t")
            if len(ch) >= 2 and ch[1].strip():
                g[ch[0].strip()] = ch[1].strip()
    return g


# --- Contrôle et codage d'une traduction ----------------------------------
def largeur(s):
    """Largeur affichée en demi-chasses (1 octet = 1, caractère de 2 octets
    = 2) ; « < » et « > » ouvrent et ferment un mot-clé sans avancer."""
    return len(s.encode("cp932", "replace")) - s.count("<") - s.count(">")


def couper(ligne, n):
    """Retour à la ligne par mots à n demi-chasses ; un mot-clé <…> n'est
    jamais coupé (les espaces répétées deviennent simples)."""
    out, cur = [], ""
    for m in re.findall(r"(?:<[^<>]*>|[^\s<])+", ligne) or [ligne]:
        essai_ = m if not cur else cur + " " + m
        if largeur(essai_) <= n or not cur:
            cur = essai_
        else:
            out.append(cur)
            cur = m
    out.append(cur)
    return out


def controler_unite(E, u, o, couper_n=None):
    """Rend (erreurs, lignes codées en page 932 ou None si non traduite)."""
    err = []
    en = o.get("en", "")
    ja = ja_unite(E, u)
    if "ja" in o and o.get("ja") != ja:
        err.append("« ja » modifié par rapport au script")
    if not en:
        return err, None
    kw_ja, kw_en = MOT_CLE.findall(ja), MOT_CLE.findall(en)
    if len(kw_ja) != len(kw_en):
        err.append("%d mots-clés <…> attendus, %d trouvés" % (len(kw_ja), len(kw_en)))
    reste = MOT_CLE.sub("", en)
    if "<" in reste or ">" in reste:
        err.append("< ou > hors d'un mot-clé (ou mot-clé sur deux lignes, ou imbriqué)")
    if any(not k.strip() for k in kw_en):
        err.append("mot-clé vide")
    codees = []
    for li in en.strip("\n").split("\n"):
        if not li.strip():
            err.append("ligne vide (le moteur l'ignorerait)")
            continue
        if "#" in li:
            err.append("« # » ouvrirait une commande")
        if "$" in li:
            err.append("« $ » est un caractère d'échappement du moteur")
        if any(ord(x) < 0x20 or ord(x) == 0x7f for x in li):
            err.append("caractère de contrôle")
        if li.startswith(CROCHET_G) and li.endswith(CROCHET_D):
            err.append("ligne de la forme 【…】 : serait prise pour un nom")
        try:
            li.encode("cp932")
        except UnicodeEncodeError as e:
            err.append("caractère hors page 932 : %r" % li[e.start:e.end])
            continue
        sautes = [x for x in li if len(x.encode("cp932")) == 1
                  and x.encode("cp932")[0] in OCTETS_SAUTES]
        if sautes:
            err.append("caractère que le moteur sauterait (octet 80, a0, fd à ff) : %r"
                       % "".join(sautes))
            continue
        morceaux = couper(li, couper_n) if couper_n else [li]
        for m in morceaux:
            if couper_n and MOT_CLE.sub("", m).count("<") + MOT_CLE.sub("", m).count(">"):
                err.append("--couper couperait un mot-clé")
            codees.append(m.encode("cp932"))
    return err, codees


OPTION_MAX = 40            # demi-chasses affichées par option de menu (style.md)
PONCTUATION_FINALE = ".!?"


def controler_options(u, o):
    """Options d'un menu (unité `choice` : invite puis une option par ligne,
    chaque ligne entière entre <>) : 40 demi-chasses affichées au plus
    (chevrons non comptés) et ponctuation finale (. ! ?, éventuellement
    suivie de ) ou de guillemets). Règle de style : une option de 41 ou 42
    tient encore dans la fenêtre (125 + 42 × 11 = 587)."""
    en = o.get("en", "")
    if not u.menu or not en:
        return []
    avis = []
    for k, li in enumerate(en.strip("\n").split("\n")[1:], 1):
        m = MOT_CLE.fullmatch(li.strip())
        if not m:
            avis.append("option %d : la ligne n'est pas entièrement entre <>" % k)
            continue
        opt = m.group(1)
        n = largeur(opt)
        if n > OPTION_MAX:
            avis.append("option %d : %d caractères affichés (%d au plus)" % (k, n, OPTION_MAX))
        fin = opt.rstrip().rstrip(")\"'")
        if not fin or fin[-1] not in PONCTUATION_FINALE:
            avis.append("option %d : pas de ponctuation finale (%s)" % (k, opt[-12:]))
    return avis


def avis_options(unites, ids, travail):
    res = []
    for u in unites:
        o = travail.get(ids[u.rang])
        if o:
            res += ["%s : %s" % (o["id"], x) for x in controler_options(u, o)]
    return res


def lignes_affichees(u, texte, premiere):
    """Lignes occupées par une unité (estimation à chasse fixe), la page ayant
    déjà « premiere » lignes au-dessus. Rend (nombre, lignes trop larges)."""
    n, longues = premiere, 0
    if u.nom_el is not None:
        n += 1
    for li in texte.split("\n"):
        maxi = COLONNES_PREMIERE if n == 0 else COLONNES_SUIVANTES
        if largeur(li) > maxi:
            longues += 1
        n += max(1, len(couper(li, maxi)))
    return n - premiere, longues


def preparer(chemin_scr, dossier, glossaire_chemin, couper_n):
    b = P.charger(chemin_scr)
    h = P.lire_entete(b)
    E, unites, infos = analyser(b, h)
    ids = {u.rang: id_unite(E, h, u) for u in unites}
    travail = lire_travail(dossier)
    gl = lire_glossaire(glossaire_chemin)
    erreurs = []
    attendus = set(ids.values())
    for i in travail:
        if i not in attendus:
            erreurs.append("%s : id inconnu du script" % i)
    manquants = sorted(attendus - set(travail))
    if manquants:
        erreurs.append("%d unités absentes des fichiers de travail (ex. %s)"
                       % (len(manquants), manquants[:3]))
    codage = {}
    for u in unites:
        o = travail.get(ids[u.rang])
        if o is None:
            continue
        if "ja" in o:
            if o.get("speaker", "") != u.speaker:
                erreurs.append("%s : « speaker » modifié" % o["id"])
        elif o.get("speaker", "") not in (u.speaker, gl.get(u.speaker, u.speaker)):
            # Traduction publiée : locuteur anglais (glossaire) ou d'origine.
            erreurs.append("%s : « speaker » différent du glossaire" % o["id"])
        e, lignes = controler_unite(E, u, o, couper_n)
        erreurs += ["%s : %s" % (o["id"], x) for x in e]
        if lignes is not None:
            codage[u.rang] = lignes
    invite_en = gl.get(INVITE_MENU) if INVITE_MENU else None
    if invite_en:
        for u in unites:
            o = travail.get(ids[u.rang]) or {}
            if u.menu and o.get("en") and o["en"].split("\n")[0] != invite_en:
                erreurs.append("%s : invite de menu différente du glossaire (« %s »)"
                               % (o["id"], invite_en))
    for nom, en in gl.items():
        try:
            en.encode("cp932")
        except UnicodeEncodeError:
            erreurs.append("glossaire : « %s » hors page 932" % en)
        if any(x in en for x in "#$<>"):
            erreurs.append("glossaire : « %s » contient # $ < ou >" % en)
    return b, h, E, unites, infos, ids, travail, gl, codage, erreurs


def controler(chemin_scr, dossier, glossaire_chemin=None, couper_n=None):
    b, h, E, unites, infos, ids, travail, gl, codage, erreurs = preparer(
        chemin_scr, dossier, glossaire_chemin, couper_n)
    faites = sum(1 for o in travail.values() if o.get("en"))
    print("%d unités, %d traduites, %d à faire" % (len(unites), faites, len(unites) - faites))
    noms = sorted({u.speaker for u in unites if u.speaker})
    print("locuteurs : %d, dont %d traduits par le glossaire"
          % (len(noms), sum(1 for n in noms if n in gl)))
    # Estimation d'encombrement des pages traduites (police à chasse fixe).
    trop, longues = [], 0
    for page, i_fin in infos["pages"]:
        if not any(travail.get(ids[u.rang], {}).get("en") for u in page):
            continue
        n = 0
        for u in page:
            o = travail.get(ids[u.rang], {})
            texte = o.get("en") or ja_unite(E, u)
            if couper_n and o.get("en"):
                texte = "\n".join(m for li in texte.split("\n") for m in couper(li, couper_n))
            k, lg = lignes_affichees(u, texte, n)
            n += k
            longues += lg
        if n > LIGNES_PAR_PAGE:
            trop.append(ids[page[0].rang])
    print("estimation, 11 px par demi-chasse, bord à %d px : %d pages traduites au-delà de "
          "%d lignes, %d lignes plus larges que la fenêtre%s"
          % (BORD_DROIT, len(trop), LIGNES_PAR_PAGE, longues,
             (" (ex. %s)" % trop[:5]) if trop else ""))
    options = avis_options(unites, ids, travail)
    print("options de menu : %d unités de menu, %d problème(s) (%d caractères affichés au plus, "
          "ponctuation finale)" % (sum(1 for u in unites if u.menu), len(options), OPTION_MAX))
    erreurs = erreurs + options
    for x in erreurs[:200]:
        print("  ERREUR " + x)
    if len(erreurs) > 200:
        print("  … %d erreurs en tout" % len(erreurs))
    return 1 if erreurs else 0


# --- Réinjection ---------------------------------------------------------
def construire(b, h, E, unites, gl, codage):
    """Rebâtit le fichier : code avec texte remplacé, puis en-tête recalculé
    (décalages des étiquettes, de table64 et taille du code). Les cibles de
    saut des commandes sont des numéros d'étiquette : elles ne changent pas."""
    cs = h["debut_code"]
    par_premier = {u.premier: u for u in unites}
    code = bytearray()
    nouv = {}                       # indice d'élément -> nouveau décalage
    i = 0
    while i < len(E):
        u = par_premier.get(i)
        nouv[i] = len(code)
        if u is None:
            code += b[E[i][0]:E[i][1]]
            i += 1
            continue
        if u.nom_el is not None:
            if u.speaker in gl:
                code += (CROCHET_G + gl[u.speaker] + CROCHET_D).encode("cp932") + b"\0"
            else:
                code += b[E[u.nom_el][0]:E[u.nom_el][1]]
        lignes = codage.get(u.rang)
        if lignes is None:
            for j in u.lignes:
                code += b[E[j][0]:E[j][1]]
        else:
            for li in lignes:
                code += li + b"\0"
        i = u.dernier + 1
    out = bytearray(b[:cs])
    zones = {nom: (d, f) for d, f, nom in h["zones"]}
    pos = {e[0]: i for i, e in enumerate(E)}
    d, _ = zones["étiquettes"]
    for n, (o, suivi) in enumerate(h["etiquettes"]):
        struct.pack_into("<ii", out, d + 8 * n, nouv[pos[cs + o]], suivi)
    d, _ = zones["table64"]
    for n, o in enumerate(h["table64"]):
        struct.pack_into("<i", out, d + 4 * n, nouv[pos[cs + o]])
    # Champ d'en-tête 0x74 : entrée de l'écran titre (lu en
    # 0x401b3b, ajouté au début du code en 0x401b43).
    struct.pack_into("<i", out, OFF_CHAMP_74, nouv[pos[cs + h["champ_74"]]])
    d, _ = zones["taille_code"]
    struct.pack_into("<i", out, d, len(code))
    return bytes(out) + bytes(code)


def garder_original(chemin_origine, sortie):
    """Refuse une sortie qui serait le script d'origine (lien, casse, même
    fichier) ou qui tomberait dans le dossier du jeu ou un sous-dossier."""
    if os.path.exists(sortie) and os.path.samefile(sortie, chemin_origine):
        raise Erreur("la sortie ne peut pas remplacer le script d'origine")
    jeu = os.path.dirname(os.path.realpath(chemin_origine))
    d = os.path.dirname(os.path.realpath(sortie))
    while True:
        if os.path.exists(d) and os.path.samefile(d, jeu):
            raise Erreur("pas d'écriture dans le dossier du jeu : choisir une sortie ailleurs")
        parent = os.path.dirname(d)
        if parent == d:
            return
        d = parent


def ecrire_scr(chemin_origine, donnees, sortie):
    garder_original(chemin_origine, sortie)
    with open(chemin_origine, "rb") as f:
        inverse = f.read(4) != b"\x49\x00\x90\x00"
    if inverse:
        donnees = bytes(x ^ 0xFF for x in donnees)
    with open(sortie, "wb") as f:
        f.write(donnees)


def reinjecter(chemin_scr, dossier, sortie, glossaire_chemin=None, couper_n=None):
    b, h, E, unites, infos, ids, travail, gl, codage, erreurs = preparer(
        chemin_scr, dossier, glossaire_chemin, couper_n)
    if erreurs:
        for x in erreurs[:50]:
            print("  ERREUR " + x)
        print("%d erreur(s) : rien n'est écrit" % len(erreurs))
        return 1
    for x in avis_options(unites, ids, travail)[:50]:
        print("  AVERTISSEMENT " + x)
    nouveau = construire(b, h, E, unites, gl, codage)
    ecrire_scr(chemin_scr, nouveau, sortie)
    print("%d unités traduites sur %d ; %d octets (origine %d) écrits dans %s"
          % (len(codage), len(unites), len(nouveau), len(b), sortie))
    return 1 if comparer_donnees(b, nouveau) else 0


# --- Comparaison structurelle ---------------------------------------------
def signature(b):
    h = P.lire_entete(b)
    E = P.parcourir(b, h)
    cs = h["debut_code"]
    pos = {e[0]: i for i, e in enumerate(E)}
    rang_cmd, n = [], 0
    for e in E:
        rang_cmd.append(n)
        if e[2] == "cmd":
            n += 1

    def sig(o):
        i = pos.get(cs + o)
        return ("HORS_ELEMENT", o) if i is None else (rang_cmd[i], E[i][2])
    kw, n = [], 0
    for e in E:
        if e[2] == "texte":
            n += e[3][0].count(b"<")
        elif e[2] == "cmd" and e[3][0] in (0x16, 0x18):
            if e[3][0] == 0x18:
                items = [v for k, v in e[3][1] if k == "item"]
                if items and all(it[0] == 0 for it in items):
                    kw.append((n, len(items)))
            n = 0
    return {"h": h, "cmds": [e[3] for e in E if e[2] == "cmd"],
            "etiq": [(sig(o), s) for o, s in h["etiquettes"]],
            "t64": [sig(o) for o in h["table64"]], "c74": sig(h["champ_74"]),
            "autres": [e for e in E if e[2] not in ("cmd", "texte")], "kw": kw,
            "textes": sum(1 for e in E if e[2] == "texte")}


def comparer_donnees(b1, b2):
    """Même structure ? Commandes identiques et dans le même ordre, chaque
    étiquette et entrée de table64 devant la même commande (ou la même ligne
    de début d'unité), mêmes zones d'en-tête hors décalages, mots-clés en
    nombre égal aux éléments de chaque choix."""
    s1, s2 = signature(b1), signature(b2)
    pb = []
    h1, h2 = s1["h"], s2["h"]
    def sans74(b, z):
        x = bytearray(b[z[0]:z[1]])
        if z[0] <= OFF_CHAMP_74 < z[1]:
            x[OFF_CHAMP_74 - z[0]:OFF_CHAMP_74 - z[0] + 4] = b"\0\0\0\0"
        return bytes(x)
    for z1, z2 in zip(h1["zones"], h2["zones"]):
        if z1[2] in ("étiquettes", "table64", "taille_code"):
            continue
        if z1[2] != z2[2] or sans74(b1, z1) != sans74(b2, z2):
            pb.append("zone d'en-tête « %s » différente" % z1[2])
    if s1["c74"] != s2["c74"]:
        pb.append("le champ d'en-tête 0x74 ne désigne plus le même endroit")
    if len(h1["zones"]) != len(h2["zones"]):
        pb.append("en-têtes de forme différente")
    if s2["autres"]:
        pb.append("%d octets ignorés ou erreurs dans le nouveau code" % len(s2["autres"]))
    if s1["cmds"] != s2["cmds"]:
        pb.append("commandes différentes ou dans un autre ordre")
    if s1["etiq"] != s2["etiq"]:
        pb.append("%d étiquettes ne désignent plus le même endroit"
                  % sum(1 for x, y in zip(s1["etiq"], s2["etiq"]) if x != y))
    if s1["t64"] != s2["t64"]:
        pb.append("table64 ne désigne plus les mêmes endroits")
    mauvais = [x for x in s2["kw"] if x[0] != x[1]]
    if mauvais or len(s1["kw"]) != len(s2["kw"]):
        pb.append("%d choix dont le nombre de mots-clés ne correspond plus" % len(mauvais))
    print("comparaison : %d commandes %s, %d étiquettes, %d entrées de table64 et le champ 0x74 %s, "
          "%d choix à mots-clés %s ; lignes de texte %d -> %d ; taille %d -> %d"
          % (len(s2["cmds"]), "identiques et dans le même ordre" if s1["cmds"] == s2["cmds"]
             else "DIFFÉRENTES", len(s2["etiq"]), len(s2["t64"]),
             "au même endroit" if s1["etiq"] == s2["etiq"] and s1["t64"] == s2["t64"]
             and s1["c74"] == s2["c74"] else "DÉPLACÉES", len(s2["kw"]), "cohérents" if not mauvais else "INCOHÉRENTS",
             s1["textes"], s2["textes"], len(b1), len(b2)))
    for x in pb:
        print("  PROBLÈME " + x)
    return pb


# --- Flot du script autour des choix (pour les traducteurs) ---------------
def texte_test(args):
    """Texte d'un test sauf_si : (condition, saut pris quand elle est fausse)."""
    dv = dict(args)
    conds = []
    for n, (x, o, y) in [(n, v) for n, v in args if n == "cond"]:
        oc = P.OPS_COMP.get(o[1], "?") if o[0] in ("op", "imm") else P.texte_valeur(o)
        conds.append("%s %s %s" % (P.texte_valeur(x), oc, P.texte_valeur(y)))
    m = dv["mode"][1] if dv["mode"][0] in ("op", "imm") else 0
    if m == 6:
        return " ou ".join(conds)
    if m == 5:
        return " et ".join(conds)
    return conds[0] if conds else "?"


class Flot:
    """Graphe des unités : qui suit qui à l'écran, à travers sauts, appels,
    retours et choix. Les conditions ne sont pas évaluées : chaque test
    sauf_si donne deux chemins, notés avec leur condition."""

    def __init__(self, E, h, unites, infos):
        self.E, self.h, self.cs = E, h, h["debut_code"]
        self.pos = {e[0]: i for i, e in enumerate(E)}
        self.par_premier = {u.premier: u for u in unites}
        self.boucle = infos.get("boucle")
        self.i_exit = infos.get("i_exit")
        # Sous-programmes : éléments atteints depuis chaque cible d'appel
        # (appels imbriqués enjambés), pour savoir où revient un « retour ».
        self.appelants = defaultdict(set)       # élément retour -> appels
        cibles = defaultdict(list)
        for i, (d, f, g, c) in enumerate(E):
            if g == "cmd" and c[0] == 0x06:
                cibles[self.L(dict(c[1])["cible"])].append(i)
        for t, sites in cibles.items():
            vus, pile = set(), [t]
            while pile:
                x = pile.pop()
                if x in vus or x >= len(E):
                    continue
                vus.add(x)
                d, f, g, c = E[x]
                if g == "cmd" and c[0] == 0x07:
                    self.appelants[x].update(sites)
                    continue
                if g == "cmd" and c[0] == 0x06:
                    pile.append(x + 1)
                    continue
                pile.extend(successeurs(E, self.L, x))

    def L(self, n):
        return self.pos[self.cs + self.h["etiquettes"][n][0]]

    def suivants(self, depart):
        """Premières unités (ou fins) atteintes depuis l'élément depart
        inclus. Rend {cible: (conditions, genre)} ; cible = indice d'élément
        de début d'unité, ou ("choix", i), ("boucle",), ("fin",). Les
        conditions d'une cible sont celles communes à tous les chemins qui y
        mènent (un test dont les deux issues y mènent disparaît)."""
        E = self.E
        res = {}
        etat = {}                       # (i, pile) -> conditions déjà vues

        def noter(cible, conds, genre):
            if cible in res:
                c0, g0 = res[cible]
                res[cible] = (c0 & conds, g0 | genre)
            else:
                res[cible] = (conds, genre)

        file = [(depart, (), frozenset(), frozenset())]
        n = 0
        while file and n < 50000:
            n += 1
            i, pile, conds, genre = file.pop(0)
            cle = (i, pile)
            if cle in etat:
                if etat[cle] <= conds:
                    continue
                conds = etat[cle] & conds
            etat[cle] = conds
            if i >= len(E) or i == self.i_exit:
                noter(("fin",), conds, genre)
                continue
            if self.boucle and self.boucle[0] <= i < self.boucle[1] and i != depart:
                noter(("boucle",), conds, genre)
                continue
            d, f, g, c = E[i]
            if g == "texte":
                if i in self.par_premier:
                    noter(i, conds, genre)
                else:
                    file.append((i + 1, pile, conds, genre))
                continue
            op, args = c
            if op == 0x18:
                noter(("choix", i), conds, genre)
                continue
            if op == 0x07:
                if pile:
                    file.append((pile[-1], pile[:-1], conds, genre | {"retour"}))
                elif self.appelants.get(i):
                    for a in sorted(self.appelants[i]):
                        file.append((a + 1, (), conds, genre | {"retour"}))
                else:
                    noter(("fin",), conds, genre)
                continue
            if op == 0x06:
                if len(pile) < 10:
                    file.append((self.L(dict(args)["cible"]), pile + (i + 1,), conds,
                                 genre | {"appel"}))
                continue
            if op == 0x02:
                file.append((self.L(dict(args)["cible"][1]), pile, conds, genre | {"saut"}))
                continue
            if op == 0x04:
                t = texte_test(args)
                file.append((i + 1, pile, conds | {"si " + t}, genre))
                file.append((self.L(dict(args)["cible"][1]), pile,
                             conds | {"si non (" + t + ")"}, genre | {"saut"}))
                continue
            file.append((i + 1, pile, conds, genre))
        return {k: (tuple(sorted(c)), g) for k, (c, g) in res.items()}

    def options(self, i_choix):
        """Options d'un choix : [(rang, étiquette)] ; le délai éventuel en
        dernier avec le rang « délai »."""
        args = self.E[i_choix][3][1]
        r = [(k, v[1][1]) for k, (n, v) in enumerate(
            [(n, v) for n, v in args if n == "item"], 1)]
        v1 = dict(args)["v1"]
        if v1 != ("imm", -1):
            r.append(("délai", v1[1]))
        return r


def ecrire_flot(chemin_scr, dossier):
    """Écrit flot/<lot>.md : choix et destinations de chaque option, ruptures
    de l'ordre du fichier, troncs communs, unités conditionnelles. Ne lit les
    fichiers script/*.jsonl que pour vérifier que les lots correspondent."""
    b = P.charger(chemin_scr)
    h = P.lire_entete(b)
    E, unites, infos = analyser(b, h)
    lots = faire_lots(unites)
    dscript = os.path.join(dossier, "script")
    for nom, lot in lots:
        chemin = os.path.join(dscript, nom + ".jsonl")
        if not os.path.isfile(chemin):
            raise Erreur("lot %s absent de %s : extraction à refaire ?" % (nom, dscript))
        ids_f = [o.get("id") for o in lire_jsonl(chemin)]
        if ids_f != [id_unite(E, h, u) for u in lot]:
            raise Erreur("le lot %s ne correspond plus au script" % nom)
    F = Flot(E, h, unites, infos)
    uid = {u.premier: id_unite(E, h, u) for u in unites}
    premier_de = {v: k for k, v in uid.items()}
    lot_de = {}
    for nom, lot in lots:
        for u in lot:
            lot_de[u.premier] = nom
    par_premier = F.par_premier

    def nom_cible(c):
        if isinstance(c, int):
            return uid[c]
        if c[0] == "choix":
            return "choix 0x%05x" % (E[c[1]][0] - F.cs)
        return {"boucle": "boucle principale (jour suivant)", "fin": "fin"}[c[0]]

    # Successeurs de chaque unité, choix développés.
    succ = {}
    choix_de = {}                       # élément choix -> unité qui le précède
    for u in unites:
        s = F.suivants(u.dernier + 1)
        succ[u.premier] = s
        for c in s:
            if not isinstance(c, int) and c[0] == "choix":
                choix_de.setdefault(c[1], u)
    dest_options = {}
    for ic in sorted({c[1] for s in succ.values() for c in s
                      if not isinstance(c, int) and c[0] == "choix"}):
        dest_options[ic] = [(k, F.suivants(F.L(lab))) for k, lab in F.options(ic)]

    def succ_unites(p):
        out = {}
        for c, v in succ[p].items():
            if isinstance(c, int):
                out.setdefault(c, v)
            elif c[0] == "choix":
                for k, s in dest_options[c[1]]:
                    for c2, v2 in s.items():
                        if isinstance(c2, int):
                            out.setdefault(c2, (v2[0], v2[1] | {"choix"}))
        return out

    # Arêtes entrantes : (origine, conditions).
    entrantes = defaultdict(list)
    for u in unites:
        for c, (conds, genre) in succ_unites(u.premier).items():
            entrantes[c].append((uid[u.premier], conds))
    for k, e, route in infos.get("entrees", []):
        for c, (conds, genre) in F.suivants(e).items():
            if isinstance(c, int):
                cond = ("g[0] == %d" % k,) + (("route %s" % route,) if route else ())
                entrantes[c].append(("répartiteur", cond + conds))

    def parcours(departs, limite=4000):
        """BFS sur les unités : ordre de visite et parents."""
        ordre, parent, dist = [], {}, {}
        file = [(d, None, 0) for d in departs]
        while file and len(ordre) < limite:
            x, p, n = file.pop(0)
            if x in parent:
                continue
            parent[x], dist[x] = p, n
            ordre.append(x)
            for c in sorted(succ_unites(x)):
                if c not in parent:
                    file.append((c, x, n + 1))
        return ordre, parent, dist

    def branche(ic):
        """Pour chaque option : première unité, dernière unité propre, et
        jonction commune."""
        opts = [(k, sorted(c for c in s if isinstance(c, int)),
                 [nom_cible(c) for c in s if not isinstance(c, int)])
                for k, s in dest_options[ic]]
        parcs = [parcours(premiers) for k, premiers, autres in opts]
        jonction = None
        if len(opts) > 1:
            # Jonction : l'unité atteinte par toutes les options (à défaut par
            # au moins deux) au plus près de chacune (plus petite distance
            # maximale, puis plus petite somme).
            for mini in (len(opts), 2):
                cand = []
                for x in parcs[0][2].keys() | set().union(*(p[2] for p in parcs[1:])):
                    ds = [p[2][x] for p in parcs if x in p[2]]
                    if len(ds) >= mini:
                        cand.append((max(ds), sum(ds), x))
                if cand:
                    jonction = min(cand)[2]
                    break
        lignes = []
        for (k, premiers, autres), (ordre, parent, dist) in zip(opts, parcs):
            derniere = None
            if jonction is not None and jonction in parent:
                p = parent[jonction]
                derniere = p
            lignes.append((k, premiers, autres, derniere))
        return lignes, jonction

    # Mots-clés de chaque choix, dans l'ordre.
    def textes_options(ic):
        u = choix_de.get(ic)
        if u is None or not u.kw:
            return {}
        return {k: m for k, m in enumerate(MOT_CLE.findall(ja_unite(E, u)), 1)}

    def cel(x):
        return str(x).replace("|", "\\|").replace("\n", " ")

    stats = Counter()
    sans_dest = []

    def ecrire_choix(ic, titre, ref):
        tex = textes_options(ic)
        br, jonction = branche(ic)
        stats["choix"] += 1
        out = ["### " + titre, "",
               "| option | texte | mène à | dernière unité propre | autres |",
               "|---|---|---|---|---|"]
        for k, premiers, autres, derniere in br:
            stats["options"] += 1
            if not premiers and not autres:
                sans_dest.append((titre, k))
            if jonction is not None and jonction in premiers:
                d = "(aucune : va droit au tronc)"
            elif derniere is None:
                d = "—"
            else:
                d = ref(derniere)
            out.append("| %s | %s | %s | %s | %s |" % (
                k, cel(tex.get(k, "")), ", ".join(ref(x) for x in premiers) or "—",
                d, cel(", ".join(autres))))
        out += ["", "Tronc commun : %s" % (ref(jonction) if jonction is not None
                                           else "aucune jonction trouvée"), ""]
        if jonction is not None:
            stats["choix_avec_jonction"] += 1
        return out

    dflot = os.path.join(dossier, "flot")
    os.makedirs(dflot, exist_ok=True)
    for nom in os.listdir(dflot):
        if nom.endswith(".md"):
            os.remove(os.path.join(dflot, nom))
    for nom, lot in lots:
        lignes = ["# Flot du lot %s" % nom, "",
                  "Généré par `pg_texte.py flot` ; voir translation/README.md. Identifiants : "
                  "ceux de `script/`. Un identifiant suivi de [lot] est dans un autre lot.", ""]

        def ref(x):
            if not isinstance(x, int):
                return nom_cible(x)
            return uid[x] + ("" if lot_de[x] == nom else " [%s]" % lot_de[x])
        # 1. Choix
        choix_lot = sorted({ic for u in lot for c in succ[u.premier]
                            if not isinstance(c, int) and c[0] == "choix"
                            for ic in [c[1]] if choix_de.get(ic) is u and u.kw})
        lignes += ["## Choix", ""]
        if not choix_lot:
            lignes += ["(aucun)", ""]
        for ic in choix_lot:
            u = choix_de[ic]
            genre = "menu" if u.menu else "mots-clés"
            lignes += ecrire_choix(ic, "%s (%s, choix 0x%05x)" % (
                uid[u.premier], genre, E[ic][0] - F.cs), ref)
        # 2. Ruptures de l'ordre du fichier
        lignes += ["## Ruptures de l'ordre du fichier", "",
                   "Unités dont la suivante à l'écran n'est pas la suivante du fichier "
                   "(les unités suivies d'un choix sont dans la section Choix).", "",
                   "| unité | suivante(s) à l'écran | comment | condition |", "|---|---|---|---|"]
        n_rupt = 0
        rang_suiv = {u.rang: u for u in unites}
        for u in lot:
            s = succ[u.premier]
            if any(not isinstance(c, int) and c[0] == "choix" for c in s):
                continue
            suiv_fichier = rang_suiv.get(u.rang + 1)
            if set(s) == {suiv_fichier.premier if suiv_fichier else ("fin",)}:
                continue
            for c, (conds, genre) in sorted(s.items(), key=lambda kv: str(kv[0])):
                comment = ", ".join(sorted(genre - {"choix"})) or "suite"
                lignes.append("| %s | %s | %s | %s |" % (
                    uid[u.premier], ref(c), comment, cel(" ; ".join(conds)) or "—"))
            n_rupt += 1
        stats["ruptures"] += n_rupt
        if not n_rupt:
            lignes.append("| (aucune) | | | |")
        # 3. Troncs communs et unités conditionnelles
        lignes += ["", "## Troncs communs (atteints par plusieurs chemins)", "",
                   "La première réplique doit convenir après chacun des chemins.", "",
                   "| unité | atteinte depuis |", "|---|---|"]
        n_t = 0
        for u in lot:
            orig = sorted({o for o, c in entrantes.get(u.premier, [])})
            if len(orig) >= 2:
                n_t += 1
                lignes.append("| %s | %s |" % (uid[u.premier], ", ".join(
                    o if o == "répartiteur" else ref(premier_de[o])
                    for o in orig[:12]) + (" … (%d)" % len(orig) if len(orig) > 12 else "")))
        stats["troncs"] += n_t
        if not n_t:
            lignes.append("| (aucune) | |")
        lignes += ["", "## Unités conditionnelles", "",
                   "Toutes les arrivées passent par un test sur une variable.", "",
                   "| unité | test(s) |", "|---|---|"]
        n_c = 0
        for u in lot:
            ent = entrantes.get(u.premier, [])
            if ent and all(c for o, c in ent):
                n_c += 1
                tests = sorted({" ; ".join(c) for o, c in ent})
                lignes.append("| %s | %s |" % (uid[u.premier], cel(" / ".join(tests[:4])) +
                                                (" …" if len(tests) > 4 else "")))
        stats["conditionnelles"] += n_c
        if not n_c:
            lignes.append("| (aucune) | |")
        with open(os.path.join(dflot, nom + ".md"), "w", encoding="utf-8") as f:
            f.write("\n".join(lignes) + "\n")
    # Choix sans mots-clés (écran titre, carte) : hors des lots.
    autres_choix = sorted(ic for ic in dest_options
                          if not (choix_de.get(ic) is not None and choix_de[ic].kw))
    lignes = ["# Choix sans texte (écran titre, carte)", "",
              "Ces choix n'ont ni mot-clé ni réplique : options graphiques. "
              "Destinations données pour mémoire.", ""]
    for ic in autres_choix:
        lignes += ecrire_choix(ic, "choix 0x%05x (type %s)" % (
            E[ic][0] - F.cs, dict(E[ic][3][1])["type"]),
            lambda x: nom_cible(x) if not isinstance(x, int) else uid[x] + " [%s]" % lot_de[x])
    with open(os.path.join(dflot, "_titre-et-carte.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(lignes) + "\n")
    print("flot : %d choix (%d options, %d avec tronc commun), %d unités en rupture "
          "d'ordre, %d troncs communs, %d unités conditionnelles ; %d lots dans %s"
          % (stats["choix"], stats["options"], stats["choix_avec_jonction"], stats["ruptures"],
             stats["troncs"], stats["conditionnelles"], len(lots), dflot))
    if sans_dest:
        print("  OPTIONS SANS DESTINATION : %s" % sans_dest[:20])
    return 1 if sans_dest else 0


# --- Essais ---------------------------------------------------------------
def essai(chemin_scr, sortie, mode, dossier_jeu=None):
    """identite : chaque unité « traduite » par son propre japonais et chaque
    nom par lui-même (chemin de codage complet) ; doit redonner le fichier.
    longueurs : texte factice ASCII (plus court et sur une ligne pour un tiers
    des unités, plus long avec une ligne de plus pour un autre tiers, autant de
    lignes de longueurs différentes pour le dernier), noms factices de
    longueurs variées ; mots-clés conservés dans l'ordre."""
    b = P.charger(chemin_scr)
    h = P.lire_entete(b)
    E, unites, infos = analyser(b, h)
    noms = sorted({u.speaker for u in unites if u.speaker})
    gl = {n: (n if mode == "identite" else ("N%d" % k if k % 2 else "Speaker-%d-long" % k))
          for k, n in enumerate(noms)}
    codage = {}
    for u in unites:
        ja = ja_unite(E, u)
        if mode == "identite":
            en = ja
        else:
            nl, taille, r = len(u.lignes), len(ja), u.rang % 3
            if r == 0:
                n_l, long_l = 1, max(1, taille // 4)
            elif r == 1:
                n_l, long_l = nl + 1, taille + 7
            else:
                n_l, long_l = nl, max(2, taille * 2 // nl - 1)
            lignes = []
            for j in range(n_l):
                mots = []
                while len(" ".join(mots)) < long_l:
                    mots.append("w%d" % ((u.rang + j + len(mots)) % 97))
                lignes.append(" ".join(mots)[:long_l].strip() or "w")
            for j in range(len(MOT_CLE.findall(ja))):
                lignes[j % n_l] += " <kw%d>" % j
            en = "\n".join(lignes)
        e, lignes = controler_unite(E, u, {"ja": ja, "en": en})
        if e:
            raise Erreur("%s : %s" % (id_unite(E, h, u), e))
        codage[u.rang] = lignes
    nouveau = construire(b, h, E, unites, gl, codage)
    ecrire_scr(chemin_scr, nouveau, sortie)
    print("essai %s : %d unités réinjectées, %d octets (origine %d) -> %s"
          % (mode, len(codage), len(nouveau), len(b), sortie))
    if mode == "identite":
        ok = nouveau == b
        print("identique à l'original octet pour octet : %s" % ("oui" if ok else "NON"))
        return 0 if ok else 1
    pb = comparer_donnees(b, nouveau)
    if dossier_jeu:
        print("pg_script.verifier sur le résultat :")
        if P.verifier(nouveau, P.lire_entete(nouveau), dossier_jeu):
            pb = pb + ["pg_script.verifier"]
    return 1 if pb else 0


def ecrire_rejeu(chemin_scr, dossier, sortie):
    """Liste, par scène à revoir (entrée de table64), des unités affichées
    (calcul de `scenes_rejeu`), avec le lot et le champ `replay` actuel des
    fichiers de travail, qui ne sont pas modifiés."""
    b = P.charger(chemin_scr)
    h = P.lire_entete(b)
    E, unites, infos = analyser(b, h)
    scenes = scenes_rejeu(E, h)
    lot_de, replay_de = {}, {}
    dscript = os.path.join(dossier, "script")
    for nom in sorted(os.listdir(dscript)):
        if nom.endswith(".jsonl"):
            for o in lire_jsonl(os.path.join(dscript, nom)):
                lot_de[o["id"]] = nom[:-6]
                replay_de[o["id"]] = o.get("replay")
    lignes, par_scene = [], defaultdict(int)
    for u in unites:
        for n in sorted(scenes.get(u.premier, ())):
            i = id_unite(E, h, u)
            par_scene[n] += 1
            r = replay_de.get(i)
            lignes.append((n, "%05x" % h["table64"][n], i, lot_de.get(i, "?"),
                           "" if r is None else str(r), "oui" if r is not None else "non"))
    lignes.sort(key=lambda x: (x[0], x[2]))
    marquees = {x[2] for x in lignes}
    avant = sum(1 for r in replay_de.values() if r is not None)
    absentes = sum(1 for i in marquees if replay_de.get(i) is None)
    with open(sortie, "w", encoding="utf-8") as f:
        f.write("# Unités affichées par chaque scène à revoir (table64, r[0] = 3), flot "
                "suivi à travers sauts, choix et appels jusqu'à fin_rejeu.\n")
        f.write("# %d scènes, %d lignes, %d unités distinctes ; champ replay actuel des "
                "lots : %d unités ; %d unités rejouables absentes du champ.\n"
                % (len(h["table64"]), len(lignes), len(marquees), avant, absentes))
        f.write("scene\tentree\tid\tlot\treplay_actuel\tdeja_marquee\n")
        for x in lignes:
            f.write("\t".join(str(v) for v in x) + "\n")
    vides = [n for n in range(len(h["table64"])) if not par_scene[n]]
    print("%d scènes, %d unités distinctes rejouables (champ replay actuel : %d) ; "
          "%d absentes du champ ; %d lignes écrites dans %s%s"
          % (len(h["table64"]), len(marquees), avant, absentes, len(lignes), sortie,
             (" ; scènes sans texte : %s" % vides) if vides else ""))
    return 0


# --- Traduction publiée ------------------------------------------------------
ENTETE_CHAINES = "# PRIME GIRL: English strings of the executable (id<TAB>text; \\n \\t \\\\ escaped)\n"
ENTETE_IMAGES = ("# PRIME GIRL: English text of the remade text images\n"
                 "# image rank<TAB>key<TAB>text (\\n = line break); read by outils/pg_images.py\n")


def rang_id(i):
    """Rang d'unité (décimal) d'un identifiant OOOOO_RRRRR."""
    m = re.fullmatch(r"[0-9a-f]{5}_(\d{5})", i or "")
    if not m:
        raise Erreur("identifiant invalide : %r" % i)
    return int(m.group(1))


def lire_plages(chemin):
    """Liste de plages : premier_id ⇥ dernier_id par ligne, bornes comprises
    (comparées par rang d'unité) ; « # » commente, la ligne d'en-tête
    « first_id » est ignorée."""
    plages = []
    with open(chemin, encoding="utf-8") as f:
        for n, l in enumerate(f, 1):
            l = l.rstrip("\n")
            if not l.strip() or l.startswith("#") or l.startswith("first_id"):
                continue
            ch = l.split("\t")
            if len(ch) < 2:
                raise Erreur("%s ligne %d : deux identifiants attendus" % (chemin, n))
            a, z = rang_id(ch[0].strip()), rang_id(ch[1].strip())
            if z < a:
                raise Erreur("%s ligne %d : plage à l'envers" % (chemin, n))
            plages.append((a, z))
    plages.sort()
    for p, q in zip(plages, plages[1:]):
        if q[0] <= p[1]:
            raise Erreur("plages qui se chevauchent : rangs %d et %d" % (p[0], q[0]))
    return plages


def dans_plages(plages, i):
    r = rang_id(i)
    return any(a <= r <= z for a, z in plages)


DATE_ZIP = (1980, 1, 1, 0, 0, 0)


def ecrire_zip(chemin, fichiers):
    """Archive zip reproductible (dates fixes, ordre trié, deflate) : même
    contenu, mêmes octets. fichiers : {nom: texte}."""
    import zipfile
    tmp = chemin + ".tmp"
    with zipfile.ZipFile(tmp, "w") as z:
        for nom in sorted(fichiers):
            info = zipfile.ZipInfo(nom, date_time=DATE_ZIP)
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            z.writestr(info, fichiers[nom].encode("utf-8"), compresslevel=9)
    os.replace(tmp, chemin)


def exporter(dossier, sortie, glossaire_chemin, chaines=None, images=None, archive=None):
    """Écrit la traduction publiable : script/<lot>.jsonl avec id, locuteur
    (anglais, par le glossaire), en et, s'il y a lieu, unused ; aucune note
    et aucun texte japonais du script. Avec --archive PLAGES.tsv, les unités
    de ces plages sont écrites à part, dans <sortie>/<nom de PLAGES>.zip
    (<lot>.jsonl, même format), que fusionner et pg_construire.py lisent
    d'eux-mêmes. Chaînes de l'exécutable et textes des images : anglais
    seul."""
    if not glossaire_chemin:
        raise Erreur("--glossaire est obligatoire")
    gl = lire_glossaire(glossaire_chemin)
    plages = lire_plages(archive) if archive else []
    dscript = os.path.join(dossier, "script")
    dsortie = os.path.join(sortie, "script")
    os.makedirs(dsortie, exist_ok=True)
    for nom in os.listdir(dsortie):
        if nom.endswith(".jsonl"):
            os.remove(os.path.join(dsortie, nom))
    n = vides = n_archive = 0
    dans_archive = {}
    for nom in sorted(os.listdir(dscript)):
        if not nom.endswith(".jsonl"):
            continue
        clair, a_part = [], []
        for o in lire_jsonl(os.path.join(dscript, nom)):
            sp = o.get("speaker", "")
            if sp and sp not in gl:
                raise Erreur("%s : locuteur absent du glossaire" % o["id"])
            e = {"id": o["id"], "speaker": gl.get(sp, sp), "en": o.get("en", "")}
            if o.get("unused"):
                e["unused"] = o["unused"]
            vides += not e["en"]
            (a_part if plages and dans_plages(plages, o["id"]) else clair).append(
                json.dumps(e, ensure_ascii=False))
            n += 1
        if clair:
            with open(os.path.join(dsortie, nom), "w", encoding="utf-8", newline="\n") as f:
                f.write("\n".join(clair) + "\n")
        if a_part:
            dans_archive[nom] = "\n".join(a_part) + "\n"
            n_archive += len(a_part)
    if archive:
        nom_zip = os.path.splitext(os.path.basename(archive))[0] + ".zip"
        ecrire_zip(os.path.join(sortie, nom_zip), dans_archive)
    # Glossaire bilingue : terme japonais, anglais, catégorie (les remarques
    # de travail restent privées). Sert aussi à la réinjection (locuteurs,
    # invite des menus).
    categories = {"terme": "term", "personnage": "character", "figurant": "side character",
                  "lieu": "place", "nom de famille": "family name", "surnom": "nickname",
                  "nom": "name", "interface": "interface"}
    with open(glossaire_chemin, encoding="utf-8") as src, \
            open(os.path.join(sortie, "glossary.tsv"), "w", encoding="utf-8", newline="\n") as f:
        f.write("term_ja\tterm_en\tcategory\n")
        for n_l, l in enumerate(src, 1):
            ch = l.rstrip("\n").split("\t")
            if n_l == 1 or l.startswith("#") or len(ch) < 2 or not ch[1].strip():
                continue
            cat = ch[2].strip() if len(ch) > 2 else ""
            f.write("%s\t%s\t%s\n" % (ch[0].strip(), ch[1].strip(), categories.get(cat, cat)))
    if chaines:
        with open(os.path.join(sortie, "strings.tsv"), "w", encoding="utf-8", newline="\n") as f:
            f.write(ENTETE_CHAINES)
            for o in lire_jsonl(chaines):
                en = o["en"].replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n")
                f.write("%s\t%s\n" % (o["id"], en))
    if images:
        with open(images, encoding="utf-8") as src, \
                open(os.path.join(sortie, "images.tsv"), "w", encoding="utf-8", newline="\n") as f:
            f.write(ENTETE_IMAGES)
            for l in src:
                if l.strip() and not l.startswith("#"):
                    f.write(l if l.endswith("\n") else l + "\n")
    print("%d unités exportées dans %s (%d sans traduction) ; %d en clair, %d dans l'archive"
          % (n, sortie, vides, n - n_archive, n_archive))
    return 0


def lire_traductions(chemins, sans_archive=False):
    """Unités d'une traduction publiée, éventuellement en plusieurs parties :
    chaque chemin est un fichier .jsonl, une archive .zip de fichiers .jsonl
    ou un dossier dont tous les .jsonl et .zip (sous-dossiers compris) sont
    lus ; avec sans_archive, les .zip d'un dossier sont laissés de côté. Un
    identifiant ne peut venir que d'un seul endroit."""
    import zipfile
    res = {}

    def ajouter(objets, source):
        for o in objets:
            if o.get("id") in res:
                raise Erreur("id en double : %s (%s)" % (o.get("id"), source))
            res[o.get("id")] = o

    for c in chemins:
        if os.path.isfile(c):
            fichiers = [c]
        elif os.path.isdir(c):
            fichiers = sorted(os.path.join(r, f) for r, _, fs in os.walk(c) for f in fs
                              if f.endswith(".jsonl") or (f.endswith(".zip") and not sans_archive))
        else:
            raise Erreur("traduction introuvable : %s" % c)
        for f in fichiers:
            if f.endswith(".zip"):
                with zipfile.ZipFile(f) as z:
                    for nom in sorted(z.namelist()):
                        if nom.endswith(".jsonl"):
                            texte = z.read(nom).decode("utf-8")
                            ajouter((json.loads(l) for l in texte.splitlines() if l.strip()),
                                    "%s:%s" % (f, nom))
            else:
                ajouter(lire_jsonl(f), f)
    return res


def fusionner(dossier, traductions, sans_archive=False):
    """Remplit le champ « en » des fichiers de travail de <dossier> (sortis
    de `extraire`, avec le japonais) à partir de la traduction publiée, en
    une ou plusieurs parties, archives .zip comprises (sauf sans_archive).
    Une unité absente de la traduction garde un « en » vide : la
    réinjection lui laisse son texte d'origine."""
    if isinstance(traductions, str):
        traductions = [traductions]
    pub = lire_traductions(traductions, sans_archive)
    dscript = os.path.join(dossier, "script")
    n = absents = 0
    for nom in sorted(os.listdir(dscript)):
        if not nom.endswith(".jsonl"):
            continue
        chemin = os.path.join(dscript, nom)
        lignes = []
        for o in lire_jsonl(chemin):
            p = pub.pop(o["id"], None)
            if p is None or not p.get("en"):
                o["en"] = ""
                absents += 1
            else:
                o["en"] = p["en"]
                n += 1
            lignes.append(json.dumps(o, ensure_ascii=False))
        with open(chemin, "w", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(lignes) + "\n")
    print("%d unités remplies ; %d sans traduction, qui gardent le texte d'origine ; "
          "%d de la traduction inconnues du script" % (n, absents, len(pub)))
    return 1 if pub else 0


def main():
    a = sys.argv[1:]

    def option(nom, conv=str):
        if nom in a:
            i = a.index(nom)
            v = conv(a[i + 1])
            del a[i:i + 2]
            return v
        return None
    forcer = "--forcer" in a
    if forcer:
        a.remove("--forcer")
    gl, cp, jeu = option("--glossaire"), option("--couper", int), option("--jeu")
    chaines, images, archive = option("--chaines"), option("--images"), option("--archive")
    sans_archive = "--sans-archive" in a
    if sans_archive:
        a.remove("--sans-archive")
    try:
        if len(a) == 3 and a[0] == "extraire":
            return extraire(a[1], a[2], forcer)
        if len(a) == 3 and a[0] == "controler":
            return controler(a[1], a[2], gl, cp)
        if len(a) == 4 and a[0] == "reinjecter":
            return reinjecter(a[1], a[2], a[3], gl, cp)
        if len(a) == 3 and a[0] == "comparer":
            return 1 if comparer_donnees(P.charger(a[1]), P.charger(a[2])) else 0
        if len(a) == 3 and a[0] == "flot":
            return ecrire_flot(a[1], a[2])
        if len(a) == 4 and a[0] == "rejeu":
            return ecrire_rejeu(a[1], a[2], a[3])
        if len(a) == 4 and a[0] == "essai" and a[3] in ("identite", "longueurs"):
            return essai(a[1], a[2], a[3], jeu)
        if len(a) == 3 and a[0] == "exporter":
            return exporter(a[1], a[2], gl, chaines, images, archive)
        if len(a) >= 3 and a[0] == "fusionner":
            return fusionner(a[1], a[2:], sans_archive)
    except (Erreur, P.Erreur, OSError) as e:
        print("erreur : %s" % e, file=sys.stderr)
        return 2
    sys.exit(__doc__)


if __name__ == "__main__":
    sys.exit(main())
