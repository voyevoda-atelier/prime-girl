"""Assemble le dossier du correctif anglais lu par le moteur réécrit.

Usage (Python lancé avec -I) :
  pg_correctif.py <libre.scr> <coupe40.scr> <chaines> <dossier de sortie>

<chaines> : traduction publiée `translation/strings.tsv` (identifiant<TAB>texte
déjà échappé) ou fichier de travail `chaines.jsonl` (champ « en » seul lu).

Écrit dans le dossier de sortie :
  p_girl.scr      script réinjecté sans coupure (police proportionnelle) ;
  p_girl-40.scr   script réinjecté coupé à 40 caractères (chasse fixe) ;
  chaines.tsv     table « identifiant<TAB>texte » des chaînes de
                  l'exécutable (anglais seul, aucun texte japonais),
                  échappements \\n, \\t, \\\\ ;
                  puis les chaînes propres au moteur réécrit (MOTEUR
                  ci-dessous, sauf si chaines.jsonl donne le même
                  identifiant) ;
  images/         dossier des images refaites (NNNN.png), rempli ensuite par
                  pg_images.py.

Les deux scripts viennent de `pg_texte.py reinjecter` ; ce sont des fichiers
dérivés du jeu du joueur : le dossier de sortie ne va dans aucun dépôt.
"""
import json
import os
import shutil
import sys


# Chaînes propres au moteur réécrit (absentes de l'exécutable d'origine),
# écrites par nous en anglais ; mêmes valeurs par défaut que
# `CHAINES_MOTEUR` dans moteur/src/chaines.rs.
MOTEUR = [
    ('moteur.titre.titre', 'Confirm Return to Title'),
    ('moteur.confirmer.titre', 'You are about to return to the title screen.\nAre you sure?'),
]


def echapper(t):
    return t.replace('\\', '\\\\').replace('\t', '\\t').replace('\n', '\\n')


def main(a):
    if len(a) != 4:
        print(__doc__)
        return 2
    libre, coupe, chaines, sortie = a
    os.makedirs(os.path.join(sortie, 'images'), exist_ok=True)
    shutil.copyfile(libre, os.path.join(sortie, 'p_girl.scr'))
    shutil.copyfile(coupe, os.path.join(sortie, 'p_girl-40.scr'))
    n = 0
    with open(chaines, encoding='utf-8') as f, open(os.path.join(sortie, 'chaines.tsv'), 'w', encoding='utf-8') as o:
        o.write('# PRIME GIRL : chaînes de l\'exécutable, traduction anglaise (identifiant, texte)\n')
        vus = set()
        tsv = chaines.lower().endswith('.tsv')
        for ligne in f:
            if not ligne.strip() or ligne.startswith('#'):
                continue
            if tsv:
                id_, _, texte = ligne.rstrip('\n').partition('\t')
            else:
                u = json.loads(ligne)
                id_, texte = u['id'], echapper(u['en'])
            o.write(f"{id_}\t{texte}\n")
            vus.add(id_)
            n += 1
        for id_, en in MOTEUR:
            if id_ not in vus:
                o.write(f"{id_}\t{echapper(en)}\n")
                n += 1
    print(f'{sortie} : 2 scripts, {n} chaînes')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
