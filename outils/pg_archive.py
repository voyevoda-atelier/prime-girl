#!/usr/bin/env python3
"""Archives de PRIME GIRL (p_girl.dat / .se / .vc) : liste et extraction.

Format : table de u32 little-endian de décalages absolus. Le premier
décalage vaut la taille de la table (donc nombre d'entrées = premier / 4) ;
la dernière entrée pointe la fin du fichier (sentinelle, longueur nulle).
Les fichiers n'ont pas de nom : on les numérote par leur rang.

Usage : python3 -I pg_archive.py lister  <archive>
        python3 -I pg_archive.py extraire <archive> <dossier>
"""
import os
import struct
import sys

EXT = [(b"\x89PNG", "png"), (b"BM", "bmp"), (b"RIFF", "wav"),
       (b"\xff\xfb", "mp3"), (b"\xff\xfa", "mp3"), (b"ID3", "mp3")]


def lire_table(f):
    taille = f.seek(0, 2)
    f.seek(0)
    premier = struct.unpack("<I", f.read(4))[0]
    if premier % 4 or not 4 <= premier <= taille:
        raise ValueError("table invalide")
    n = premier // 4
    f.seek(0)
    offs = list(struct.unpack(f"<{n}I", f.read(4 * n)))
    if any(a > b for a, b in zip(offs, offs[1:])) or offs[-1] > taille:
        raise ValueError("décalages non croissants ou hors fichier")
    fins = offs[1:] + [taille]
    return [(o, e - o) for o, e in zip(offs, fins)]


def extension(tete):
    for magie, ext in EXT:
        if tete.startswith(magie):
            return ext
    return "bin"


def main():
    if len(sys.argv) < 3 or sys.argv[1] not in ("lister", "extraire"):
        sys.exit(__doc__)
    with open(sys.argv[2], "rb") as f:
        entrees = lire_table(f)
        if sys.argv[1] == "extraire":
            os.makedirs(sys.argv[3], exist_ok=True)
        compte = {}
        for i, (off, lon) in enumerate(entrees):
            if lon == 0:
                continue
            f.seek(off)
            data = f.read(lon)
            ext = extension(data[:4])
            compte[ext] = compte.get(ext, 0) + 1
            if sys.argv[1] == "lister":
                print(f"{i:5d} {off:#010x} {lon:8d} {ext}")
            else:
                with open(os.path.join(sys.argv[3], f"{i:04d}.{ext}"), "wb") as g:
                    g.write(data)
        print(f"{sum(compte.values())} fichiers : {compte}", file=sys.stderr)


if __name__ == "__main__":
    main()
