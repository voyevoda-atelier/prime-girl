#!/usr/bin/env python3
"""Désassembleur du script de PRIME GIRL (p_girl.scr, moteur « Driver » de Falstaff).

Format établi en décompilant l'exécutable d'origine (P_GIRL.EXE 1.01) ; les
adresses des fonctions citées sont celles de cet exécutable. Voir
docs/file-formats.md et docs/original-engine.md.

Usage : python3 -I pg_script.py desassembler <p_girl.scr> [sortie.txt]
        python3 -I pg_script.py verifier     <p_girl.scr> <dossier du jeu>
(le dossier du jeu, lu sans écriture, sert à compter les entrées de
p_girl.dat, .se et .vc pour contrôler les numéros cités par le script).
Le fichier .scr peut être l'original (inversé, xor 0xFF) ou déjà décodé ;
le script le reconnaît à la signature (0x49, 0x90).
"""
import os
import struct
import sys

# --- En-tête (chargeur FUN_004101e0) -------------------------------------
# u16 0x49, u16 0x90 (version du « driver » attendue), puis 26 u32 rangés
# aux décalages 0x10..0x74 de la structure du script.
CHAMPS = {
    0x10: "nb_etiquettes",     # table (décalage, suivi_lu) de 8 octets
    0x14: "nb_vars_g",         # variables du script (balise 0x10000000)
    0x18: "nb_vars_s",         # variables « système » (balise 0x20000000)
    0x1c: "nb_parties",        # images « parties » (12 octets chacune)
    0x20: "nb_puces",          # « chips » (8 octets chacune)
    0x24: "nb_anims",          # animations (20 octets chacune)
    0x28: "nb_videos",         # >0 : bloc u16 longueur + table de noms
    0x2c: "nb_midi",           # >0 : bloc u16 longueur + table de noms
    0x30: "img_parties",       # 1er numéro d'image des parties
    0x34: "img_puces",         # 1er numéro d'image des puces
    0x38: "img_anims",         # 1er numéro d'image des planches de visage (FUN_004118c0)
    0x3c: "champ_3c",
    0x40: "champ_40",
    0x44: "champ_44",
    0x48: "nb_voix",
    # Deux plages de fonds à variantes (FUN_00412b20) : un fond marqué image
    # dans l'une ou l'autre prend +1 ou +2 selon g[2] (FUN_00411920(1)) ;
    # les sprites ne sont teintés que si le dernier fond était dans la plage A.
    0x4c: "cg_varA_debut",
    0x50: "cg_varB_debut",
    0x54: "cg_varA_nb",
    0x58: "cg_varB_nb",
    0x5c: "galerie_debut",     # 1re image de la galerie (FUN_00412e70)
    0x60: "nb_galerie",        # octets « image vue » de la galerie
    0x64: "nb_table64",        # entrées de rejeu et octets « scène vue » (op 0x0c)
    0x68: "nb_suivi_b",        # octets de suivi (FUN_00412f10, op 0x0e)
    0x6c: "champ_6c",          # 1re image d'une plage (FUN_004117e0)
    0x70: "champ_70",          # nombre d'images de cette plage
    # Décalage dans le code (entrée de l'écran titre) : lu en 0x401b3b,
    # pointeur = début du code + champ en 0x401b43. Nom gardé tel quel pour
    # les outils qui l'emploient ; pg_texte.py le recalcule à la réinjection.
    0x74: "champ_74",
}


class Erreur(Exception):
    pass


def charger(chemin):
    data = open(chemin, "rb").read()
    if data[:4] != b"\x49\x00\x90\x00":
        data = bytes(b ^ 0xFF for b in data)
    if data[:4] != b"\x49\x00\x90\x00":
        raise Erreur("signature 0x49/0x90 absente")
    return data


