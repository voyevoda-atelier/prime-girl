#!/usr/bin/env python3
"""PRIME GIRL : images de texte refaites en anglais pour le correctif.

Lit les images d'origine dans l'archive du joueur (`p_girl.dat`) ou dans un
dossier d'extraction (`NNNN.png`, `pg_archive.py extraire`), efface le texte
japonais en reconstruisant le fond, trace l'anglais avec une police libre et
écrit `NNNN.png` au format et aux dimensions de l'original (le moteur réécrit
prend `images/NNNN.png` du correctif avant l'archive).

Ce fichier ne contient ni image ni texte du jeu : les textes anglais sont lus
dans un fichier TSV fourni à part (`translation/images.tsv`), les images dans
les fichiers du joueur. Il ne contient que des coordonnées, des couleurs et
la manière de recomposer chaque image.

Usage (Python lancé avec -I ; il faut numpy et Pillow avec FreeType) :

  pg_images.py construire (--jeu DOSSIER | --extrait DOSSIER)
               --textes translation/images.tsv --polices DOSSIER --sortie DOSSIER
               [--planches DOSSIER] [--seulement 9,13,...]
  pg_images.py liste

  --jeu       dossier du jeu installé (on y lit p_girl.dat) ;
  --extrait   dossier d'images extraites (NNNN.png) ;
  --textes    TSV « NNNN<TAB>clé<TAB>texte » (\\n = retour à la ligne) ;
  --polices   dossier des polices libres (noms de fichiers dans POLICES) ;
  --sortie    dossier `images/` du correctif ;
  --planches  dossier où écrire une planche avant/après par image.

Polices (libres, non livrées avec le correctif ; seules les images le sont) :
Arimo (SIL OFL 1.1, google/fonts), Liberation Serif 2.1.5 (SIL OFL 1.1,
Red Hat, github.com/liberationfonts) et Liberation Sans Narrow 1.07.5
(Red Hat, « Liberation Fonts license » : GPL v2 avec exception pour les
polices) ; pour les cartes
écrites à la main (0216, 0217) : Caveat, Kaushan Script et Yuji Boku
(SIL OFL 1.1, google/fonts, dossiers ofl/caveat, ofl/kaushanscript,
ofl/yujiboku).
"""
import argparse
import math
import os
import struct
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

# ----------------------------------------------------------------------------
# Sources

POLICES = {
    'sans': 'Arimo[wght].ttf',              # police variable, axe wght
    'serif': 'LiberationSerif-Regular.ttf',
    'serif-gras': 'LiberationSerif-Bold.ttf',
    'etroite': 'LiberationSansNarrow-Regular.ttf',
    'etroite-gras': 'LiberationSansNarrow-Bold.ttf',
    'main': 'Caveat[wght].ttf',             # écriture au stylo, axe wght
    'pinceau': 'KaushanScript-Regular.ttf',  # pinceau épais
    'pinceau-fin': 'YujiBoku-Regular.ttf',   # pinceau fin
}
VARIABLES = {'sans', 'main'}


class Source:
    """Images d'origine, par rang dans p_girl.dat."""

    def __init__(self, jeu=None, extrait=None):
        self.extrait = extrait
        self.table = None
        if jeu:
            chemin = None
            for nom in os.listdir(jeu):
                if nom.lower() == 'p_girl.dat':
                    chemin = os.path.join(jeu, nom)
            if not chemin:
                raise SystemExit(f'p_girl.dat introuvable dans {jeu}')
            self.f = open(chemin, 'rb')
            taille = self.f.seek(0, 2)
            self.f.seek(0)
            premier = struct.unpack('<I', self.f.read(4))[0]
            n = premier // 4
            self.f.seek(0)
            offs = list(struct.unpack(f'<{n}I', self.f.read(4 * n)))
            self.table = [(o, e - o) for o, e in zip(offs, offs[1:] + [taille])]

    def image(self, n):
        if self.table is not None:
            import io
            o, l = self.table[n]
            self.f.seek(o)
            return Image.open(io.BytesIO(self.f.read(l))).copy()
        return Image.open(os.path.join(self.extrait, f'{n:04d}.png')).copy()


def lire_textes(chemin):
    t = {}
    with open(chemin, encoding='utf-8') as f:
        for ligne in f:
            ligne = ligne.rstrip('\n')
            if not ligne.strip() or ligne.startswith('#'):
                continue
            n, cle, texte = ligne.split('\t', 2)
            t[(int(n), cle)] = texte.replace('\\n', '\n')
    return t


# ----------------------------------------------------------------------------
# Outils d'image (tableaux float, 0..255)

def flou(a, s):
    """Flou gaussien séparable (bords prolongés)."""
    if s <= 0:
        return a.astype(float)
    r = max(1, int(3 * s + 0.5))
    k = np.exp(-0.5 * (np.arange(-r, r + 1) / s) ** 2)
    k /= k.sum()
    a = a.astype(float)
    for axe in (0, 1):
        pad = [(0, 0)] * a.ndim
        pad[axe] = (r, r)
        p = np.pad(a, pad, mode='edge')
        o = np.zeros_like(a)
        n = a.shape[axe]
        for i, w in enumerate(k):
            sl = [slice(None)] * a.ndim
            sl[axe] = slice(i, i + n)
            o += w * p[tuple(sl)]
        a = o
    return a


def decaler(a, dy, dx, remplissage=0):
    o = np.full_like(a, remplissage)
    h, w = a.shape[:2]
    ys, yd = (slice(0, h - dy), slice(dy, h)) if dy >= 0 else (slice(-dy, h), slice(0, h + dy))
    xs, xd = (slice(0, w - dx), slice(dx, w)) if dx >= 0 else (slice(-dx, w), slice(0, w + dx))
    o[yd, xd] = a[ys, xs]
    return o


def dilater(m, r):
    """Dilatation (max) par un disque de rayon r ; m booléen ou float."""
    if r <= 0:
        return m.copy()
    o = m.copy()
    ri = int(math.ceil(r))
    for dy in range(-ri, ri + 1):
        for dx in range(-ri, ri + 1):
            if (dy or dx) and dy * dy + dx * dx <= r * r + 0.01:
                o = np.maximum(o, decaler(m, dy, dx))
    return o


def rect_masque(forme, rects):
    m = np.zeros(forme, bool)
    for x0, y0, x1, y1 in rects:
        m[y0:y1, x0:x1] = True
    return m


def fond_lisse(img, connu, sigma):
    """Fond basse fréquence par convolution normalisée (pixels connus)."""
    w = connu.astype(float)
    num = flou(img * w[..., None], sigma)
    den = flou(w, sigma)
    s = sigma
    while (den < 1e-3).any() and s < 64:
        s *= 2
        num2 = flou(img * w[..., None], s)
        den2 = flou(w, s)
        trou = den < 1e-3
        num[trou] = num2[trou]
        den[trou] = den2[trou]
    return num / np.maximum(den, 1e-9)[..., None]


def _boite(m, marge, forme):
    ys, xs = np.nonzero(m)
    h, w = forme
    return (max(0, xs.min() - marge), max(0, ys.min() - marge),
            min(w, xs.max() + 1 + marge), min(h, ys.max() + 1 + marge))


