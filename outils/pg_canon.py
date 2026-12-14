#!/usr/bin/env python3
"""Liste canonique du découpage de p_girl.scr par le prototype pg_script.py.

Une ligne par élément du code : décalage (depuis le début du code), genre
(C commande, T texte, I octet ignoré, E erreur), puis le code et les
opérandes nommés. Sert au test du moteur Rust (moteur/tests/contre_python.rs),
qui produit la même liste avec son propre décodeur et compare.

Usage : python3 -I pg_canon.py <p_girl.scr>
"""
import importlib.util
import os
import sys

_ici = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("pg_script", os.path.join(_ici, "pg_script.py"))
pg = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pg)


def jeton(v):
    if isinstance(v, bytes):
        return "z:" + v.hex()
    if pg.est_valeur(v):
        return "%s:%d" % v
    if isinstance(v, tuple):
        return "(" + " ".join(jeton(x) for x in v) + ")"
    return str(v)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    b = pg.charger(sys.argv[1])
    h = pg.lire_entete(b)
    cs = h["debut_code"]
    out = sys.stdout
    for d, f, genre, c in pg.parcourir(b, h):
        off = d - cs
        if genre == "cmd":
            op, args = c
            a = " ".join("%s=%s" % (nom, jeton(v)) for nom, v in args)
            out.write(("%06x C %02x %s" % (off, op, a)).rstrip() + "\n")
        elif genre == "texte":
            s, nul = c
            out.write("%06x T %s %d\n" % (off, s.hex(), 1 if nul else 0))
        elif genre == "ignore":
            out.write("%06x I %02x\n" % (off, c))
        else:
            out.write("%06x E %02x\n" % (off, c[0]))


if __name__ == "__main__":
    main()