def lire_entete(b):
    """Reproduit FUN_004101e0. Rend un dict et les zones couvertes."""
    h = {"zones": []}
    p = 4
    for off in range(0x10, 0x78, 4):
        h[CHAMPS[off]] = struct.unpack_from("<i", b, p)[0]
        p += 4
    h["zones"].append((0, p, "en-tête"))

    def zone(n, nom):
        nonlocal p
        h["zones"].append((p, p + n, nom))
        d = p
        p += n
        return d

    d = zone(8 * h["nb_etiquettes"], "étiquettes")
    h["etiquettes"] = [struct.unpack_from("<ii", b, d + 8 * i)
                       for i in range(h["nb_etiquettes"])]
    d = zone(4 * h["nb_table64"], "table64")
    h["table64"] = list(struct.unpack_from("<%di" % h["nb_table64"], b, d))
    d = zone(4 * h["nb_vars_g"], "valeurs initiales g")
    h["init_g"] = list(struct.unpack_from("<%di" % h["nb_vars_g"], b, d))
    d = zone(4 * h["nb_vars_s"], "valeurs initiales s")
    h["init_s"] = list(struct.unpack_from("<%di" % h["nb_vars_s"], b, d))
    d = zone(12 * h["nb_parties"], "parties")
    h["parties"] = [struct.unpack_from("<iihh", b, d + 12 * i)
                    for i in range(h["nb_parties"])]
    d = zone(8 * h["nb_puces"], "puces")
    h["puces"] = [struct.unpack_from("<ihh", b, d + 8 * i)
                  for i in range(h["nb_puces"])]
    d = zone(20 * h["nb_anims"], "anims")
    h["anims"] = [struct.unpack_from("<i8h", b, d + 20 * i)
                  for i in range(h["nb_anims"])]
    for cle, nom in (("nb_videos", "videos"), ("nb_midi", "midi")):
        h[nom] = []
        if h[cle] > 0:
            n = struct.unpack_from("<H", b, p)[0]
            d = zone(2 + n, nom) + 2
            for i in range(h[cle]):
                o = struct.unpack_from("<H", b, d + 2 * i)[0]
                fin = b.index(b"\0", d + o)
                h[nom].append(b[d + o:fin].decode("ascii"))
    drapeau = struct.unpack_from("<i", b, p)[0]
    zone(4, "drapeau_1ad0")
    if drapeau:
        # Jamais vu dans PRIME GIRL (valeur 0) ; forme lue dans le chargeur.
        n = struct.unpack_from("<H", b, p)[0]
        zone(2 + n, "bloc_1ad0")
        if h["nb_etiquettes"] > 0:
            k = struct.unpack_from("<i", b, p)[0]
            zone(4 + k * h["nb_etiquettes"], "table_1ad0")
    h["taille_code"] = struct.unpack_from("<i", b, p)[0]
    zone(4, "taille_code")
    h["debut_code"] = p
    h["fin_code"] = p + h["taille_code"]
    return h


# --- Opérandes (FUN_00412ba0, FUN_00412ab0, FUN_00412c70, FUN_00412c90) ---
def nom_valeur(w):
    """Opérande « valeur » de 4 octets (FUN_00412ba0).

    Les 7 bits de poids fort portent la nature : 0x10000000 g[i],
    0x20000000 s[i], 0x40000000 r[i], 0x80000000 image (« cg »),
    0x08000000 code d'opérateur (« op ») ; sinon nombre immédiat, étendu
    depuis 25 bits si le bit 24 est mis. Le compilateur écrit les nombres
    négatifs de deux façons (32 bits complets, ou 25 bits avec le haut à
    zéro : « imm25 ») ; on garde la forme pour réassembler à l'identique."""
    tag = w & 0xFE000000
    idx = w & 0x01FFFFFF
    if tag == 0x10000000:
        return ("g", idx)
    if tag == 0x20000000:
        return ("s", idx)
    if tag == 0x40000000:
        return ("r", idx)
    if tag == 0x80000000:      # image (CG) : variante possible, cf. op 0x13
        return ("cg", idx)
    if tag == 0x08000000:      # code d'opérateur ou de mode
        return ("op", idx)
    if tag == 0 and not w & 0x01000000:
        return ("imm", w)
    if tag == 0xFE000000 and w & 0x01000000:
        return ("imm", w - (1 << 32))
    if tag == 0:
        return ("imm25", w - (1 << 25))
    raise Erreur("nature d'opérande inconnue 0x%08x" % w)


def texte_valeur(v):
    k, x = v
    if k in ("imm", "imm25"):
        return str(x)
    if k in ("cg", "op"):
        return "%s:%d" % (k, x)
    return "%s[%d]" % (k, x)


