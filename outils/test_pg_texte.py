#!/usr/bin/env python3
"""Tests de pg_texte.py sur de petits scripts fabriqués ici (aucun fichier
du jeu). Lancer : python3 -I outils/test_pg_texte.py
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pg_texte as T  # noqa: E402


def cmd(op, *args):
    return ("cmd", (op, list(args)))


def texte(s):
    return ("texte", (s.encode("cp932"),))


def fabriquer(elements, etiquettes, table64):
    """Liste d'éléments (d, f, genre, contenu) à décalages 0, 1, 2… ;
    étiquettes et table64 donnés en indices d'élément."""
    E = [(i, i + 1, g, c) for i, (g, c) in enumerate(elements)]
    h = {"debut_code": 0, "etiquettes": [(i, 1) for i in etiquettes],
         "table64": list(table64)}
    return E, h


def unites_de(E):
    us = []
    for i, e in enumerate(E):
        if e[2] == "texte":
            u = T.Unite()
            u.premier = u.dernier = i
            us.append(u)
    return us


R0_EGAL_3 = (("r", 0), ("op", 13), ("imm", 3))


class Rejeu(unittest.TestCase):
    def test_suit_appels_et_sauts(self):
        # 0  sauf_si (r[0] == 3) -> L0   (entrée de table64)
        # 1  « A »
        # 2  appel L1
        # 3  « B »
        # 4  aller L2
        # 5  « C »  (jamais atteint : sauté)
        # 6  « D »  (L2)
        # 7  fin_rejeu
        # 8  « E »  (après la fin du rejeu)
        # 9  retour
        # 10 « F »  (L0 : jeu normal seulement)
        # 11 retour
        # 12 « G »  (L1 : sous-programme appelé)
        # 13 retour
        el = [cmd(0x04, ("cible", ("imm", 0)), ("mode", ("op", 0)), ("cond", R0_EGAL_3)),
              texte("A"), cmd(0x06, ("cible", 1)), texte("B"),
              cmd(0x02, ("cible", ("imm", 2))), texte("C"), texte("D"),
              cmd(0x0d, ("n", 0)), texte("E"), cmd(0x07), texte("F"), cmd(0x07),
              texte("G"), cmd(0x07)]
        E, h = fabriquer(el, [10, 12, 6], [0])
        us = unites_de(E)
        T.marquer_rejeu(E, h, us)
        marquees = {E[u.premier][3][0].decode() for u in us if u.rejeu is not None}
        self.assertEqual(marquees, {"A", "B", "D", "G"})
        for u in us:
            if u.rejeu is not None:
                self.assertEqual(u.rejeu, 0)

    def test_affectation_de_r0(self):
        # Après r[0] = 1, le test (r[0] == 3) est faux : saut vers L0.
        el = [cmd(0x05, ("k", 3), ("var", ("r", 0)), ("v", ("imm", 1))),
              cmd(0x04, ("cible", ("imm", 0)), ("mode", ("op", 0)), ("cond", R0_EGAL_3)),
              texte("A"), cmd(0x0d, ("n", 0)),
              texte("B"), cmd(0x0d, ("n", 0))]
        E, h = fabriquer(el, [4], [0])
        us = unites_de(E)
        T.marquer_rejeu(E, h, us)
        marquees = {E[u.premier][3][0].decode() for u in us if u.rejeu is not None}
        self.assertEqual(marquees, {"B"})

    def test_condition_inconnue_deux_branches(self):
        # Test sur g[3] : indécidable, les deux branches sont suivies.
        cond = (("g", 3), ("op", 13), ("imm", 2))
        el = [cmd(0x04, ("cible", ("imm", 0)), ("mode", ("op", 0)), ("cond", cond)),
              texte("A"), cmd(0x0d, ("n", 0)),
              texte("B"), cmd(0x0d, ("n", 0))]
        E, h = fabriquer(el, [3], [0])
        us = unites_de(E)
        T.marquer_rejeu(E, h, us)
        self.assertEqual(sum(u.rejeu is not None for u in us), 2)


class Options(unittest.TestCase):
    def setUp(self):
        self.u = T.Unite()
        self.u.menu = True

    def avis(self, en):
        return T.controler_options(self.u, {"en": en})

    def test_options_correctes(self):
        self.assertEqual(self.avis("(What should I do...?)\n<Go home.>\n<Stay a little longer!?>\n"
                                   "<(Better not ask...)>"), [])

    def test_quarante_caracteres(self):
        ok = "<" + "a" * 39 + ".>"
        trop = "<" + "a" * 40 + ".>"
        self.assertEqual(self.avis("(Prompt)\n" + ok), [])
        self.assertEqual(len(self.avis("(Prompt)\n" + trop)), 1)

    def test_ponctuation(self):
        self.assertEqual(len(self.avis("(Prompt)\n<Go home>")), 1)
        self.assertEqual(len(self.avis("(Prompt)\n<(Go home)>")), 1)
        self.assertEqual(self.avis('(Prompt)\n<"Go home."">'.replace('""', '"')), [])

    def test_ligne_hors_chevrons(self):
        self.assertEqual(len(self.avis("(Prompt)\nGo <home>.")), 1)

    def test_pas_un_menu(self):
        self.u.menu = False
        self.assertEqual(self.avis("I <went home>"), [])