def effacer(img, masque, zone, sigma=3.0, texture=True, dmin=3, dmax=12, graine=1, decs=None):
    """Remplace les pixels de `masque` : fond basse fréquence estimé sur les
    pixels connus de `zone`, plus (si `texture`) le grain haute fréquence
    recopié d'un point connu voisin (décalages tirés au hasard, les plus
    petits d'abord ; un même décalage couvre tout ce qu'il peut, ce qui
    garde des pans de grain cohérents)."""
    if not masque.any():
        return img
    x0, y0, x1, y1 = _boite(masque | False, int(3 * dmax + 4 * sigma), masque.shape)
    sous = img[y0:y1, x0:x1]
    m = masque[y0:y1, x0:x1]
    connu = zone[y0:y1, x0:x1] & ~m
    L = fond_lisse(sous, connu, sigma)
    o = img.copy()
    if not texture:
        so = sous.copy()
        so[m] = L[m]
        o[y0:y1, x0:x1] = so
        return o
    H = sous - L
    reste = m.copy()
    rng = np.random.default_rng(graine)
    if decs:
        # motif régulier : multiples des décalages donnés, du plus court au plus long
        base = list(decs)
        decs = []
        for k in range(1, 8):
            for dy, dx in base:
                for sg in (1, -1):
                    d = (sg * k * dy, sg * k * dx)
                    if d not in decs and max(abs(d[0]), abs(d[1])) <= 3 * dmax:
                        decs.append(d)
        decs.sort(key=lambda d: d[0] * d[0] + d[1] * d[1])
    else:
        decs = [(dy, dx) for dy in range(-dmax, dmax + 1) for dx in range(-dmax, dmax + 1)
                if dmin <= max(abs(dy), abs(dx)) <= dmax]
        rng.shuffle(decs)
        decs.sort(key=lambda d: max(abs(d[0]), abs(d[1])) // 4)
    remp = np.zeros_like(sous)
    for dy, dx in decs:
        src_ok = decaler(connu, -dy, -dx, False)  # connu en (y+dy, x+dx)
        prend = reste & src_ok
        if prend.any():
            Hs = decaler(H, -dy, -dx)
            remp[prend] = Hs[prend]
            reste &= ~prend
        if not reste.any():
            break
    so = sous.copy()
    so[m] = L[m] + remp[m]
    o[y0:y1, x0:x1] = np.clip(so, 0, 255)
    return o


def effacer_grain(img, masque, sources, sigma=6.0, flou_grain=0.6, graine=1):
    """Comme effacer(), mais le grain est synthétique : bruit gaussien de même
    écart type (par canal) et de même corrélation entre canaux que le grain
    mesuré sur `sources`. Pour un fond bruité sans motif (écran LCD)."""
    if not masque.any():
        return img
    x0, y0, x1, y1 = _boite(masque, int(4 * sigma), masque.shape)
    sous = img[y0:y1, x0:x1]
    m = masque[y0:y1, x0:x1]
    src = sources[y0:y1, x0:x1] & ~m
    L = fond_lisse(sous, src, sigma)
    H = (sous - fond_lisse(sous, src, 1.5))[src]
    cov = np.cov(H.T)
    rng = np.random.default_rng(graine)
    bruit = rng.normal(size=sous.shape)
    if flou_grain:
        bruit = np.stack([flou(bruit[..., c], flou_grain) for c in range(3)], -1)
        bruit /= bruit.reshape(-1, 3).std(0)
    A = np.linalg.cholesky(cov + np.eye(3) * 1e-6)
    grain = bruit @ A.T
    so = sous.copy()
    so[m] = L[m] + grain[m]
    o = img.copy()
    o[y0:y1, x0:x1] = np.clip(so, 0, 255)
    return o


def masque_ecart(img, rect, sens, seuil, zone=None, sigma=4.0, dil=1):
    """Pixels de texte dans `rect` : plus sombres (sens -1), plus clairs
    (sens +1) ou différents (sens 0) du fond lissé d'au moins `seuil`
    (luminance)."""
    h, w = img.shape[:2]
    x0, y0, x1, y1 = rect
    r = rect_masque((h, w), [rect])
    if zone is not None:
        r &= zone
    lum = img.mean(2)
    # première estimation : percentiles par ligne
    sous = lum[y0:y1, x0:x1]
    ref = np.percentile(sous, 70 if sens < 0 else 30, axis=1)[:, None]
    m0 = np.zeros((h, w), bool)
    m0[y0:y1, x0:x1] = ((sous - ref) * sens if sens else np.abs(sous - np.median(sous, axis=1)[:, None])) > seuil / 2
    m0 &= r
    zl = rect_masque((h, w), [(max(0, x0 - 6), max(0, y0 - 6), min(w, x1 + 6), min(h, y1 + 6))])
    if zone is not None:
        zl &= zone
    bx0, by0, bx1, by1 = max(0, x0 - 20), max(0, y0 - 20), min(w, x1 + 20), min(h, y1 + 20)
    m = m0
    for _ in range(3):
        L = np.zeros((h, w))
        L[by0:by1, bx0:bx1] = fond_lisse(img[by0:by1, bx0:bx1], (zl & ~dilater(m, 2))[by0:by1, bx0:bx1], sigma).mean(2)
        m = (((lum - L) * sens if sens else np.abs(lum - L)) > seuil) & r
    return dilater(m, dil) & (r if zone is None else zone)


# ----------------------------------------------------------------------------
# Texte

class Polices:
    def __init__(self, dossiers):
        self.dossiers = dossiers
        self.cache = {}

    def chemin(self, nom):
        f = POLICES[nom]
        for d in self.dossiers:
            p = os.path.join(d, f)
            if os.path.exists(p):
                return p
        raise SystemExit(f'police {f} introuvable (dossiers : {", ".join(self.dossiers)})')

    def police(self, nom, taille, poids=None):
        cle = (nom, round(taille * 64), poids)
        if cle not in self.cache:
            f = ImageFont.truetype(self.chemin(nom), taille)
            if nom in VARIABLES:
                f.set_variation_by_axes([poids or 400])
            self.cache[cle] = f
        return self.cache[cle]


class Texte:
    """Masque de texte (float 0..1) avec ligne de base et hauteur de capitale.

    style : police, taille, poids, ss (suréchantillonnage), espacement (px
    entre lettres), echelle_x (étirement horizontal), interligne (px entre
    lignes de base), align ('g', 'c', 'd')."""

    def __init__(self, polices, texte, police='sans', taille=12, poids=None, ss=1,
                 espacement=0.0, echelle_x=1.0, interligne=None, align='c', pas=None):
        f = polices.police(police, taille * ss, poids)
        asc, desc = f.getmetrics()
        lignes = texte.split('\n')
        il = (interligne or (asc + desc) / ss) * ss
        imgs = []
        for t in lignes:
            if pas:
                # chasse fixe : chaque lettre centrée dans une case de `pas` px
                xs = [i * pas * ss + (pas * ss - f.getlength(ch)) / 2 for i, ch in enumerate(t)]
                larg = int(math.ceil(len(t) * pas * ss)) + 4 * ss
            elif espacement:
                xs, x = [], 0.0
                for ch in t:
                    xs.append(x)
                    x += f.getlength(ch) + espacement * ss
                larg = int(math.ceil(x - espacement * ss)) + 4 * ss
            else:
                larg = int(math.ceil(f.getlength(t))) + 4 * ss
            im = Image.new('L', (max(larg, 1) + 4 * ss, asc + desc + 4 * ss), 0)
            d = ImageDraw.Draw(im)
            if pas or espacement:
                for ch, x in zip(t, xs):
                    d.text((2 * ss + x, 2 * ss), ch, font=f, fill=255)
            else:
                d.text((2 * ss, 2 * ss), t, font=f, fill=255)
            if echelle_x != 1.0:
                im = im.resize((max(1, round(im.width * echelle_x)), im.height), Image.LANCZOS)
            imgs.append(im)
        W = max(i.width for i in imgs)
        H = int(math.ceil(il * (len(imgs) - 1))) + imgs[0].height
        tout = Image.new('L', (W, H), 0)
        for i, im in enumerate(imgs):
            bb = im.getbbox() or (0, 0, 0, 0)
            encre = bb[2] - bb[0]
            if align == 'g':
                x = 0
            elif align == 'd':
                x = W - im.width
            else:
                x = (W - encre) // 2 - bb[0]
            y = round(il * i)
            tout.paste(Image.composite(im, tout.crop((x, y, x + im.width, y + im.height)), im), (x, y))
        base = 2 * ss + asc
        if ss > 1:
            tout = tout.resize((max(1, round(tout.width / ss)), max(1, round(tout.height / ss))), Image.BOX)
        self.m = np.asarray(tout, float) / 255.0
        self.base = base / ss
        self.dern_base = self.base + il * (len(lignes) - 1) / ss
        # hauteur de capitale
        hh = Image.new('L', (int(taille * ss * 2) + 8, asc + desc + 8), 0)
        ImageDraw.Draw(hh).text((2, 2), 'H', font=f, fill=255)
        bb = hh.getbbox()
        self.cap = ((2 + asc) - bb[1]) / ss if bb else taille * 0.7
        ys, xs = np.nonzero(self.m > 0.02)
        self.encre = (xs.min(), ys.min(), xs.max() + 1, ys.max() + 1) if len(xs) else (0, 0, 0, 0)

    @property
    def largeur(self):
        return self.encre[2] - self.encre[0]

    def position(self, rect, h='c', v='cap'):
        """Coin haut-gauche du masque pour le placer dans rect (x0,y0,x1,y1) :
        h = g/c/d sur l'encre ; v = 'cap' (capitales centrées), 'encre'
        (encre centrée), ou un nombre = ordonnée de la première ligne de base."""
        x0, y0, x1, y1 = rect
        e = self.encre
        if h == 'g':
            x = x0 - e[0]
        elif h == 'd':
            x = x1 - e[2]
        else:
            x = (x0 + x1 - (e[0] + e[2])) / 2
        if isinstance(v, (int, float)) and not isinstance(v, bool):
            y = v - self.base
        elif v == 'encre':
            y = (y0 + y1 - (e[1] + e[3])) / 2
        else:
            haut = self.base - self.cap
            y = (y0 + y1 - (haut + self.dern_base)) / 2
        return round(x), round(y)


def ajuster(polices, texte, largeur_max, echelle_min=0.75, **style):
    """Texte qui tient dans largeur_max : étirement horizontal réduit si
    besoin (jusqu'à echelle_min), sinon erreur."""
    t = Texte(polices, texte, **style)
    if t.largeur <= largeur_max:
        return t
    ex = style.pop('echelle_x', 1.0)
    e = ex * largeur_max / t.largeur
    while e >= echelle_min:
        t = Texte(polices, texte, echelle_x=e, **style)
        if t.largeur <= largeur_max:
            return t
        e -= 0.01
    raise SystemExit(f'« {texte} » ne tient pas dans {largeur_max} px')


def poser(img, t, xy, couleur, ombres=(), contour=None, lueurs=(), opacite=1.0):
    """Compose le texte t en xy sur img (H,W,3 float). Effets :
    lueurs : [(sigma, couleur, force)] ; ombres : [(dx, dy, couleur, sigma,
    opacité)] ; contour : (rayon, couleur). couleur : (r,g,b) ou
    ('degrade', haut, bas) sur la hauteur de l'encre."""
    h, w = img.shape[:2]
    M = np.zeros((h, w))
    x, y = xy
    mh, mw = t.m.shape
    xa, ya = max(0, x), max(0, y)
    xb, yb = min(w, x + mw), min(h, y + mh)
    if xb <= xa or yb <= ya:
        return img
    M[ya:yb, xa:xb] = t.m[ya - y:yb - y, xa - x:xb - x]
    o = img.copy()
    for s, c, f in lueurs:
        G = np.clip(flou(M, s) * f, 0, 1)[..., None]
        o = o * (1 - G) + np.array(c, float) * G
    for dx, dy, c, s, op in ombres:
        S = np.clip(flou(decaler(M, dy, dx), s) * op, 0, 1)[..., None]
        o = o * (1 - S) + np.array(c, float) * S
    if contour:
        r, c = contour
        C = np.clip(dilater(M, r), 0, 1)[..., None]
        o = o * (1 - C) + np.array(c, float) * C
    if isinstance(couleur, tuple) and couleur and couleur[0] == 'degrade':
        _, ch, cb = couleur
        y0, y1 = y + t.encre[1], y + t.encre[3]
        k = np.clip((np.arange(h) - y0) / max(1, y1 - y0 - 1), 0, 1)[:, None, None]
        col = np.array(ch, float) * (1 - k) + np.array(cb, float) * k
    else:
        col = np.array(couleur, float)
    A = (M * opacite)[..., None]
    o = o * (1 - A) + col * A
    return o


def couverture(t, xy, forme):
    h, w = forme
    M = np.zeros((h, w))
    x, y = xy
    mh, mw = t.m.shape
    xa, ya, xb, yb = max(0, x), max(0, y), min(w, x + mw), min(h, y + mh)
    M[ya:yb, xa:xb] = t.m[ya - y:yb - y, xa - x:xb - x]
    return M


class TexteTourne:
    """Texte tourné de `angle` degrés (sens trigonométrique, comme
    Image.rotate : un angle négatif fait descendre la ligne vers la droite)."""

    def __init__(self, t, angle):
        ss = 4
        im = Image.fromarray(np.round(t.m * 255).astype(np.uint8))
        im = im.resize((im.width * ss, im.height * ss), Image.BICUBIC)
        # centre de l'encre (capitales) comme pivot
        e = t.encre
        cx = (e[0] + e[2]) / 2 * ss
        cy = (t.base - t.cap / 2) * ss
        pad = max(im.width, im.height)
        grand = Image.new('L', (im.width + 2 * pad, im.height + 2 * pad), 0)
        grand.paste(im, (pad, pad))
        grand = grand.rotate(angle, resample=Image.BICUBIC, center=(cx + pad, cy + pad))
        bb = grand.getbbox() or (0, 0, 1, 1)
        x0 = (bb[0] // ss) * ss
        y0 = (bb[1] // ss) * ss
        x1 = -(-bb[2] // ss) * ss
        y1 = -(-bb[3] // ss) * ss
        grand = grand.crop((x0, y0, x1, y1)).resize(((x1 - x0) // ss, (y1 - y0) // ss), Image.BOX)
        self.m = np.asarray(grand, float) / 255.0
        self.pivot = ((cx + pad - x0) / ss, (cy + pad - y0) / ss)
        ys, xs = np.nonzero(self.m > 0.02)
        self.encre = (xs.min(), ys.min(), xs.max() + 1, ys.max() + 1)
        self.base = 0
        self.cap = 0

    def position(self, centre):
        return round(centre[0] - self.pivot[0]), round(centre[1] - self.pivot[1])


def composantes(m):
    """Composantes connexes (8-voisinage) d'un masque booléen : liste de
    tableaux (ys, xs), les plus grandes d'abord."""
    lab = np.zeros(m.shape, np.int32)
    h, w = m.shape
    sortie = []
    ys0, xs0 = np.nonzero(m)
    for y0, x0 in zip(ys0, xs0):
        if lab[y0, x0]:
            continue
        n = len(sortie) + 1
        pile = [(y0, x0)]
        lab[y0, x0] = n
        pts = []
        while pile:
            y, x = pile.pop()
            pts.append((y, x))
            for dy in (-1, 0, 1):
                for dx in (-1, 0, 1):
                    yy, xx = y + dy, x + dx
                    if 0 <= yy < h and 0 <= xx < w and m[yy, xx] and not lab[yy, xx]:
                        lab[yy, xx] = n
                        pile.append((yy, xx))
        a = np.array(pts)
        sortie.append((a[:, 0], a[:, 1]))
    sortie.sort(key=lambda c: -len(c[0]))
    return sortie


def angle_rectangle(ys, xs):
    """Angle (degrés, sens de Image.rotate) du rectangle d'aire minimale
    contenant les points : inclinaison d'un cadre dessiné de biais."""
    best = None
    for a10 in range(-450, 451):
        a = math.radians(a10 / 10)
        u = xs * math.cos(a) + ys * math.sin(a)
        v = -xs * math.sin(a) + ys * math.cos(a)
        aire = (u.max() - u.min()) * (v.max() - v.min())
        if best is None or aire < best[0]:
            best = (aire, a10 / 10)
    return -best[1]


def reprendre(img, base, masque, connu, sigma=4.0):
    """Pixels de `masque` repris de `base` (même dessin sans le texte), avec
    correction basse fréquence de l'écart img - base mesuré sur `connu`."""
    if not masque.any():
        return img
    x0, y0, x1, y1 = _boite(masque, int(6 * sigma), masque.shape)
    d = (img - base)[y0:y1, x0:x1]
    c = fond_lisse(d, connu[y0:y1, x0:x1] & ~masque[y0:y1, x0:x1], sigma)
    o = img.copy()
    sous = o[y0:y1, x0:x1]
    m = masque[y0:y1, x0:x1]
    sous[m] = (base[y0:y1, x0:x1] + c)[m]
    o[y0:y1, x0:x1] = np.clip(sous, 0, 255)
    return o


def treillis(img, zone, rmax=8, n=6):
    """Décalages qui reproduisent un motif régulier (grille d'écran LCD) :
    les plus fortes autocorrélations du grain (image moins fond lissé) sur
    les pixels de `zone`. Sert de liste de décalages à effacer()."""
    L = fond_lisse(img, zone, 2.0)
    H = (img - L).mean(2)
    r = []
    for dy in range(-rmax, rmax + 1):
        for dx in range(-rmax, rmax + 1):
            if (dy, dx) == (0, 0):
                continue
            z2 = zone & decaler(zone, dy, dx, False)
            if z2.sum() < 30:
                continue
            a = H[z2]
            b = decaler(H, dy, dx)[z2]
            c = (a * b).sum() / math.sqrt((a * a).sum() * (b * b).sum() + 1e-9)
            r.append((c, dy, dx))
    r.sort(reverse=True)
    return [(dy, dx) for c, dy, dx in r[:n] if c > 0.3]


# ----------------------------------------------------------------------------
# Recettes : une fonction par image (ou groupe d'images de même dessin).
# Chacune reçoit le contexte et rend {rang: (tableau RGB float, alpha ou None)}.

RECETTES = {}


def recette(*rangs, priorite=1, quoi=''):
    def deco(fn):
        for n in rangs:
            RECETTES[n] = (fn, priorite, quoi)
        return fn
    return deco


class Contexte:
    def __init__(self, source, textes, polices):
        self.source = source
        self.textes = textes
        self.polices = polices
        self.manque = []

    def rgb(self, n):
        im = self.source.image(n)
        a = np.asarray(im.convert('RGBA'), float)
        return a[..., :3].copy(), a[..., 3].copy(), im.mode

    def t(self, n, cle):
        v = self.textes.get((n, cle))
        if v is None:
            self.manque.append(f'{n:04d}\t{cle}')
        return v


# --- Calendrier (0009) ------------------------------------------------------

CAL_CASE = (0x66, 0x38)        # case d'un jour, 6 par rangée, à partir de y = 0x51
CAL_BOITE = (6, 5, 29, 37)     # petite case du mois dans la case du jour
CAL_ENCRE = (105, 54, 15)
CAL_VIDE = 29                  # case sans date (fond de la petite case)


@recette(9, quoi='calendrier : mois des cases de date')
def r_calendrier(cx):
    img, al, _ = cx.rgb(9)
    def case(i):
        return (i % 6) * CAL_CASE[0], (i // 6) * CAL_CASE[1] + 0x51
    bx0, by0, bx1, by1 = CAL_BOITE
    vx, vy = case(CAL_VIDE)
    gabarit = img[vy + by0:vy + by1, vx + bx0:vx + bx1].copy()
    for i in range(CAL_VIDE):
        mois = 12 if i < 8 else 1
        texte = cx.t(9, f'mois.{mois}')
        if texte is None:
            continue
        x, y = case(i)
        img[y + by0:y + by1, x + bx0:x + bx1] = gabarit
        boite = (x + bx0, y + by0, x + bx1, y + by1)
        # mois abrégé, en ligne, centré (gras, suréchantillonné : même
        # graisse que les chiffres) ; resserré si besoin
        t = ajuster(cx.polices, texte, 21, echelle_min=0.6, police='sans', poids=700, taille=13, ss=4)
        img = poser(img, t, t.position(boite, 'c', 'cap'), CAL_ENCRE)
    return {9: (img, None)}


# --- Étiquettes de la carte (0001 à 0003) -----------------------------------

# rangées de la planche (80×64 par état) ; None : déjà en anglais
CARTE_LIEUX = [None, None, 'gare', 'hiiragi', 'parc', 'superette', 'maison',
               'kiriko', 'ryo', 'kei', 'carrefour', None]


@recette(1, 2, 3, quoi='carte : étiquettes des 12 lieux (jour, soir, nuit)')
def r_carte(cx):
    sortie = {}
    for n in (1, 2, 3):
        img, al, _ = cx.rgb(n)
        h, w = al.shape
        for k, lieu in enumerate(CARTE_LIEUX):
            texte = cx.t(1, f'lieu.{lieu}') if lieu else None
            if texte is None:
                continue
            for etat in (0, 1):
                x0, y0 = etat * 80, k * 64
                bande = (x0 + 2, y0 + 49, x0 + 76, y0 + 61)
                zone = rect_masque((h, w), [bande])
                m = dilater(al > 0, 1) & zone
                img = effacer(img, m, zone, sigma=2.5, texture=False)
                al[y0:y0 + 64, x0:x0 + 80] = 0
                t = ajuster(cx.polices, texte, 64, police="sans", poids=400, taille=12.4,
                            espacement=1.0, echelle_x=1.2)
                xy = t.position((x0 + 2, y0 + 50, x0 + 77, y0 + 60), 'c', 'cap')
                img = poser(img, t, xy, (255, 255, 255))
                c = couverture(t, xy, (h, w))
                al = np.maximum(al, np.round(c * 255))
        sortie[n] = (img, al)
    return sortie


# --- GAME INFO. (0013) ------------------------------------------------------

INFO_RANGS = ['parfait', 'presque', 'assez', 'plutot', 'vaguement', 'debut']


@recette(13, quoi='GAME INFO. : en-têtes, libellés, six rangs')
def r_info(cx):
    img, al, _ = cx.rgb(13)
    h, w = img.shape[:2]
    # en-têtes sur le dégradé du panneau
    # (rectangle du texte japonais, intérieur du cadre, ligne de base)
    for cle, rect, inter, base in (('entete.historique', (22, 36, 134, 58), (17, 36, 200, 59), 53),
                                   ('entete.partie', (22, 150, 136, 172), (17, 150, 200, 173), 167)):
        texte = cx.t(13, cle)
        if texte is None:
            continue
        zone = rect_masque((h, w), [inter])
        m = masque_ecart(img, rect, 0, 8, zone=zone, dil=2)
        img = effacer(img, m, zone, sigma=3, texture=False)
        t = Texte(cx.polices, texte, police='serif', taille=17)
        img = poser(img, t, t.position((28, 0, 0, 0), 'g', base), (119, 62, 2))
    # libellés dans les cases unies ; la case « CG » est allongée vers la
    # droite (x 83 à 104, champ clair du pourcentage, que le moteur écrit à
    # partir de x = 109) : l'anglais ne tient pas dans les 47 px d'origine
    for cle, boite, larg in (('libelle.cg', (35, 70, 105, 88), 66), ('libelle.epilogues', (35, 92, 139, 110), 100)):
        texte = cx.t(13, cle)
        if texte is None:
            continue
        x0, y0, x1, y1 = boite
        img[y0:y1, x0:x1] = img[y0 + 1, x0 + 1]
        t = ajuster(cx.polices, texte, larg, echelle_min=0.7, police='serif-gras', taille=13)
        img = poser(img, t, t.position((x0 + 3, y0, x1 - 2, y1), 'g', 'cap'), (128, 86, 14))
    # six cases de rang (colonne de droite), puis celle du panneau
    for k, rang in enumerate(INFO_RANGS):
        texte = cx.t(13, f'rang.{rang}')
        if texte is None:
            continue
        x0, y0 = 300, k * 24 + 2
        img[y0:y0 + 20, x0:x0 + 116] = (0xff, 0xf9, 0x9d)
        t = ajuster(cx.polices, texte, 110, police='sans', poids=400, taille=15)
        img = poser(img, t, t.position((x0, y0, x0 + 116, y0 + 20), 'c', 'cap'), (116, 74, 0))
    img[114:138, 119:239] = img[5 * 24:5 * 24 + 24, 298:418]
    return {13: (img, None)}


# --- Salle de musique (0000 boutons, 0019 fond) -----------------------------

MUSIQUE_TITRES = {1: 'titre.01', 2: 'titre.02', 3: 'titre.03', 8: 'titre.08',
                  10: 'titre.10', 11: 'titre.11', 14: 'titre.14'}
MUSIQUE_BOUTON = (192, 40)
MUSIQUE_ENCRE = {0: (34, 26, 131), 1: (131, 26, 34)}   # bleu, rose
# Titres d'origine (mesurés sur 0000) : gothique fine en chasse fixe, une
# lettre tous les 13,5 px environ, capitales de 12 px (lignes 14 à 25 du
# bouton), trait de 2 px ; texte de x = 41 à 184 au plus (biseau à 188).
MUSIQUE_PAS = 13.5
MUSIQUE_X = (41, 184)
MUSIQUE_STYLE = dict(police='sans', poids=400, taille=16.6, ss=4)


def titre_musique(cx, texte):
    """Même série que les titres d'origine : chasse fixe de 13,5 px quand le
    titre tient ; sinon la même police à chasse proportionnelle, l'espace
    restant réparti entre les lettres (3 px au plus), resserrée un peu si
    elle déborde encore."""
    larg = MUSIQUE_X[1] - MUSIQUE_X[0]
    if len(texte) * MUSIQUE_PAS <= larg + 4:
        return Texte(cx.polices, texte, pas=MUSIQUE_PAS, **MUSIQUE_STYLE)
    nat = Texte(cx.polices, texte, **MUSIQUE_STYLE).largeur
    esp = min(3.0, max(0.0, (larg - nat) / max(1, len(texte) - 1)))
    return ajuster(cx.polices, texte, larg, echelle_min=0.9, espacement=esp, **MUSIQUE_STYLE)


def bouton_musique(cx, img, piste, etat, texte):
    h, w = img.shape[:2]
    x0, y0 = etat * MUSIQUE_BOUTON[0], (piste - 1) * MUSIQUE_BOUTON[1]
    zone = rect_masque((h, w), [(x0 + 4, y0 + 7, x0 + 188, y0 + 33)])
    m = masque_ecart(img, (x0 + 38, y0 + 10, x0 + 186, y0 + 29), -1, 40, zone=zone, dil=1)
    img = effacer(img, m, zone, sigma=3, texture=True, dmin=3, dmax=9, graine=piste * 2 + etat)
    t = titre_musique(cx, texte)
    img = poser(img, t, t.position((x0 + MUSIQUE_X[0], 0, 0, 0), 'g', y0 + 26), MUSIQUE_ENCRE[etat])
    return img


@recette(0, 19, quoi='salle de musique : titres des morceaux (boutons et fond)')
def r_musique(cx):
    img, al, _ = cx.rgb(0)
    orig = img.copy()
    for piste, cle in MUSIQUE_TITRES.items():
        texte = cx.t(0, cle)
        if texte is None:
            continue
        for etat in (0, 1):
            img = bouton_musique(cx, img, piste, etat, texte)
    fond, alf, _ = cx.rgb(19)
    bw, bh = MUSIQUE_BOUTON
    for piste in MUSIQUE_TITRES:
        k = piste - 1
        x, y = 48 + (k // 8) * 204, 48 + (k % 8) * 40
        # le fond porte les boutons bleus à l'identique : contrôle avant de remplacer
        if not np.array_equal(fond[y:y + bh, x:x + bw], orig[k * bh:(k + 1) * bh, 0:bw]):
            raise SystemExit(f'0019 : bouton {piste} différent de 0000, recette à revoir')
        fond[y:y + bh, x:x + bw] = img[k * bh:(k + 1) * bh, 0:bw]
    return {0: (img, None), 19: (fond, alf)}


# --- Cartes tenues à la main (0216 vœux de Kei, 0217 carte de Tadasuke) ----
# Même main, même carte dessinée de biais : les lignes d'écriture montent de
# 33 à 34° vers la droite. Le pouce passe devant l'écriture (le texte anglais
# passe dessous) et projette une ombre grise sur la carte.

CARTE_POUCE = [(232, 360), (234, 333), (239, 324), (250, 317), (262, 313), (275, 315), (283, 319),
               (292, 325), (302, 332), (312, 341), (322, 351), (332, 362), (332, 480), (222, 480)]
CARTE_BORDS = [(0, 187), (228, 470), (640, 178), (640, 105), (537, 0), (0, 0)]
CARTE_ENCRE = (32, 30, 30)


def polygone(forme, pts):
    im = Image.new('L', (forme[1], forme[0]), 0)
    ImageDraw.Draw(im).polygon([tuple(p) for p in pts], fill=255)
    return np.asarray(im) > 0


def bande(forme, p0, p1, d):
    """Rectangle de demi-largeur d autour du segment p0-p1."""
    (x0, y0), (x1, y1) = p0, p1
    L = math.hypot(x1 - x0, y1 - y0)
    nx, ny = -(y1 - y0) / L * d, (x1 - x0) / L * d
    return polygone(forme, [(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)])


def carte_blanche(img):
    r, g, b = img[..., 0], img[..., 1], img[..., 2]
    return (np.abs(r - b) < 25) & (np.abs(r - g) < 25) & (img.mean(2) > 150)


def effacer_encre(img, zone, dil=3.0):
    """Efface l'encre noire de `zone` sur le papier blanc : tout pixel plus
    sombre que le papier lissé (pris sur le blanc franc), et le halo du trait ;
    l'ombre grise du pouce reste (seul un trait franchement noir y est pris)."""
    lum = img.mean(2)
    papier = carte_blanche(img)
    fond = fond_lisse(img, papier & (lum > 235), 4.0).mean(2)
    pouce = polygone(lum.shape, CARTE_POUCE)
    ombre = dilater(pouce, 45) & ~pouce & papier
    # dans l'ombre : écart au papier ombré (lissé sur tout le papier clair)
    fond_o = fond_lisse(img, papier & (lum > 170), 3.0).mean(2)
    m = zone & ((((fond - lum) > 4) & ~ombre) | (ombre & ((fond_o - lum) > 12)) | (lum < 150))
    m = dilater(m, dil) & zone
    return effacer(img, m, (dilater(papier, 1) & ~dilater(pouce, 1)) | m, sigma=2.0, texture=False)


def ecrire_de_biais(cx, img, texte, angle, centre, couleur, cale='c', sous_le_pouce=True, epais=0, lueurs=(), **style):
    """Texte tourné de `angle` ; `centre` en coordonnées de l'image ; cale
    'g' ou 'd' : `centre` est alors le début ou la fin de la ligne."""
    t = Texte(cx.polices, texte, ss=4, **style)
    if epais:
        t.m = np.clip(flou(dilater(t.m, epais), 0.5), 0, 1)
    a = math.radians(angle)
    if cale in ('g', 'd'):
        dx = t.largeur / 2 * (1 if cale == 'g' else -1)
        centre = (centre[0] + dx * math.cos(a), centre[1] - dx * math.sin(a))
    tt = TexteTourne(t, angle)
    o = poser(img, tt, tt.position(centre), couleur, lueurs=lueurs)
    if sous_le_pouce:
        p = polygone(img.shape[:2], CARTE_POUCE)
        o[p] = img[p]
    return o


def le_long(angle, u, n):
    """Point d'abscisse u le long des lignes d'écriture et d'ordonnée n
    perpendiculaire (repère tourné de `angle`, origine en haut à gauche)."""
    a = math.radians(angle)
    return (u * math.cos(a) + n * math.sin(a), -u * math.sin(a) + n * math.cos(a))


@recette(216, priorite=2, quoi='carte de vœux de Kei : texte jaune de la photo, mots écrits à la main')
def r_carte_voeux(cx):
    img, al, _ = cx.rgb(216)
    F = img.shape[:2]
    A = 33.0
    # 1. écriture au stylo : deux lignes et la signature, le long de la carte
    zone = np.zeros(F, bool)
    for p0, p1, d in [((165, 360), (335, 245), 21), ((255, 330), (462, 190), 21), ((466, 222), (636, 124), 27)]:
        zone |= bande(F, p0, p1, d)
    zone &= ~polygone(F, CARTE_POUCE)
    img = effacer_encre(img, zone, dil=2.5)
    # 2. texte jaune imprimé sur la photo (colonnes verticales)
    jz = np.zeros(F, bool)
    for p0, p1, d in [((-5, 62), (110, 215), 24), ((120, 232), (186, 300), 22), ((292, -10), (410, 122), 24)]:
        jz |= bande(F, p0, p1, d)
    photo = ~dilater(carte_blanche(img), 2) & (img.mean(2) > 40)
    G = fond_lisse(img, photo & ~jz, 6.0)
    jaune = ((img - G)[..., 1] > 30) | ((img[..., 1] - img[..., 2]) - (G[..., 1] - G[..., 2]) > 40)
    m = dilater(jz & photo & jaune, 1.5) & jz & photo
    img = effacer(img, m, photo | m, sigma=3.0, texture=True, dmin=4, dmax=12, graine=216)
    # 3. anglais : jaune au pinceau fin sur la photo, encre au stylo dessous
    JAUNE = (255, 250, 100)
    lueur = [(1.2, JAUNE, 0.35)]
    img = ecrire_de_biais(cx, img, cx.t(216, 'voeux'), A, le_long(A, 232, 262), JAUNE, sous_le_pouce=False,
                          lueurs=lueur, police='pinceau-fin', taille=25)
    img = ecrire_de_biais(cx, img, cx.t(216, 'date'), A, le_long(A, -62, 328), JAUNE, 'g', sous_le_pouce=False,
                          lueurs=lueur, police='pinceau-fin', taille=18)
    main = dict(police='main', poids=500)
    img = ecrire_de_biais(cx, img, cx.t(216, 'ligne1'), A, le_long(A, -52, 392), CARTE_ENCRE, 'g', taille=22, **main)
    img = ecrire_de_biais(cx, img, cx.t(216, 'ligne2'), A, le_long(A, 92, 420), CARTE_ENCRE, 'g', taille=22, **main)
    img = ecrire_de_biais(cx, img, cx.t(216, 'signature'), A, le_long(A, 442, 452), CARTE_ENCRE, 'd', taille=24, **main)
    return {216: (img, al)}


@recette(217, priorite=2, quoi='carte de Tadasuke : « meilleur ami » et le prénom au pinceau')
def r_carte_tadasuke(cx):
    img, al, _ = cx.rgb(217)
    F = img.shape[:2]
    r, g, b = img[..., 0], img[..., 1], img[..., 2]
    rouge = (r - g > 60) & (r - b > 60)                       # sceau : reste
    decor = polygone(F, [(0, 0), (372, 0), (368, 62), (335, 122), (262, 150), (150, 152), (40, 62), (0, 42)])
    peau = (r > 180) & (r - b > 50) & (g > 100)
    zone = (~dilater(~polygone(F, CARTE_BORDS), 4) & ~decor & ~dilater(rouge, 3)
            & ~polygone(F, CARTE_POUCE) & ~dilater(peau, 2))
    img = effacer_encre(img, zone, dil=3.5)
    A = 34.0
    img = ecrire_de_biais(cx, img, cx.t(217, 'ami'), A, (182, 232), CARTE_ENCRE, epais=0.8, police='pinceau', taille=33)
    img = ecrire_de_biais(cx, img, cx.t(217, 'nom'), A, (452, 188), CARTE_ENCRE, epais=2.2, police='pinceau', taille=66)
    return {217: (img, al)}


# --- Cartons et génériques (plein écran) ------------------------------------
# La plupart ont dans l'archive la même image sans texte : on part de
# celle-là (aucune reconstruction). Texte blanc à ombre portée douce
# (mesurée : décalage d'environ (2, 2), flou), ou texte lumineux (0556, 0607).

OMBRE_CARTON = [(2, 2, (0, 0, 0), 1.3, 0.85)]


def lignes_carton(cx, img, n, cle, centre, taille, police='serif-gras', interligne=None,
                  align='c', gauche=None, droite_max=626, couleur=(253, 253, 253),
                  ombres=OMBRE_CARTON, contour=None, lueurs=(), ss=4):
    """Texte (une ou plusieurs lignes, \\n dans le TSV) centré sur `centre`
    (x, y du milieu des capitales du bloc) ; `gauche` : aligné à gauche sur
    cet x, décalé vers la gauche si la ligne la plus longue dépasse
    `droite_max`."""
    texte = cx.t(n, cle)
    if texte is None:
        return img, False
    t = Texte(cx.polices, texte, police=police, taille=taille, ss=ss,
              interligne=interligne, align='g' if gauche is not None else align)
    cxx, cyy = centre
    if gauche is not None:
        x = min(gauche, droite_max - t.largeur)
        if x < 14:
            raise SystemExit(f'{n:04d} {cle} : texte trop large ({t.largeur} px)')
        xy = t.position((x, cyy, 0, cyy), 'g', 'cap')
    else:
        if t.largeur > 640 - 28:
            raise SystemExit(f'{n:04d} {cle} : texte trop large ({t.largeur} px)')
        xy = t.position((cxx - 1, cyy, cxx + 1, cyy), 'c', 'cap')
    return poser(img, t, xy, couleur, ombres=ombres, contour=contour, lueurs=lueurs), True


def carton_simple(cx, n, fond_n, blocs):
    """Blocs de texte sur le fond `fond_n`. Les blocs alignés à gauche
    partagent la même marge : décalée vers la gauche ensemble si le plus
    large dépasse `droite_max` (626 par défaut)."""
    img, _, _ = cx.rgb(fond_n)
    alignes = [b for b in blocs if b.get('gauche') is not None]
    if alignes:
        g = min(b['gauche'] for b in alignes)
        for b in alignes:
            texte = cx.t(n, b['cle'])
            if texte is None:
                continue
            t = Texte(cx.polices, texte, police=b.get('police', 'serif-gras'), taille=b['taille'], ss=4,
                      interligne=b.get('interligne'), align='g')
            g = min(g, b.get('droite_max', 626) - t.largeur)
        for b in alignes:
            b['gauche'] = g
    for b in blocs:
        img, _ = lignes_carton(cx, img, n, **b)
    return img


@recette(569, 570, 571, 572, priorite=2, quoi='bonus : cartons sur la pierre (fond 0568)')
def r_cartons_pierre(cx):
    return {
        569: (carton_simple(cx, 569, 568, [dict(cle='texte', centre=(321, 229), taille=46)]), None),
        570: (carton_simple(cx, 570, 568, [dict(cle='texte', centre=(321, 231), taille=27, interligne=37)]), None),
        571: (carton_simple(cx, 571, 568, [dict(cle='texte', centre=(322, 231), taille=27, interligne=37)]), None),
        572: (carton_simple(cx, 572, 568, [dict(cle='texte', centre=(325, 232), taille=25, interligne=36)]), None),
    }


@recette(574, 575, 576, 577, priorite=2, quoi='bonus : générique (fond 0573)')
def r_generique(cx):
    out = {}
    out[574] = carton_simple(cx, 574, 573, [dict(cle='texte', centre=(0, 86), gauche=43, taille=25)])
    for n in (575, 576):
        out[n] = carton_simple(cx, n, 573, [
            dict(cle='titre', centre=(0, 257), gauche=383, taille=22),
            dict(cle='noms', centre=(0, 357), gauche=383, taille=28, interligne=53),
        ])
    out[577] = carton_simple(cx, 577, 573, [
        dict(cle='titre', centre=(322, 222), taille=38),
        dict(cle='fin', centre=(322, 264), taille=22),
    ])
    return {n: (v, None) for n, v in out.items()}


@recette(592, 600, priorite=2, quoi='bonus : cartons sur décor (fonds 0591, 0636)')
def r_cartons_decor(cx):
    return {
        592: (carton_simple(cx, 592, 591, [dict(cle='texte', centre=(331, 234), taille=24, interligne=36)]), None),
        600: (carton_simple(cx, 600, 636, [dict(cle='texte', centre=(334, 218), taille=26, interligne=36)]), None),
    }


@recette(617, 618, priorite=2, quoi='présentation de Takuya (fond 0616)')
def r_et_toi(cx):
    out = {}
    out[617] = carton_simple(cx, 617, 616, [dict(cle='texte', centre=(0, 71), gauche=30, taille=40)])
    # 0618 : même image avec le nom de Takuya (kanji et romaji gardés) ;
    # seule la zone de la réplique est reprise du fond
    img, _, _ = cx.rgb(618)
    fond, _, _ = cx.rgb(616)
    img[40:100, 15:365] = fond[40:100, 15:365]
    img, _ = lignes_carton(cx, img, 617, 'texte', (0, 71), 40, gauche=30)
    out[618] = img
    return {n: (v, None) for n, v in out.items()}


@recette(556, priorite=2, quoi='avertissement de fiction (texte lumineux sur noir)')
def r_avertissement(cx):
    img, _, _ = cx.rgb(556)
    img[:] = 0
    img, _ = lignes_carton(cx, img, 556, 'texte', (320, 224), 26, police='serif-gras', interligne=36,
                           couleur=(255, 255, 250), ombres=(),
                           contour=(2.0, (233, 116, 32)),
                           lueurs=[(5.0, (160, 10, 20), 4.0), (2.2, (215, 60, 20), 3.0)])
    return {556: (img, None)}


@recette(607, priorite=2, quoi='fin de la version d\'essai : date de sortie sous le logo')
def r_date_sortie(cx):
    img, _, _ = cx.rgb(607)
    if img[380:440, 90:545].max() == 0 or img[360:375].max() > 0:
        raise SystemExit('0607 : disposition inattendue')
    img[372:446, 80:560] = 0
    img, _ = lignes_carton(cx, img, 607, 'texte', (316, 407), 33, police='serif-gras',
                           couleur=(255, 255, 255), ombres=(),
                           contour=(2.0, (37, 162, 221)),
                           lueurs=[(4.5, (2, 60, 110), 3.5), (2.0, (25, 128, 190), 2.4)])
    return {607: (img, None)}


# --- Téléphones (accessoires de la galerie) ----------------------------------
# 0226 à 0228 : appel entrant (nom dans un cadre, bandeau « appel en cours », touche
# active) ; 0229 : le même téléphone au repos, sans rien de tout cela ; 0230 :
# appel manqué en mode silencieux. L'écran est dessiné de biais : angle
# mesuré sur le cadre du nom.

TEL_REPOS = 229
TEL_ECRAN = (230, 100, 450, 370)


def tel_composantes(cx):
    base, _, _ = cx.rgb(TEL_REPOS)
    imgs = {n: cx.rgb(n)[0] for n in (226, 227, 228)}
    med = np.median(np.stack(list(imgs.values())), 0)
    ecran = rect_masque(base.shape[:2], [TEL_ECRAN])
    commun = (np.abs(med - base).max(2) > 70) & ecran
    comps = composantes(commun)
    cadre, touche = comps[0], comps[1]
    def dedans(c, r):
        y, x = c[0].mean(), c[1].mean()
        return r[0] <= x <= r[2] and r[1] <= y <= r[3]
    cx_, cy_ = cadre[1].mean(), cadre[0].mean()
    # bandeau : petites composantes sous le cadre, le long de la même pente
    bandeau = [c for c in comps[2:] if len(c[0]) >= 20 and dedans(c, (cx_ - 60, cy_ + 5, cx_ + 60, cy_ + 80))]
    return base, imgs, ecran, commun, cadre, touche, bandeau


def en_masque(forme, comps):
    m = np.zeros(forme, bool)
    for ys, xs in comps:
        m[ys, xs] = True
    return m


def eroder(m, r):
    return ~dilater(~m, r)


def fermer(m, r):
    return eroder(dilater(m, r), r)


@recette(226, 227, 228, priorite=3, quoi='téléphone : appel entrant (nom, bandeau, touche)')
def r_appels(cx):
    base, imgs, ecran, commun, cadre, touche, bandeau = tel_composantes(cx)
    forme = base.shape[:2]
    angle = angle_rectangle(*cadre)
    m_cadre = fermer(en_masque(forme, [cadre]), 3)
    m_touche = fermer(en_masque(forme, [touche]), 3)
    m_bandeau = dilater(en_masque(forme, bandeau), 2) & ~m_cadre & ecran
    connu = ecran & ~dilater(commun, 2)
    def encre(a):
        return (((a.max(2) - a.min(2)) > 45) | (a.mean(2) < 100)) & m_cadre
    tout = {n: encre(a) for n, a in imgs.items()}
    # bord du cadre : encre commune aux trois, près du contour seulement
    # (des traits des noms se recouvrent aussi au milieu)
    bord = tout[226] & tout[227] & tout[228] & ~eroder(m_cadre, 5)
    interieur = m_cadre & ~dilater(bord, 1)
    lettres = {n: dilater(e & interieur, 1) & interieur for n, e in tout.items()}
    interieur_touche = eroder(m_touche, 3)
    ys, xs = np.nonzero(interieur_touche)
    centre_touche = (xs.mean(), ys.mean())
    ys, xs = np.nonzero(interieur)
    centre_cadre = (xs.mean(), ys.mean())
    ys, xs = np.nonzero(m_bandeau)
    centre_bandeau = (xs.mean(), ys.mean())
    out = {}
    for n, img in imgs.items():
        nom = cx.t(n, 'nom')
        if nom is None:
            continue
        # couleur du nom d'origine (la plus saturée des lettres : rouge ou bleu)
        px = img[lettres[n] & tout[n]]
        couleur = tuple(px[np.argmax(px.max(1) - px.min(1))])
        # bandeau : repris de l'écran au repos
        img = reprendre(img, base, m_bandeau, connu)
        # nom : repris des deux autres téléphones là où ils n'ont pas de lettre
        reste = lettres[n].copy()
        for k in imgs:
            if k == n:
                continue
            prend = reste & ~lettres[k]
            if prend.any():
                img = reprendre(img, imgs[k], prend, interieur & ~lettres[n] & ~lettres[k], sigma=3)
                reste &= ~prend
        if reste.any():
            img = effacer(img, reste, interieur, sigma=2, decs=treillis(img, interieur & ~lettres[n]))
        # touche : lettres blanches effacées dans le bleu (grille de l'écran)
        mt = dilater((img.mean(2) > 150) & interieur_touche, 1) & interieur_touche
        img = effacer(img, mt, interieur_touche, sigma=2, dmax=6,
                      decs=treillis(img, interieur_touche & ~mt))
        t = TexteTourne(ajuster(cx.polices, nom, 104, echelle_min=0.75, police='sans', poids=700, taille=14, ss=4), angle)
        img = poser(img, t, t.position(centre_cadre), couleur)
        t = TexteTourne(Texte(cx.polices, cx.t(226, 'bandeau'), police='sans', poids=800, taille=12, ss=4), angle)
        img = poser(img, t, t.position(centre_bandeau), (30, 22, 14), contour=(1.6, (250, 250, 250)))
        t = TexteTourne(Texte(cx.polices, cx.t(226, 'touche'), police='sans', poids=700, taille=11.5, ss=4), angle)
        img = poser(img, t, t.position(centre_touche), (255, 255, 255))
        out[n] = (img, None)
    return out


@recette(230, priorite=3, quoi='téléphone : appel manqué, mode silencieux')
def r_appel_manque(cx):
    img, _, _ = cx.rgb(230)
    base, _, _ = cx.rgb(TEL_REPOS)
    ecran = rect_masque(base.shape[:2], [TEL_ECRAN])
    diff = (np.abs(img - base).max(2) > 60) & ecran
    comps = composantes(dilater(diff, 2))
    grands = [c for c in comps if len(c[0]) >= 100]
    # le plus grand (le plus bas) : « mode silencieux » ; les autres : bandeau du haut
    grands.sort(key=lambda c: -c[0].mean())
    mode, bandeau = grands[0], grands[1:]
    m_mode, m_bandeau = en_masque(diff.shape, [mode]), en_masque(diff.shape, bandeau)
    m = dilater(m_mode | m_bandeau, 1) & ecran
    img = reprendre(img, base, m, ecran & ~dilater(diff, 3))
    # pente du texte d'origine (axe principal du bandeau)
    ys, xs = np.nonzero(m_bandeau)
    X = np.stack([xs, ys], 1).astype(float)
    X -= X.mean(0)
    v = np.linalg.eigh(np.cov(X.T))[1][:, 1]
    if v[0] < 0:
        v = -v
    angle = -math.degrees(math.atan2(v[1], v[0]))
    t = TexteTourne(Texte(cx.polices, cx.t(230, 'bandeau'), police='sans', poids=800, taille=13, ss=4), angle)
    img = poser(img, t, t.position((xs.mean(), ys.mean())), (250, 250, 250), contour=(1.6, (10, 10, 10)))
    ys, xs = np.nonzero(m_mode)
    t = TexteTourne(Texte(cx.polices, cx.t(230, 'mode'), police='sans', poids=800, taille=17, ss=4), angle)
    img = poser(img, t, t.position((xs.mean(), ys.mean())), (250, 250, 250), contour=(1.8, (10, 10, 10)))
    return {230: (img, None)}


# 0231 : écran LCD gris d'un autre téléphone, dessiné de biais, avec du grain
# et des filets doubles. Pas d'image propre : le texte est effacé sur place.
# Repère tourné : u le long des lignes, v en travers.

LCD_RECT = (215, 110, 470, 340)
LCD_GRAINE = (330, 240)


def remplir_trous(m):
    """Masque sans trous : tout ce qui n'est pas relié au bord par ~m."""
    h, w = m.shape
    dehors = np.zeros((h, w), bool)
    pile = [(y, x) for y in range(h) for x in (0, w - 1) if not m[y, x]]
    pile += [(y, x) for x in range(w) for y in (0, h - 1) if not m[y, x]]
    for y, x in pile:
        dehors[y, x] = True
    while pile:
        y, x = pile.pop()
        for yy, xx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
            if 0 <= yy < h and 0 <= xx < w and not m[yy, xx] and not dehors[yy, xx]:
                dehors[yy, xx] = True
                pile.append((yy, xx))
    return ~dehors


def enveloppe(m):
    """Enveloppe convexe d'un masque (chaîne monotone d'Andrew)."""
    ys, xs = np.nonzero(m)
    pts = sorted(set(zip(xs.tolist(), ys.tolist())))
    def cote(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    bas, haut = [], []
    for p in pts:
        while len(bas) >= 2 and cote(bas[-2], bas[-1], p) <= 0:
            bas.pop()
        bas.append(p)
    for p in reversed(pts):
        while len(haut) >= 2 and cote(haut[-2], haut[-1], p) <= 0:
            haut.pop()
        haut.append(p)
    poly = bas[:-1] + haut[:-1]
    im = Image.new('L', (m.shape[1], m.shape[0]), 0)
    ImageDraw.Draw(im).polygon(poly, fill=255)
    return np.asarray(im) > 0


def repere(angle):
    a = math.radians(-angle)          # angle de Image.rotate -> pente dans l'image
    return (math.cos(a), math.sin(a)), (-math.sin(a), math.cos(a))


@recette(231, priorite=3, quoi='téléphone : historique des appels (écran LCD)')
def r_historique(cx):
    img, _, _ = cx.rgb(231)
    h, w = img.shape[:2]
    lum = img.mean(2)
    sat = img.max(2) - img.min(2)
    clair = (lum > 120) & (sat < 70) & rect_masque((h, w), [LCD_RECT])
    lcd = None
    for ys, xs in composantes(clair):
        if ((ys == LCD_GRAINE[1]) & (xs == LCD_GRAINE[0])).any():
            lcd = en_masque((h, w), [(ys, xs)])
            break
    zone = enveloppe(lcd)
    ecart = fond_lisse(img, lcd, 5).mean(2) - lum
    sombre = (ecart > 25) & zone
    comps = composantes(sombre)
    # filets : les deux plus grandes composantes ; leur pente donne l'angle
    ys, xs = comps[0]
    angle = angle_rectangle(ys, xs)
    (ux, uy), (vx, vy) = repere(angle)
    Y, X = np.mgrid[0:h, 0:w]
    U, V = X * ux + Y * uy, X * vx + Y * vy
    # profil en travers : part de pixels sombres par rangée de v.
    # filets = rangées presque pleines ; lignes de texte = suites d'au moins
    # 5 rangées nettement plus sombres que le grain seul.
    faible = (ecart > 12) & zone
    Vi = np.floor(V).astype(int)
    vmin, vmax = int(V[zone].min()), int(V[zone].max()) + 1
    part = {}
    suite = {}
    for v in range(vmin, vmax):
        tr = zone & (Vi == v)
        n = tr.sum()
        if n < 40:
            continue
        part[v] = (faible & tr).sum() / n
        yy, xx = np.nonzero(tr)
        f = faible[yy, xx][np.argsort(U[yy, xx])]
        run = best = 0
        for b in f:
            run = run + 1 if b else 0
            best = max(best, run)
        suite[v] = best / n
    # filet : une longue suite ininterrompue (le texte a des blancs entre les lettres)
    filet = np.zeros((h, w), bool)
    for v, f in suite.items():
        if f > 0.35:
            filet |= zone & (Vi == v)
    v_milieu = np.median(V[comps[1][0], comps[1][1]])
    bandes = []
    cour = None
    for v in sorted(part):
        if part[v] > 0.1 and suite[v] <= 0.35 and v < v_milieu - 4:
            cour = [v, v] if cour is None or v > cour[1] + 1 else [cour[0], v]
            if not bandes or bandes[-1][0] != cour[0]:
                bandes.append(cour)
            else:
                bandes[-1] = cour
        else:
            cour = None
    bandes = [b for b in bandes if b[1] - b[0] >= 4]
    cles = ['entete', 'libelle', 'nom', 'date', 'heure']
    if len(bandes) != len(cles):
        raise SystemExit('0231 : %d lignes de texte trouvées au lieu de %d' % (len(bandes), len(cles)))
    infos = []
    for (a_, b_), cle in zip(bandes, cles):
        sel = zone & (Vi >= a_ - 1) & (Vi <= b_ + 1) & ~filet
        ink = np.zeros((h, w), bool)
        for c in composantes(sel & eroder(zone, 5) & (ecart > (15 if cle == 'libelle' else 20))):
            if len(c[0]) >= 6:
                ink[c] = True
        px = img[ink]
        px = px[np.argsort(px.mean(1))[:max(5, len(px) // 3)]]
        infos.append((cle, (a_ + b_ + 1) / 2, b_ - a_ + 1, U[ink].min(), tuple(np.median(px, 0))))
    # tout le bloc, de la première ligne au filet du milieu, sauf les filets
    # et le soulignement de l'intitulé (rangée de pixels sombres en longue suite)
    souligne = np.zeros((h, w), bool)
    for v in range(bandes[0][0], int(v_milieu)):
        tr = zone & (Vi == v) & ~filet
        if not tr.any():
            continue
        yy, xx = np.nonzero(tr)
        ordre = np.argsort(U[yy, xx])
        f = faible[yy[ordre], xx[ordre]]
        run = best = 0
        for b in f:
            run = run + 1 if b else 0
            best = max(best, run)
        if best >= 30:
            souligne |= tr & faible
    souligne = dilater(souligne, 1) & zone
    masque = zone & (V >= bandes[0][0] - 6) & (V < v_milieu - 6) & ~filet & ~souligne
    masque = dilater(masque, 1) & zone & ~filet & ~souligne
    sources = zone & ~dilater(filet | souligne, 2) & ~masque & ~dilater(sombre, 2)
    img = effacer_grain(img, masque, sources, sigma=12)
    for cle, vc, hauteur, u0, encre in infos:
        taille = {'nom': 15, 'libelle': 11.5}.get(cle, 12)
        t0 = Texte(cx.polices, cx.t(231, cle), police='sans', poids=600, taille=taille, ss=4)
        e = t0.encre
        uc = u0 + (e[2] - e[0]) / 2
        # centre vertical : milieu des capitales sur le milieu de la bande
        cxy = (uc * ux + vc * vx, uc * uy + vc * vy)
        t = TexteTourne(t0, angle)
        neuf = poser(img, t, t.position(cxy), encre)
        img = np.where(zone[..., None], neuf, img)
    return {231: (img, None)}


# ----------------------------------------------------------------------------
# Écriture et planches

def ecrire(chemin, img, alpha, mode_orig):
    a = np.clip(np.round(img), 0, 255).astype(np.uint8)
    if mode_orig == 'RGBA' or alpha is not None:
        al = np.clip(np.round(alpha if alpha is not None else 255), 0, 255).astype(np.uint8)
        if al.ndim == 0:
            al = np.full(a.shape[:2], al, np.uint8)
        Image.fromarray(np.dstack([a, al]), 'RGBA').save(chemin, optimize=True)
    else:
        Image.fromarray(a, 'RGB').save(chemin, optimize=True)


def planche(avant, apres, chemin, zoom=3):
    """Avant | après en taille réelle, puis la zone modifiée agrandie."""
    A = np.asarray(avant.convert('RGB'), int)
    B = np.asarray(apres.convert('RGB'), int)
    d = np.abs(A - B).sum(2) > 0
    h, w = A.shape[:2]
    marge = 8
    haut = Image.new('RGB', (2 * w + marge, h), (40, 40, 40))
    haut.paste(avant.convert('RGB'), (0, 0))
    haut.paste(apres.convert('RGB'), (w + marge, 0))
    morceaux = [haut]
    if d.any():
        ys, xs = np.nonzero(d)
        x0, y0, x1, y1 = max(0, xs.min() - 4), max(0, ys.min() - 4), min(w, xs.max() + 5), min(h, ys.max() + 5)
        z = zoom
        while (x1 - x0) * z * 2 > 1900 and z > 1:
            z -= 1
        # zone trop haute : on coupe en tranches de 200 px
        y = y0
        while y < y1:
            yb = min(y1, y + 200)
            ca = avant.convert('RGB').crop((x0, y, x1, yb)).resize(((x1 - x0) * z, (yb - y) * z), Image.NEAREST)
            cb = apres.convert('RGB').crop((x0, y, x1, yb)).resize(((x1 - x0) * z, (yb - y) * z), Image.NEAREST)
            t = Image.new('RGB', (ca.width * 2 + marge, ca.height), (40, 40, 40))
            t.paste(ca, (0, 0))
            t.paste(cb, (ca.width + marge, 0))
            morceaux.append(t)
            y = yb
    W = max(m.width for m in morceaux)
    H = sum(m.height for m in morceaux) + marge * (len(morceaux) - 1)
    out = Image.new('RGB', (W, H), (40, 40, 40))
    y = 0
    for m in morceaux:
        out.paste(m, (0, y))
        y += m.height + marge
    out.save(chemin)


def construire(a):
    source = Source(jeu=a.jeu, extrait=a.extrait)
    textes = lire_textes(a.textes)
    dossiers = [a.polices] + ([os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'moteur', 'polices')])
    cx = Contexte(source, textes, Polices(dossiers))
    seul = None
    if a.seulement:
        seul = {int(x) for x in a.seulement.split(',')}
    faites = set()
    os.makedirs(a.sortie, exist_ok=True)
    if a.planches:
        os.makedirs(a.planches, exist_ok=True)
    fonctions = []
    for n, (fn, prio, quoi) in sorted(RECETTES.items()):
        if seul is not None and n not in seul:
            continue
        if fn not in fonctions:
            fonctions.append(fn)
    for fn in fonctions:
        res = fn(cx)
        for n, (img, alpha) in sorted(res.items()):
            orig = source.image(n)
            if img.shape[:2] != (orig.height, orig.width):
                raise SystemExit(f'{n:04d} : dimensions changées')
            chemin = os.path.join(a.sortie, f'{n:04d}.png')
            ecrire(chemin, img, alpha, orig.mode)
            faites.add(n)
            if a.planches:
                planche(orig, Image.open(chemin), os.path.join(a.planches, f'{n:04d}.png'))
    print(f'{len(faites)} images écrites dans {a.sortie} : ' + ', '.join(f'{n:04d}' for n in sorted(faites)))
    if cx.manque:
        print('textes absents du TSV (images laissées en partie telles quelles) :')
        for m in sorted(set(cx.manque)):
            print('  ' + m)


def liste(a):
    for n, (fn, prio, quoi) in sorted(RECETTES.items()):
        print(f'{n:04d}  priorité {prio}  {quoi}')


def main():
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    s = p.add_subparsers(dest='cmd', required=True)
    c = s.add_parser('construire')
    g = c.add_mutually_exclusive_group(required=True)
    g.add_argument('--jeu')
    g.add_argument('--extrait')
    c.add_argument('--textes', required=True)
    c.add_argument('--polices', required=True)
    c.add_argument('--sortie', required=True)
    c.add_argument('--planches')
    c.add_argument('--seulement')
    s.add_parser('liste')
    a = p.parse_args()
    if a.cmd == 'construire':
        construire(a)
    else:
        liste(a)


if __name__ == '__main__':
    main()