OPS_ARITH = {0: "+", 1: "-", 2: "*", 3: "/", 4: "=", 5: "&", 6: "|",
             7: "^", 8: "~"}           # FUN_00412720
OPS_COMP = {9: ">", 10: ">=", 11: "<", 12: "<=", 13: "==", 14: "!="}  # FUN_004127d0


class Lecteur:
    def __init__(self, b, p):
        self.b, self.p = b, p

    def s8(self):
        v = struct.unpack_from("<b", self.b, self.p)[0]
        self.p += 1
        return v

    def s16(self):
        v = struct.unpack_from("<h", self.b, self.p)[0]
        self.p += 2
        return v

    def u32(self):
        v = struct.unpack_from("<I", self.b, self.p)[0]
        self.p += 4
        return v

    def V(self):
        return nom_valeur(self.u32())

    def L(self):
        v = nom_valeur(self.u32())
        if v[0] not in ("g", "s", "r"):
            raise Erreur("référence de variable invalide")
        return v

    def chaine(self):
        fin = self.b.index(b"\0", self.p)
        s = self.b[self.p:fin]
        self.p = fin + 1
        return s


# Noms provisoires des opcodes : voir la fiche moteur pour ce qui est
# vérifié et ce qui est supposé.
NOMS = {
    0x00: "reinit_partie", 0x01: "appel_sys", 0x02: "aller", 0x03: "marque_lu",
    0x04: "sauf_si", 0x05: "calcul", 0x06: "appel", 0x07: "retour",
    0x08: "texte_instant", 0x09: "bouton_menu", 0x0a: "regle_1af8",
    0x0b: "saut_lu", 0x0c: "scene_vue", 0x0d: "fin_rejeu", 0x0e: "suivi_b",
    0x0f: "fin_rejeu_f", 0x10: "musique", 0x11: "voix", 0x12: "son",
    0x13: "fond", 0x14: "image", 0x15: "effet_0b", 0x16: "attente",
    0x17: "chrono", 0x18: "choix", 0x19: "carte", 0x1a: "effet",
    0x1b: "perso", 0x1c: "fenetre_texte", 0x1d: "panoramique",
    0x1e: "effet_15", 0x1f: "video", 0x20: "puce",
}


def lire_commande(r, op):
    """Lit les opérandes d'une commande ; rend une liste (nom, valeur)."""
    a = []
    if op in (0x00, 0x07):
        pass
    elif op == 0x02:                                 # FUN_004130b0
        a.append(("cible", r.V()))
    elif op in (0x01, 0x0a, 0x0b):                   # V
        a.append(("v", r.V()))
    elif op in (0x03, 0x0c, 0x0e, 0x1e):            # s16
        a.append(("n", r.s16()))
    elif op == 0x04:                                 # FUN_00413140
        a.append(("cible", r.V()))
        n = r.s16()
        a.append(("mode", r.V()))
        for _ in range(n):
            a.append(("cond", (r.V(), r.V(), r.V())))
    elif op == 0x05:                                 # FUN_00413230
        k = r.s8()
        a.append(("k", k))
        a.append(("var", r.L()))
        if k == 3:
            a.append(("v", r.V()))
        else:
            a.append(("expr", (r.V(), r.V(), r.V())))
    elif op == 0x06:                                 # FUN_004132a0
        a.append(("cible", r.s16()))
        n = r.s8()
        for _ in range(n):
            a.append(("arg", r.V()))
    elif op in (0x08, 0x0d, 0x0f, 0x1c):            # s8
        a.append(("n", r.s8()))
    elif op == 0x09:
        a += [("a", r.s8()), ("b", r.s8())]
    elif op == 0x10:                                 # FUN_00413500
        m = r.s8()
        a.append(("mode", m))
        if m in (1, 2):
            a.append(("v", r.V()))
    elif op == 0x11:
        a += [("n", r.s16()), ("a", r.s8()), ("b", r.s8())]
    elif op == 0x12:
        a += [("n", r.s16()), ("a", r.s8())]
    elif op == 0x13:
        a += [("v%d" % i, r.V()) for i in range(5)]
    elif op == 0x14:
        a += [("v%d" % i, r.V()) for i in range(10)]
    elif op == 0x15:
        a += [("a", r.s8()), ("b", r.s16()), ("c", r.s16())]
    elif op in (0x16, 0x1f):
        a += [("v", r.V()), ("a", r.s8())]
    elif op == 0x17:
        a += [("n", r.s16()), ("v", r.V())]
    elif op == 0x18:                                 # FUN_00413af0
        n = r.s8()
        t = r.s8()
        a += [("nb", n), ("type", t), ("v0", r.V()), ("v1", r.V())]
        if t == 3:
            a.append(("partie", r.s16()))
        for _ in range(n):
            k = r.s8()
            e = [k, r.V()]
            if k in (1, 2):
                e += [r.V(), r.V(), r.chaine()]
            elif k == 3:
                e += [r.V(), r.V(), r.s8()]
            elif k == 4:
                e += [r.V(), r.V(), r.V(), r.V()]
            a.append(("item", tuple(e)))
    elif op == 0x19:
        a += [("v", r.V()), ("n", r.s16())]
    elif op == 0x1a:                                 # FUN_00414250
        k = r.s8()
        a.append(("k", k))
        if k in (0x13, 0x18):
            a.append(("a", r.s8()))
        elif k == 0x17:
            a += [("a", r.s8()), ("b", r.s8())]
    elif op == 0x1b:                                 # FUN_00414320 -> 0x414a90
        # sprite = image du corps (-1 : aucun), planche = image des yeux et
        # bouches (cherchée dans la table des animations), visage = colonne
        # d'expression dans la planche (0x414bc0).
        a += [("a", r.s8()), ("b", r.s8()), ("sprite", r.s16()),
              ("planche", r.s16()), ("visage", r.s8()), ("f", r.s8()),
              ("g", r.s8()), ("h", r.s8())]
    elif op == 0x1d:
        a += [("v%d" % i, r.s16()) for i in range(5)]
    elif op == 0x20:                                 # FUN_00414540
        k = r.s8()
        a.append(("k", k))
        if k == 0:
            a += [("v%d" % i, r.V()) for i in range(6)]
    else:
        raise Erreur("opcode inconnu 0x%02x" % op)
    return a


