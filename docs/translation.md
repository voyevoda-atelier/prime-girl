# The English translation

How the English translation of PRIME GIRL was made, how much of it was
checked and how, and what its limits are. The choices it makes (suffixes,
names, recurring terms) are in [translation-choices.md](translation-choices.md);
the files are described in [../translation/README.md](../translation/README.md);
the technical side (extraction, reinjection, width, images) in
[translation-patch.md](translation-patch.md).

> The translation includes the game's adult scenes; see the warning at the
> top of the [README](../README.md).

## In numbers

| | |
|---|---|
| Text units (one speaker's block of text in one page of the text window) | 11 610, in 44 batches |
| Japanese text | 248 513 characters |
| Choices | 643 (532 menus, 111 keyword choices inside dialogue), 1 437 keywords |
| Speakers | 35, all translated through the glossary |
| Strings of the executable | 89 inventoried, 48 visible, all translated (91 lines in `strings.tsv` with 2 strings of the rewritten engine) |
| Text images | about 40 carry Japanese text; 28 are remade in English by a tool |
| Never displayed | 37 units (texts of system voices, a cut scene), translated too |
| Published | 10 130 units in plain text, 1 480 (the adult scenes) in `translation/adult-scenes.zip` |

## Method

The method is the one shared by the author's translation projects:
accuracy first, and choices written down before the work starts.

1. **Extraction.** `outils/pg_texte.py extraire` turns the script into work
   files: one line per unit, with a stable identifier, the speaker, the
   Japanese with its control characters, and an empty English field. The
   tool is checked by round trips: an untouched extract put back gives the
   original script byte for byte (details in
   [translation-patch.md](translation-patch.md#4-reinjection)).
2. **Style sheet and glossary, before the first line.** Register,
   honorifics, name order, the voice of each main character, recurring
   terms; the author settled the main points on 13 December 2026 (see
   [translation-choices.md](translation-choices.md)). Both grew during the
   work.
3. **Translation in batches.** An AI assistant translated the script batch
   by batch, with the style sheet, the glossary and the flow of each batch
   (`pg_texte.py flot`): the file follows the script's order, not the order
   on screen. In the pilot batch the translation's branches were right,
   but the translator's own notes paired replies with the wrong option and
   stated an incomplete rule for branches, and a line shared by three
   answers only fitted two of them. The flow, which gives the order on
   screen, is there to avoid such mistakes. A trial of two AI
   models on comparable batches decided which one translated the rest
   ([decision D33](decisions.md#d33-the-translation-model-after-a-comparative-trial)).
4. **Independent review against the Japanese.** A second AI pass, which
   did not see the translator's reasoning, compared batches with the
   Japanese and reported meaning errors, voices out of character and
   departures from the glossary. It does not correct anything itself;
   corrections are a separate step.
5. **Automatic checks.** `pg_texte.py controler` (identifiers, keywords
   `<…>`, forbidden characters, code page 932, menus, page fill) and a
   generic checker for JSON and untranslated lines, after every batch and
   every correction. In the finished translation: 0 errors, 0 page
   overflow, 532 menus with 0 problems.
6. **Back into the game.** The text was reinjected and read on screen in
   the rewritten engine (title, dialogue pages, keyword choices, menus,
   bonus scenarios, text images), and the whole script was measured in
   pixels with the chosen font: no line goes past the margin.

## How much was reviewed

- **During the translation (13 December 2026):** batches 1 to 9 reviewed
  in full; batches 10 to 44 by samples (every menu and keyword line,
  every line the translator flagged, every adult scene, a quarter of the
  rest; the thirteen endings and one late batch in full). About one meaning
  error per 500 units reviewed; all were corrected. In all, 6 172 units
  were compared with the Japanese at that stage.
- **Complete review (14 December 2026):** the 5 438 units not yet compared
  were compared with the Japanese, unit by unit in on-screen order; the
  6 172 already compared were not read a second time. Found: 1 meaning
  error, 32 departures from the style sheet or the glossary (mostly a few
  letters each) and 5 points to revisit; the twelve meaning errors of the
  earlier reviews were checked one by one and are all corrected. The same
  review checked the characters' ages (see
  [the-game.md](the-game.md#characters)).
- **Counter-check:** because that error rate was low compared with the
  earlier reviews, two batches (589 units) were compared again in full by
  a fresh reviewer: 0 meaning errors, 6 departures from the style sheet, 4
  points to revisit.
- **Corrections** of the complete review and of the counter-check: made
  on 14 December 2026, see [Status of this export](#status-of-this-export).

So every unit has been compared with the Japanese by an AI reviewer at
least once, and none by a human.

## Limits

This is an amateur translation, not a professional localisation. The text
is translated by an AI assistant and checked against the Japanese by a
second AI pass. The author's own review is of the English, by samples and
in play; the author does not read Japanese, so lines are not checked
against the original by a person. The reviews reduce errors; they do not
remove them all.

Other limits:

- The original game was never run: the text was read on screen in the
  rewritten engine only.
- A few names were read from the voices by ear, because their reading is
  not written anywhere in the game (the city, a street, a hot spring, an
  author); see [translation-choices.md](translation-choices.md#names).
- Seven gallery props whose Japanese text could not be read with
  certainty, shop signs and logos are not translated.
- No official English release exists. If one is announced, or if the
  rights holders ask, the translation will be withdrawn.

## Status of this export

The files in `translation/` were exported on 14 December 2026 from the
working files by one command:

```sh
python3 -I outils/pg_texte.py exporter WORK translation \
        --glossaire WORK/glossaire.tsv \
        --chaines WORK/hors-script/chaines.jsonl \
        --images WORK/hors-script/images-en.tsv \
        --archive translation/adult-scenes.tsv
```

where `WORK` is the private working folder (with the Japanese). The export
keeps only the identifier, the English speaker name and the English of
each unit; the translators' notes, which quote the Japanese, stay private,
and so do the working remarks of the glossary (the choices that need a
remark are explained in [translation-choices.md](translation-choices.md)).

This export includes the corrections made after the complete review and
the counter-check (14 December 2026): the meaning error, the 32 and 6
style departures, the points to revisit that could be settled, and 16
similar lines found while harmonising, 65 units in all. One point stays
open: a line whose sense depends on hearing its voice. After these
corrections, `controler` again reports 0 errors and 0 page overflow. The
corrected lines had not been reviewed again by a separate pass at the time
of this export; a later counter-review read 18 of them against the
Japanese and found no error. Two more lines were then changed so that
Makoto, who is 19 according to VNDB, goes to "class" rather than "school"
(the script does not say which school; see
[the-game.md, Characters](the-game.md#characters)); the checks were run
again with the same result.

## The adult scenes archive

The English of the adult scenes is published in
`translation/adult-scenes.zip`, not in the plain-text files
([decision D34](decisions.md#d34-adult-scenes-in-a-separate-archive)):
1 480 units in 26 ranges listed by identifier in
`translation/adult-scenes.tsv`. The text is then neither displayed on the
repository's pages nor indexed by its search, while the translation stays
complete: `outils/pg_construire.py` merges the archive by default; with
`--sans-archive` those units stay in Japanese and the tool says how many.
The plain-text files contain no explicit passage.

Checked on 14 December 2026: the plain-text files and the archive together
hold the 11 610 units, identical to the working files, and the patch built
by default is identical byte for byte to one built from the working files.

## Contributing

Corrections are welcome as issues or pull requests. Quote the unit's
identifier and say what the original means; that is the argument that
settles it. To work with the Japanese next to the English, extract the
work files from your own copy of the game and fill them with this
translation:

```sh
python3 -I outils/pg_texte.py extraire GAME/p_girl.scr WORK/
python3 -I outils/pg_texte.py fusionner WORK/ translation/      # archive included
python3 -I outils/pg_texte.py controler GAME/p_girl.scr WORK/ --glossaire translation/glossary.tsv
```

The same tools let you translate into another language from scratch.
