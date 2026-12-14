#!/usr/bin/env python3
"""Build the English patch folder of PRIME GIRL from your own copy of the game.

One command for the whole patch: the two translated scripts, the string table
and (optionally) the remade text images. Everything is built from the game
files you own and from the translation in `translation/`; nothing is written
into the game folder, and the game files are only read.

The translation of the script may come in several parts: every .jsonl file
and every .zip archive of .jsonl files under the translation folder
(subfolders included) is read, plus each file, archive or folder given with
--partie. In this repository the adult scenes are in
translation/adult-scenes.zip and are merged by default; --sans-archive
leaves the archives of the translation folder out. A unit found nowhere
keeps the original Japanese text of your copy; the tool says how many.

Usage (run Python with -I):

  python3 -I outils/pg_construire.py --jeu GAME_FOLDER --sortie PATCH_FOLDER
          [--traduction translation] [--partie PATH ...] [--sans-archive]
          [--polices FONTS_FOLDER | --sans-images]

  --jeu          folder of the installed game (p_girl.scr, p_girl.dat, ...);
  --sortie       patch folder to create (for example `en`); give it to the
                 engine with `--correctif`, or copy it to `PrimeGirl/en/` on
                 Android;
  --traduction   translation folder (default: `translation/` of this
                 repository): glossary.tsv, strings.tsv, images.tsv and the
                 units of every .jsonl file and .zip archive below it;
  --partie       another part of the script translation, a .jsonl file, a
                 .zip archive or a folder (may be repeated);
  --sans-archive leave out the .zip archives found in the translation
                 folders (their units stay in Japanese);
  --polices      folder with the free fonts used by the text images (see
                 docs/translation-patch.md, section 7); needs numpy and
                 Pillow;
  --sans-images  skip the text images (they then stay in Japanese).

Steps (each one is a tool of this folder, documented in
docs/translation-patch.md):
  1. pg_texte.py extraire               -> work files of your script
  2. pg_texte.py fusionner              -> English of every part filled in
  3. pg_texte.py reinjecter             -> p_girl.scr     (free text)
  4. pg_texte.py reinjecter --couper 40 -> p_girl-40.scr  (fixed cell)
  5. pg_correctif.py                    -> chaines.tsv, folder layout
  6. pg_images.py construire            -> images/NNNN.png
"""
import argparse
import os
import subprocess
import sys
import tempfile

ICI = os.path.dirname(os.path.abspath(__file__))
RACINE = os.path.dirname(ICI)
sys.path.insert(0, ICI)
import pg_texte as T  # noqa: E402


def trouver(dossier, nom):
    for f in os.listdir(dossier):
        if f.lower() == nom.lower():
            return os.path.join(dossier, f)
    sys.exit(f'{nom} not found in {dossier}')


def dedans(chemin, dossier):
    chemin, dossier = os.path.realpath(chemin), os.path.realpath(dossier)
    return os.path.commonpath([chemin, dossier]) == dossier


def lancer(*args):
    print('>', ' '.join(os.path.basename(a) if a.startswith(ICI) else a for a in args))
    r = subprocess.run([sys.executable, '-I', *args])
    if r.returncode != 0:
        sys.exit(f'step failed (exit code {r.returncode})')


def main():
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    p.add_argument('--jeu', required=True)
    p.add_argument('--sortie', required=True)
    p.add_argument('--traduction', default=os.path.join(RACINE, 'translation'))
    p.add_argument('--partie', action='append', default=[])
    p.add_argument('--sans-archive', action='store_true')
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument('--polices')
    g.add_argument('--sans-images', action='store_true')
    a = p.parse_args()

    if dedans(a.sortie, a.jeu):
        sys.exit('the patch folder must not be inside the game folder')
    scr = trouver(a.jeu, 'p_girl.scr')
    tr = a.traduction
    glossaire = os.path.join(tr, 'glossary.tsv')
    os.makedirs(a.sortie, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        travail = os.path.join(tmp, 'travail')
        libre = os.path.join(tmp, 'libre.scr')
        coupe = os.path.join(tmp, 'coupe40.scr')
        texte = os.path.join(ICI, 'pg_texte.py')
        lancer(texte, 'extraire', scr, travail)
        lancer(texte, 'fusionner', travail, tr, *a.partie,
               *(['--sans-archive'] if a.sans_archive else []))
        unites = T.lire_travail(travail).values()
        reste = sum(1 for o in unites if not o.get('en'))
        lancer(texte, 'reinjecter', scr, travail, libre, '--glossaire', glossaire)
        lancer(texte, 'reinjecter', scr, travail, coupe, '--glossaire', glossaire,
               '--couper', '40')
        lancer(os.path.join(ICI, 'pg_correctif.py'), libre, coupe,
               os.path.join(tr, 'strings.tsv'), a.sortie)
    if not a.sans_images:
        lancer(os.path.join(ICI, 'pg_images.py'), 'construire', '--jeu', a.jeu,
               '--textes', os.path.join(tr, 'images.tsv'), '--polices', a.polices,
               '--sortie', os.path.join(a.sortie, 'images'))
    print(f'patch folder ready: {a.sortie}')
    if reste:
        print(f'{reste} of {len(unites)} units have no English in the translation '
              'given and stay in Japanese')
    return 0


if __name__ == '__main__':
    sys.exit(main())