# --- Classement des octets comme _mbbtype(c, 0) sous la page 932 ---------
# (FUN_0042a9cf) : -1 = ignoré, 0 = caractère simple, 1 = octet de tête.
def mbbtype(c):
    if 0x81 <= c <= 0x9F or 0xE0 <= c <= 0xFC:
        return 1
    if 0x20 <= c <= 0x7E or 0xA1 <= c <= 0xDF:
        return 0
    return -1


def parcourir(b, h):
    """Parcours linéaire en suivant exactement la boucle FUN_00411030.

    Rend une liste d'éléments (debut, fin, genre, contenu)."""
    p, fin = h["debut_code"], h["fin_code"]
    elems = []
    texte_deb = None
    texte = bytearray()

    def fermer_texte(fin_txt, nul):
        nonlocal texte_deb, texte
        if texte_deb is not None:
            elems.append((texte_deb, fin_txt, "texte", (bytes(texte), nul)))
        texte_deb, texte = None, bytearray()

    while p < fin:
        c = b[p]
        t = mbbtype(c)
        if t == -1:
            fermer_texte(p, False)
            elems.append((p, p + 1, "ignore", c))
            p += 1
            continue
        if t == 0 and c == 0x23:
            fermer_texte(p, False)
            op = b[p + 1]
            r = Lecteur(b, p + 2)
            try:
                args = lire_commande(r, op)
            except Erreur as e:
                elems.append((p, p + 2, "erreur", (op, str(e))))
                p += 2
                continue
            elems.append((p, r.p, "cmd", (op, args)))
            p = r.p
            continue
        # Texte : FUN_004031e0 ; « $x » occupe 2 octets en mode simple.
        if texte_deb is None:
            texte_deb = p
        n = 2 if (t == 1 or c == 0x24) else 1
        texte += b[p:p + n]
        p += n
        if p < fin and b[p] == 0:
            p += 1
            fermer_texte(p, True)
    fermer_texte(p, False)
    return elems


def decoder(s):
    """Texte pour le listing ; un octet non décodable est rendu en \\xNN
    et compté comme problème par desassembler et verifier."""
    return s.decode("cp932", "backslashreplace")


