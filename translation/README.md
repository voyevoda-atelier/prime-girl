# PRIME GIRL: the English translation

> **Adult content.** These files translate the whole game, including its
> sex scenes, whose English is in the archive `adult-scenes.zip`. See the
> warning at the top of the [README](../README.md).

This folder is the English translation of PRIME GIRL as text, **without the
Japanese**: the game's script is not here, only what this project wrote. To
play it, build the patch from your own copy of the game
([getting started](../docs/getting-started.md#3-build-the-english-patch-optional)).
How it was made and reviewed: [docs/translation.md](../docs/translation.md);
the choices: [docs/translation-choices.md](../docs/translation-choices.md).

These files are **not** under the repository's MIT licence, which covers
only this project's code and documentation: the translation derives from
the game's script, whose rights remain with their holders. It is published
for preservation, without any licence granted, and will be withdrawn at the
request of a rights holder.

## Files

| File | Contents |
|---|---|
| `script/NN_name.jsonl` | 10 130 of the 11 610 text units of the script, in 44 batches, one JSON object per line |
| `adult-scenes.zip` | the other 1 480 units, those of the adult scenes, in the same format (see [below](#the-adult-scenes-archive)) |
| `adult-scenes.tsv` | the ranges of identifiers that go into the archive (identifiers only, no text) |
| `glossary.tsv` | names and recurring terms: Japanese, English, category |
| `strings.tsv` | strings shown by the executable (save-slot labels, confirmations, errors) |
| `images.tsv` | English labels of the 28 remade text images |

### `script/NN_name.jsonl`

Batches follow the in-game calendar: `01_1224` is 24 December, `30` to `35`
Kiriko's route and `36` to `41` Ryo's route (15 to 20 January), `42_fins`
the endings, `43_bonus` the bonus scenarios, `44_non-affiche` units the
game never displays. Within a batch, units are in the order of the script,
which is not always the order on screen. A batch file lacks the units of
its adult scenes, which are in the archive.

```json
{"id": "007dc_00001", "speaker": "Takuya", "en": "If you don't mind... would you like to talk?"}
```

| Field | Meaning |
|---|---|
| `id` | `OOOOO_RRRRR`: hexadecimal offset of the unit's first line in the code of the original script, then its rank (decimal). Stable: the same for anyone who extracts the same script |
| `speaker` | the English name shown in brackets, from the glossary (Takuya's thoughts, in parentheses, are his lines too); empty for menus |
| `en` | the English text; `\n` separates lines. For a menu (`choice` in the work files), the first line is the prompt and each following line an option |
| `unused` | present for the 37 units the game never displays: `system-voice` (text of system voices) or `cut` (a cut scene) |

Rules the text must keep (checked by `outils/pg_texte.py controler`):

- the same number of keywords `<…>` as the Japanese, none empty, nested or
  split over two lines, and no other `<` or `>`;
- no `#`, no `$`, no control character, no empty line;
- only characters of code page 932 (plain ASCII is used throughout);
- menu options entirely between `<` and `>`, at most 40 displayed
  characters, ending with `.`, `!` or `?`;
- for the fixed-width script, at most 40 characters per line and three
  lines of text per page (the tool pre-wraps; the proportional script is
  wrapped by the engine).

### `glossary.tsv`

`term_ja<TAB>term_en<TAB>category`. Used by the reinjection to translate
the speakers' names and to check the menu prompt. The working remarks
(which quote the script and are in French) are not published; the choices
that need explaining are in
[docs/translation-choices.md](../docs/translation-choices.md).

### `strings.tsv` and `images.tsv`

`strings.tsv`: `id<TAB>text`, with `\n`, `\t` and `\\` escaped; `#` starts
a comment. 91 strings: 89 from the executable, with identifiers
`exe.date.MMDD` (day labels), `exe.creneau.N` (time slots), `exe.format.*`,
`exe.confirmer.*`, `exe.titre.*`, `exe.erreur.*`, `exe.police.*` (font
messages), `exe.ressource.*` (resource and display errors); and 2 of the
rewritten engine, `moteur.*`. The engine reads the Japanese originals from
your `P_GIRL.EXE` and replaces them with these.

`images.tsv`: `rank<TAB>key<TAB>text`, the English drawn by
`outils/pg_images.py` on the image of that rank in your `p_girl.dat`.

## The work files (with the Japanese)

The translation was made in work files that also hold the Japanese; they
are not published. With your copy of the game, one command recreates
them, and a second fills them with this translation:

```sh
python3 -I outils/pg_texte.py extraire GAME/p_girl.scr WORK/
python3 -I outils/pg_texte.py fusionner WORK/ translation/
```

`WORK/script/NN_name.jsonl` then has, for each unit:

| Field | Meaning |
|---|---|
| `id`, `en` | as above |
| `speaker` | the name as written in the script (Japanese); translated through the glossary at reinjection |
| `ja` | the Japanese text, lines separated by `\n`; never to be modified |
| `note` | translator's note (start it with `?` for a doubt) |
| `kind` | `dialogue` (has a name line: 11 078 units) or `choice` (a menu: 532); the tool also knows `narration` (no name line), which PRIME GIRL never uses |
| `page`, `place` | the page of the text window, and the lines left under the name |
| `jour`, `route` | in-game day (`1224` … `0120`) and route for the days that have two |
| `voice` | rank of the voice in `p_girl.vc`, if voiced |
| `kw`, `choice` | number of keywords, and the choice they feed |
| `replay` | the replayable scene that shows the unit, if any |
| `unused` | as above |

Also written: `lots.tsv` (batch summary), `personnages.tsv` (speakers)
and `extraction.json` (SHA-256 of the script, counts). Check a work folder
with:

```sh
python3 -I outils/pg_texte.py controler GAME/p_girl.scr WORK/ --glossaire translation/glossary.tsv
python3 -I outils/pg_texte.py controler GAME/p_girl.scr WORK/ --glossaire translation/glossary.tsv --couper 40
```

No line starting with `ERREUR` must remain.

### The flow of a batch

`python3 -I outils/pg_texte.py flot GAME/p_girl.scr WORK/` writes
`WORK/flot/NN_name.md`: for each choice, where each option leads, where the
branch ends and the shared trunk where branches meet again (its first line
must fit after every option); the places where the next unit on screen is
not the next in the file (jump, call and return, condition); the units
reached by several paths; and the units shown only under a condition
(`g[0] == k`: day k, 0 = 24 December; `g[3]`: route; `r[5]`: last place
picked on the map). An identifier followed by `[lot]` is in another batch.
Read it with the batch: without it, a reply that follows a choice is easily
attached to the wrong question.

## The adult scenes archive

`adult-scenes.zip` is a plain zip archive (no password; Python's standard
`zipfile` module or any unzip tool opens it). It holds one
`NN_name.jsonl` per batch that has adult scenes, in the format above.
Which units go there is set by `adult-scenes.tsv` (first and last
identifier of each range, compared by rank). The plain-text files contain
no explicit passage.

The scenes are kept apart so that their text is neither displayed on the
repository's web pages nor indexed by its code search. The translation is
still complete:

- `outils/pg_construire.py` and `pg_texte.py fusionner` read every `.zip`
  of the translation folder and merge it: the patch built by default is
  the same as if every unit were in `script/`;
- with `--sans-archive`, they leave the archive out: those 1 480 units
  keep the original Japanese text of your copy, and the tool says how many;
- a part kept elsewhere (another folder, archive or file) is added with
  `--partie PATH` (`pg_construire.py`) or as another argument of
  `fusionner`.

## Exporting (maintainers)

This folder is produced from the private work folder by one command (see
[docs/translation.md](../docs/translation.md#status-of-this-export)):

```sh
python3 -I outils/pg_texte.py exporter WORK translation --glossaire WORK/glossaire.tsv \
        --chaines WORK/hors-script/chaines.jsonl --images WORK/hors-script/images-en.tsv \
        --archive translation/adult-scenes.tsv
```