class TraductionEnPlusieursParties(unittest.TestCase):
    """exporter --archive, puis fusionner avec et sans l'archive ; une unité
    absente garde un « en » vide (texte d'origine à la réinjection)."""

    def setUp(self):
        import tempfile
        self.tmp = tempfile.TemporaryDirectory()
        self.d = self.tmp.name
        travail = os.path.join(self.d, "travail", "script")
        os.makedirs(travail)
        self.unites = [{"id": "%05x_%05d" % (16 * r, r), "speaker": "A", "ja": "x",
                        "en": "line %d" % r} for r in range(1, 7)]
        self.ecrire(os.path.join(travail, "01_lot.jsonl"), self.unites)
        self.glossaire = os.path.join(self.d, "glossaire.tsv")
        with open(self.glossaire, "w", encoding="utf-8") as f:
            f.write("terme_ja\tterme_en\tcatégorie\tremarque\nA\tAnn\tfigurant\t\n")
        self.plages = os.path.join(self.d, "part-two.tsv")
        with open(self.plages, "w", encoding="utf-8") as f:
            f.write("# test\nfirst_id\tlast_id\n00020_00002\t00030_00003\n")

    def tearDown(self):
        self.tmp.cleanup()

    @staticmethod
    def ecrire(chemin, objets):
        with open(chemin, "w", encoding="utf-8") as f:
            for o in objets:
                f.write(T.json.dumps(o, ensure_ascii=False) + "\n")

    @staticmethod
    def muet(fonction, *args, **kw):
        with open(os.devnull, "w") as nul:
            sortie, sys.stdout = sys.stdout, nul
            try:
                return fonction(*args, **kw)
            finally:
                sys.stdout = sortie

    def exporter(self):
        pub = os.path.join(self.d, "pub")
        self.muet(T.exporter, os.path.join(self.d, "travail"), pub, self.glossaire,
                  archive=self.plages)
        return pub

    def fusionner(self, *parties, sans_archive=False):
        vide = [dict(u, en="") for u in self.unites]
        cible = os.path.join(self.d, "cible")
        os.makedirs(os.path.join(cible, "script"), exist_ok=True)
        self.ecrire(os.path.join(cible, "script", "01_lot.jsonl"), vide)
        rc = self.muet(T.fusionner, cible, list(parties), sans_archive)
        return rc, {o["id"]: o["en"] for o in T.lire_travail(cible).values()}

    def test_export_avec_archive(self):
        import zipfile
        pub = self.exporter()
        clair = T.lire_jsonl(os.path.join(pub, "script", "01_lot.jsonl"))
        self.assertEqual([o["id"] for o in clair],
                         ["00010_00001", "00040_00004", "00050_00005", "00060_00006"])
        self.assertTrue(all(set(o) == {"id", "speaker", "en"} for o in clair))
        self.assertEqual(clair[0]["speaker"], "Ann")
        with zipfile.ZipFile(os.path.join(pub, "part-two.zip")) as z:
            self.assertEqual(z.namelist(), ["01_lot.jsonl"])
            ids = [T.json.loads(l)["id"] for l in z.read("01_lot.jsonl").decode().splitlines()]
        self.assertEqual(ids, ["00020_00002", "00030_00003"])
        with open(os.path.join(pub, "glossary.tsv"), encoding="utf-8") as f:
            self.assertIn("side character", f.read())

    def test_archive_reproductible(self):
        pub = self.exporter()
        with open(os.path.join(pub, "part-two.zip"), "rb") as f:
            avant = f.read()
        pub = self.exporter()
        with open(os.path.join(pub, "part-two.zip"), "rb") as f:
            self.assertEqual(f.read(), avant)

    def test_fusion_avec_archive(self):
        pub = self.exporter()
        rc, en = self.fusionner(pub)
        self.assertEqual(rc, 0)
        self.assertEqual(en, {u["id"]: u["en"] for u in self.unites})

    def test_fusion_sans_archive_garde_l_original(self):
        pub = self.exporter()
        rc, en = self.fusionner(pub, sans_archive=True)
        self.assertEqual(rc, 0)
        self.assertEqual(en["00020_00002"], "")
        self.assertEqual(en["00030_00003"], "")
        self.assertEqual(en["00010_00001"], "line 1")

    def test_archive_donnee_a_part(self):
        pub = self.exporter()
        rc, en = self.fusionner(pub, os.path.join(pub, "part-two.zip"), sans_archive=True)
        self.assertEqual(rc, 0)
        self.assertEqual(en["00030_00003"], "line 3")

    def test_id_en_double(self):
        pub = self.exporter()
        with self.assertRaises(T.Erreur):
            self.fusionner(pub, os.path.join(pub, "part-two.zip"))

    def test_unite_absente_non_traduite_a_la_reinjection(self):
        u = T.Unite()
        u.premier = u.dernier = 0
        u.lignes = [0]
        E = [(0, 1, "texte", ("あ".encode("cp932"),))]
        erreurs, lignes = T.controler_unite(E, u, {"id": "00000_00001", "en": ""})
        self.assertEqual((erreurs, lignes), ([], None))


if __name__ == "__main__":
    unittest.main()