def decodable(s):
    try:
        s.decode("cp932")
        return True
    except UnicodeDecodeError:
        return False


def est_valeur(v):
    return isinstance(v, tuple) and len(v) == 2 and isinstance(v[0], str)


def format_args(op, args):
    out = []
    for nom, v in args:
        if nom == "cible":
            out.append("@L%04d" % v[1] if est_valeur(v) and v[0] == "imm"
                       else "@" + (texte_valeur(v) if est_valeur(v) else "L%04d" % v))
        elif nom in ("cond", "expr"):
            x, o, y = v
            table = OPS_COMP if nom == "cond" else OPS_ARITH
            oc = (table.get(o[1], "?" + texte_valeur(o)) if o[0] in ("op", "imm")
                  else texte_valeur(o))
            out.append("(%s %s %s)" % (texte_valeur(x), oc, texte_valeur(y)))
        elif op == 0x04 and nom == "mode":
            # FUN_00413140 : saut si la condition est FAUSSE.
            # mode <= 0 : seule la 1re condition compte ; 5 : non (c1 et c2…) ;
            # 6 : non (c1 ou c2…).
            m = v[1] if v[0] in ("op", "imm") else None
            out.append({5: "si_non_tout", 6: "si_non_aucun"}.get(m, "si_non")
                       if m is None or m <= 0 or m in (5, 6) else "mode=" + texte_valeur(v))
        elif nom == "item":
            e = []
            for x in v:
                if isinstance(x, bytes):
                    e.append(repr(decoder(x)))
                elif est_valeur(x):
                    e.append(texte_valeur(x))
                else:
                    e.append(str(x))
            out.append("[" + " ".join(e) + "]")
        else:
            out.append("%s=%s" % (nom, texte_valeur(v) if est_valeur(v) else v))
    return " ".join(out)


def desassembler(b, h, sortie):
    cs = h["debut_code"]
    noms_etiq = {}
    for i, (o, f) in enumerate(h["etiquettes"]):
        noms_etiq.setdefault(cs + o, []).append(i)
    w = sortie.write
    w("; p_girl.scr — %d octets, code 0x%x..0x%x\n" % (len(b), cs, h["fin_code"]))
    for off in range(0x10, 0x78, 4):
        w(";   %-14s %d\n" % (CHAMPS[off], h[CHAMPS[off]]))
    w(";   videos %s\n;   midi %s\n" % (h["videos"], h["midi"]))
    nb_pb = 0
    for e in parcourir(b, h):
        deb, fin, genre, c = e
        for i in noms_etiq.get(deb, ()):
            f = h["etiquettes"][i][1]
            w("L%04d:%s\n" % (i, " ; suivi" if f else ""))
        if genre == "cmd":
            op, args = c
            w("%06x  %-10s %s\n" % (deb - cs, NOMS[op], format_args(op, args)))
        elif genre == "texte":
            s, nul = c
            if not decodable(s):
                nb_pb += 1
                w("%06x  !! texte non décodable\n" % (deb - cs))
            w("%06x  « %s »%s\n" % (deb - cs, decoder(s), "" if nul else " (sans 00)"))
        else:
            if genre == "erreur":
                nb_pb += 1
            w("%06x  !! %s %r\n" % (deb - cs, genre, c))
    return nb_pb




# --- Réassemblage (contrôle : le désassemblage ne perd rien) -------------
TAGS = {"g": 0x10000000, "s": 0x20000000, "r": 0x40000000,
        "cg": 0x80000000, "op": 0x08000000}


def coder_valeur(v):
    k, x = v
    if k == "imm":
        return struct.pack("<I", x & 0xFFFFFFFF)
    if k == "imm25":
        return struct.pack("<I", x & 0x01FFFFFF)
    return struct.pack("<I", TAGS[k] | x)


def coder_commande(op, args):
    """Inverse de lire_commande : rend les octets « # op … »."""
    out = bytearray(b"#" + bytes([op]))
    d = dict(args)
    s8 = lambda x: out.extend(struct.pack("<b", x))
    s16 = lambda x: out.extend(struct.pack("<h", x))
    V = lambda v: out.extend(coder_valeur(v))
    if op == 0x04:
        conds = [v for n, v in args if n == "cond"]
        V(d["cible"]); s16(len(conds)); V(d["mode"])
        for c in conds:
            for x in c:
                V(x)
    elif op == 0x06:
        argv = [v for n, v in args if n == "arg"]
        s16(d["cible"]); s8(len(argv))
        for x in argv:
            V(x)
    elif op == 0x18:
        items = [v for n, v in args if n == "item"]
        s8(d["nb"]); s8(d["type"]); V(d["v0"]); V(d["v1"])
        if d["type"] == 3:
            s16(d["partie"])
        for e in items:
            s8(e[0]); V(e[1])
            if e[0] in (1, 2):
                V(e[2]); V(e[3]); out.extend(e[4] + b"\0")
            elif e[0] == 3:
                V(e[2]); V(e[3]); s8(e[4])
            elif e[0] == 4:
                for x in e[2:]:
                    V(x)
    else:
        # Commandes à champs fixes : on rejoue lire_commande sur un gabarit.
        for nom, v in args:
            if est_valeur(v):
                V(v)
            elif nom == "expr":
                for x in v:
                    V(x)
            else:
                taille = TAILLES_FIXES[(op, nom)]
                out.extend(struct.pack({1: "<b", 2: "<h"}[taille], v))
    return bytes(out)


# Taille des champs entiers des commandes à champs fixes (1 = s8, 2 = s16).
TAILLES_FIXES = {}
for _op, _noms in {
        0x03: "n:2", 0x0c: "n:2", 0x0e: "n:2", 0x1e: "n:2",
        0x05: "k:1", 0x08: "n:1", 0x0d: "n:1", 0x0f: "n:1", 0x1c: "n:1",
        0x09: "a:1 b:1", 0x10: "mode:1", 0x11: "n:2 a:1 b:1", 0x12: "n:2 a:1",
        0x15: "a:1 b:2 c:2", 0x16: "a:1", 0x1f: "a:1", 0x17: "n:2",
        0x19: "n:2", 0x1a: "k:1 a:1 b:1",
        0x1b: "a:1 b:1 sprite:2 planche:2 visage:1 f:1 g:1 h:1",
        0x1d: "v0:2 v1:2 v2:2 v3:2 v4:2", 0x20: "k:1"}.items():
    for _x in _noms.split():
        _n, _t = _x.split(":")
        TAILLES_FIXES[(_op, _n)] = int(_t)


def reassembler(b, h, elems):
    """Reconstruit le fichier entier à partir de l'en-tête et des éléments."""
    out = bytearray(b[:h["debut_code"]])
    for d, f, g, c in elems:
        if g == "cmd":
            out += coder_commande(*c)
        elif g == "texte":
            out += c[0] + (b"\0" if c[1] else b"")
        else:
            out += b[d:f]
    return bytes(out)

def nb_entrees_archive(chemin):
    """Nombre d'entrées utiles d'une archive : table de u32 croissants dont
    la dernière entrée (sentinelle) vaut la taille du fichier."""
    with open(chemin, "rb") as f:
        taille = f.seek(0, 2)
        f.seek(0)
        n = struct.unpack("<I", f.read(4))[0] // 4
        f.seek(0)
        table = struct.unpack("<%dI" % n, f.read(4 * n))
    if table[-1] != taille or any(x > y for x, y in zip(table, table[1:])):
        raise Erreur("%s : table d'archive inattendue" % chemin)
    return n - 1


def verifier(b, h, dossier_jeu=None):
    """Contrôles du désassemblage ; rend 0 si tout est bon, 1 sinon."""
    elems = parcourir(b, h)
    cs = h["debut_code"]
    pb = []

    # 1. Couverture : zones d'en-tête puis éléments du code, contigus.
    zones = [(d, f) for d, f, _ in h["zones"]] + [(d, f) for d, f, _, _ in elems]
    pos = 0
    for d, f in zones:
        if d != pos:
            pb.append("trou ou chevauchement à 0x%x (attendu 0x%x)" % (d, pos))
        pos = f
    if pos != len(b):
        pb.append("fin du parcours 0x%x != taille 0x%x" % (pos, len(b)))
    couverts = sum(f - d for d, f in zones)
    genres = {}
    for e in elems:
        genres[e[2]] = genres.get(e[2], 0) + 1
    nb_ign = genres.get("ignore", 0)
    nb_err = genres.get("erreur", 0)
    print("octets : %d couverts par en-tête + commandes + texte sur %d ; "
          "octets ignorés : %d ; erreurs de décodage : %d"
          % (couverts - nb_ign, len(b), nb_ign, nb_err))
    print("éléments : %d commandes, %d textes" % (genres.get("cmd", 0),
                                                 genres.get("texte", 0)))
    if nb_ign or nb_err:
        pb.append("%d octets ignorés, %d erreurs" % (nb_ign, nb_err))
    textes = [e for e in elems if e[2] == "texte"]
    indec = [e[0] - cs for e in textes if not decodable(e[3][0])]
    sans_nul = [e[0] - cs for e in textes if not e[3][1]]
    print("textes : %d non décodables en page 932 stricte, %d sans 00 final"
          % (len(indec), len(sans_nul)))
    if indec or sans_nul:
        pb.append("textes : %d non décodables, %d sans 00 (ex. %r)"
                  % (len(indec), len(sans_nul), (indec + sans_nul)[:5]))
    r = reassembler(b, h, elems)
    print("réassemblage depuis le désassemblage : %s" %
          ("identique octet pour octet" if r == b else "DIFFÉRENT"))
    if r != b:
        pb.append("réassemblage différent de l'original")

    # 2. Sauts : chaque étiquette tombe sur un début d'élément ; chaque
    #    cible de saut est une étiquette existante, donnée en immédiat.
    debuts = {e[0] for e in elems}
    n_etiq = h["nb_etiquettes"]
    mal = [i for i, (o, _) in enumerate(h["etiquettes"]) if cs + o not in debuts]
    mal64 = [i for i, o in enumerate(h["table64"]) if cs + o not in debuts]
    cibles = []          # (adresse, nature, valeur)
    for d, f, g, c in elems:
        if g != "cmd":
            continue
        op, args = c
        for nom, v in args:
            if nom == "cible":
                cibles.append((d, "op%02x" % op, v))
            if op == 0x18 and nom == "item":
                cibles.append((d, "choix", v[1]))
        if op == 0x18:
            dv = dict(args)
            if dv["v1"] != ("imm", -1):
                cibles.append((d, "choix_delai", dv["v1"]))
    sauts_invalides = []
    for d, nat, v in cibles:
        if est_valeur(v):
            ok = v[0] == "imm" and 0 <= v[1] < n_etiq
        else:
            ok = 0 <= v < n_etiq
        if not ok:
            sauts_invalides.append((d - cs, nat, v))
    print("étiquettes : %d, hors début d'élément : %d ; table64 : %d, hors début : %d"
          % (n_etiq, len(mal), len(h["table64"]), len(mal64)))
    print("cibles de saut : %d, invalides : %d" % (len(cibles), len(sauts_invalides)))
    if mal or mal64 or sauts_invalides:
        pb.append("sauts : %d étiquettes, %d table64, %d cibles"
                  % (len(mal), len(mal64), len(sauts_invalides)))
        for x in sauts_invalides[:10]:
            pb.append("  cible invalide %r" % (x,))

    # 3. Ressources : les bornes viennent des archives du joueur.
    n_img = nb_entrees_archive(os.path.join(dossier_jeu, "p_girl.dat"))
    n_se = nb_entrees_archive(os.path.join(dossier_jeu, "p_girl.se"))
    n_vc = nb_entrees_archive(os.path.join(dossier_jeu, "p_girl.vc"))
    print("archives : %d images, %d sons, %d voix" % (n_img, n_se, n_vc))
    if n_vc != h["nb_voix"]:
        pb.append("nb_voix de l'en-tête (%d) != archive (%d)" % (h["nb_voix"], n_vc))
    a_deb, a_nb = h["img_anims"], h["nb_anims"]
    p_deb, p_nb = h["img_puces"], h["nb_puces"]
    plages_var = [(h["cg_varA_debut"], h["cg_varA_nb"]), (h["cg_varB_debut"], h["cg_varB_nb"])]
    refs = {"voix": [], "son": [], "image": [], "sprite": [], "planche": [], "puce": [],
            "partie": [], "midi": [], "video": [], "scene": [], "carte": []}
    for d, f, g, c in elems:
        if g != "cmd":
            continue
        op, args = c
        dv = dict(args)
        if op == 0x11:
            refs["voix"].append((d, dv["n"]))
        elif op == 0x12:
            if dv["n"] != -1:                       # -1 = arrêt (FUN_00403cd0)
                refs["son"].append((d, dv["n"]))
        elif op == 0x13:
            v = dv["v0"]
            if v[0] == "cg":
                n = v[1]
                refs["image"].append((d, n))
                if any(x <= n < x + k for x, k in plages_var):
                    refs["image"] += [(d, n + 1), (d, n + 2)]
            elif v[0] != "imm":
                refs["image"].append((d, ("variable", v)))
        elif op == 0x1b and dv["a"] < 4:
            if dv["sprite"] != -1:                  # -1 : pas de corps (0x414c36)
                refs["sprite"].append((d, dv["sprite"]))
            refs["planche"].append((d, dv["planche"]))
        elif op == 0x20 and dv["k"] == 0:
            refs["puce"].append((d, dv["v0"][1] if dv["v0"][0] == "cg" else ("?", dv["v0"])))
        elif op == 0x18 and dv["type"] == 3:
            refs["partie"].append((d, dv["partie"]))
        elif op == 0x10 and "v" in dv:
            refs["midi"].append((d, dv["v"][1] if dv["v"][0] == "imm" else ("?", dv["v"])))
        elif op == 0x1f:
            refs["video"].append((d, dv["v"][1] if dv["v"][0] == "imm" else ("?", dv["v"])))
        elif op == 0x0c:
            refs["scene"].append((d, dv["n"]))
        elif op == 0x19:
            refs["carte"].append((d, dv["v"]))

    def controle(nom, bornes):
        lo, hi = bornes
        lst = refs[nom]
        bad = [(d - cs, n) for d, n in lst
               if not isinstance(n, int) or not (lo <= n < hi)]
        print("  %-6s %5d références, %d distinctes, hors [%s, %s) : %d"
              % (nom, len(lst), len({n for _, n in lst}), lo, hi, len(bad)))
        if bad:
            pb.append("%s : %d références invalides, ex. %r" % (nom, len(bad), bad[:5]))

    print("références :")
    controle("voix", (0, n_vc))
    controle("son", (0, n_se))
    controle("image", (0, n_img))
    controle("sprite", (0, n_img))
    controle("planche", (a_deb, a_deb + a_nb))
    sp = sorted({n for _, n in refs["sprite"]})
    if sp:
        print("  sprites : rangs %d à %d" % (sp[0], sp[-1]))
    controle("puce", (p_deb, p_deb + p_nb))
    controle("partie", (0, h["nb_parties"]))
    controle("midi", (0, len(h["midi"])))
    controle("video", (0, len(h["videos"])))
    controle("scene", (0, h["nb_table64"]))
    if max(a_deb + a_nb, p_deb + p_nb) > n_img:
        pb.append("plages anims/puces au-delà de l'archive d'images")
    cartes = sorted({v for _, v in refs["carte"]})
    print("  cartes : %d références, identifiants %s (table 0x438190 de "
          "l'exécutable : non contrôlée par cet outil)"
          % (len(refs["carte"]), [texte_valeur(v) for v in cartes]))

    if pb:
        print("PROBLÈMES :")
        for x in pb:
            print("  " + x)
        return 1
    print("tout est bon")
    return 0

def main():
    if len(sys.argv) < 3 or sys.argv[1] not in ("desassembler", "verifier"):
        sys.exit(__doc__)
    b = charger(sys.argv[2])
    h = lire_entete(b)
    if sys.argv[1] == "desassembler":
        if len(sys.argv) > 3:
            with open(sys.argv[3], "w", encoding="utf-8") as f:
                n = desassembler(b, h, f)
        else:
            n = desassembler(b, h, sys.stdout)
        if n:
            print("%d élément(s) en erreur ou texte non décodable : voir les "
                  "lignes « !! » du listing" % n, file=sys.stderr)
            sys.exit(1)
    else:
        if len(sys.argv) < 4:
            sys.exit("verifier exige le dossier du jeu (p_girl.dat, .se, .vc) "
                     "pour borner les numéros cités")
        sys.exit(verifier(b, h, sys.argv[3]))


if __name__ == "__main__":
    main()
