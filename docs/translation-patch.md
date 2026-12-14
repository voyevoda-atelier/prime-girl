# The English patch, technical side

How the text is taken out of the script, how a translation goes back in
without breaking anything, and how the patch is assembled and applied.
How the translation itself was done (method, AI use, review) is in
[translation.md](translation.md), the choices in
[translation-choices.md](translation-choices.md), and the files of the
published translation in [../translation/README.md](../translation/README.md).
The script format is in [file-formats.md](file-formats.md#2-script-p_girlscr).

## 1. Pipeline

```text
player's p_girl.scr
      |  pg_texte.py extraire
      v
work files (JSONL per batch: id, speaker, ja, en, ...)   + glossary
      |  translators fill "en";  pg_texte.py controler (mandatory)
      |  pg_texte.py exporter  -> translation/ (id, speaker, en; no Japanese;
      |                          adult scenes in translation/adult-scenes.zip)
      |  on the player's side: extraire again, then fusionner translation/
      v
pg_texte.py reinjecter              -> p_girl.scr     (free text, for the proportional font)
pg_texte.py reinjecter --couper 40  -> p_girl-40.scr  (pre-wrapped, for the fixed cell)
      |  pg_correctif.py  (+ executable strings: chaines.jsonl -> chaines.tsv)
      v
patch folder:  p_girl.scr  p_girl-40.scr  chaines.tsv  images/
      ^
      |  pg_images.py construire  (player's p_girl.dat + English labels + free fonts)
```

All tools are in `outils/`, written in Python, run with `python3 -I`. They
never write into the game folder: the output path is refused if it is the
original script (same file, through links or a case-insensitive file
system) or anywhere inside the game folder.

## 2. Units

A **unit** is what the player sees at once from one speaker: a block of
text inside a **page** of the text window. A page ends at a click wait
(opcode 0x16), a choice (0x18) or a voice that waits for its end (0x11
with *a* ≠ 0), as in the original engine; within a page, each
`【name】` line would start a new unit. In PRIME GIRL every page holds
exactly one unit, no command sits between two lines of a unit and no label
points inside one; the extractor checks these properties and refuses the
script otherwise. The fake `exit` line at the end of the code is excluded.

Result: **11 610 units** (248 513 Japanese characters), each with:

| Field | Content |
|---|---|
| `id` | `OOOOO_RRRRR`: hex offset of the unit's first line in the code of the original script, and its rank (decimal). Stable across extractions of the same script |
| `speaker` | the bracketed name, as in the script (translated through the glossary, not in the unit) |
| `ja` | the Japanese text, lines separated by `\n` |
| `en` | the translation, lines separated by `\n` |
| `note` | translator's note |
| `kind` | `dialogue` (has a name line), `choice` (a menu: prompt line then one option per line), `narration` |
| `page`, `place` | page id and lines left under the name |
| `jour`, `route` | in-game day (from the script's day dispatcher) and route for the days that have two |
| `voice` | voice rank, if voiced |
| `kw`, `choice` | number of keywords `<…>`, and the choice they feed |
| `replay` | the replayable scene that shows it, if any |
| `unused` | never displayed: `system-voice` (text of system voices, stored after a `return`) or `cut` (a cut scene); 37 units |

Units are grouped into **44 batches** of 31 to 398 units, by day, with
the two routes and the final sections (endings, bonus, never displayed)
in batches of their own. Also written: `lots.tsv` (batch summary),
`personnages.tsv` (speakers, with the voice speaker field as a
cross-check) and `extraction.json` (source SHA-256, counts).

Helper commands for translators:

- `flot` writes, per batch, the real on-screen order around each choice:
  where each option leads, shared trunks, places where file order and play
  order differ;
- `rejeu` lists, per replayable scene, the units it displays, following
  jumps, calls and choices (2 113 units).

Because the work files contain the Japanese text, they are **private** and
never published. What is published is their export without the Japanese
(`pg_texte.py exporter`, see [../translation/README.md](../translation/README.md)).
Anyone who owns the game gets the full work files back with `extraire`,
and can fill them with the published English with `fusionner`:

```sh
python3 -I outils/pg_texte.py extraire GAME/p_girl.scr WORK/
python3 -I outils/pg_texte.py fusionner WORK/ translation/
```

## 3. What a translation must keep

`pg_texte.py controler` checks every translated unit, and must be run by
translators and reviewers (the project's generic checker does not know
keywords):

- `ja` and `speaker` unchanged; every unit of the script present once
  (for the published translation, which has no `ja`, the Japanese is
  taken from the player's script and `speaker` must be the glossary's
  English name);
- the **same number of keywords** `<…>` as the Japanese, none empty, none
  nested, none split over two lines, and no stray `<` or `>`;
- no `#` (would open a command), no `$` (engine escape), no control
  character, no empty line (the engine cannot represent it);
- only characters of code page 932, and none of the bytes `0x80`, `0xA0`,
  `0xFD`–`0xFF`, which the engine would skip;
- no line of the form `【…】` (it would look like a name);
- menu units: each option line entirely between `<` and `>`, at most 40
  displayed characters, ending with `.`, `!` or `?` (optionally followed
  by a closing parenthesis or quote); the prompt line equal to the
  glossary's prompt;
- glossary entries encodable in code page 932 and free of `# $ < >`.

It also estimates page fill in fixed cells and reports pages over four
lines and lines wider than the window. In the finished translation:
0 errors, 0 overflow, 532 menus with 0 problems, 35 speakers out of 35
translated by the glossary.

## 4. Reinjection

`pg_texte.py reinjecter <p_girl.scr> <work dir> <output.scr> [--glossaire G] [--couper N]`

1. Every unit is checked as above; any error and nothing is written.
2. The code is rebuilt element by element: untouched elements are copied
   byte for byte; a translated unit becomes its name line (through the
   glossary) and its lines, each encoded in code page 932 and ended by
   `0x00`. With `--couper N`, lines are wrapped by words at *N* half-width
   columns, never inside a keyword.
3. The four offset items of the header are recomputed: the 7 531 label
   offsets, the 53 table64 offsets, **header field `0x74`** (title entry)
   and the code size. Jump targets need nothing: they are label numbers.
4. The output keeps the input's encoding (inverted if the input was).
5. The result is compared structurally with the original (`comparer`):
   all 36 166 commands identical, operands included, and in the same order;
   every label, table64 entry and field `0x74` in front of the same element
   as before; header otherwise identical; no ignored byte; in each of the
   643 keyword choices, as many keywords as elements.

Round-trip checks, run on the real script:

- with no translation, the output is **identical byte for byte** to the
  input;
- `essai identite` encodes every unit through the full path, each unit
  "translated" by its own Japanese: identical file;
- `essai longueurs` puts in fake ASCII text of very different lengths and
  line counts and renamed speakers: the comparison passes, and
  `pg_script.py verifier` accepts the result;
- field `0x74` moved behind text on a test copy is recomputed, and a wrong
  value is reported by `comparer`.

An independent reviewer wrote their own decoder and replacement texts
(9 691 units changed, 24 names) and confirmed the same properties with
their decoder only.

Since every command survives unchanged, saves of our engine stay valid
from one language or patch version to another (see
[decisions.md](decisions.md#d7-save-positions-as-command-anchors-plus-script-fingerprints)).

## 5. Width of the text

The original window: first line at x = 102, following lines at x = 125,
right margin 587 (the longest Japanese lines), buttons from 608, four
lines per page including the name; the original never wraps (see
[original-engine.md](original-engine.md#5-text-window-and-pages)).

Two scripts are built from the same translation:

- **`p_girl.scr`, free text** (default): the engine wraps by words at
  587 px with the proportional font Arimo Bold. Checked with the engine
  (`--mesurer-texte`): 0 page over four lines, 0 menu option wider than
  462 px, 0 line past the margin (widest line: 587 px).
- **`p_girl-40.scr`, pre-wrapped at 40 columns** (`--couper 40`): for the
  fixed 11-pixel cell that imitates MS Gothic. The rule for translators is
  **40 half-width characters per line, three lines of text** under the
  name; a 40-character line ends at x = 565.

OPTION switches between the two during play; the engine changes script on
the fly and keeps the position through anchors.

## 6. Strings of the executable

Some visible text is in `P_GIRL.EXE`, not in the script: the 28 day
labels and 8 time-slot labels of save slots, the slot label template, the
confirmation sentences (load, overwrite, quit), save error messages and
dialog titles: 48 visible strings out of the 89 we inventoried (the rest
are DirectX, memory and debug messages a rewrite does not need).

- The engine reads the Japanese strings from the player's executable at
  known addresses of version 1.01 (`moteur/src/chaines.rs`).
- The translation is a private `chaines.jsonl` (id, Japanese, English,
  note); `pg_correctif.py` writes **only the English** into `chaines.tsv`
  (`id<TAB>text`, escapes `\n`, `\t`, `\\`), plus strings that exist only
  in our engine (`moteur.*`).
- Templates: `exe.format.emplacement` receives the day label, the time
  slot, then year, month, day, hour, minute, second (printf style). In
  Japanese, a load or overwrite confirmation is `exe.format.numero`
  applied to the slot number and the sentence; if that template is empty
  (as in English), the sentence receives the number itself through `%d`.
  The trailing spaces of the Japanese January labels (alignment in a
  fixed-width font) do not need to be kept.
- The widest English slot label (52 characters) did not fit the slot
  frame; the engine reduces the font to fit between x = 148 and the folded
  corner of the frame (x ≈ 530).

## 7. Images

About 40 images of `p_girl.dat` carry Japanese text. `outils/pg_images.py`
remakes the ones that matter:

| Group | Images |
|---|---|
| Interface | calendar (month in each day cell), map labels (day, evening, night sheets), GAME INFO, music room titles (two sheets) |
| Title cards | warning, bonus scenario cards and credits, release date, a character introduction |
| Props | phone screens (caller name, banner, buttons, missed call, call history), two handwritten greeting cards |

Left in Japanese: seven props whose text could not be read with certainty,
an image that is never shown, shop signs in backgrounds, logos.

How it works:

- the original image is read from the player's archive (`--jeu`) or from
  an extraction folder; the English labels come from a TSV file of the
  translation (`NNNN<TAB>key<TAB>text`); the tool itself contains only
  coordinates, colours and recipes, no image and no text of the game;
- the Japanese text is removed by rebuilding the background: from a clean
  copy of the same background when the archive has one (most title cards
  do), otherwise by a low-frequency estimate from the known pixels
  (normalised convolution) plus grain copied from a neighbouring area, or
  synthetic Gaussian grain with the same covariance (an LCD screen);
- English is drawn with free fonts (Arimo; Liberation Serif and Sans
  Narrow; Caveat, Kaushan Script and Yuji Boku for handwriting), at the
  angle measured on a frame or rule for slanted text, rendered at 4× and
  downsampled (without that, hinting damages the letter spacing);
- the output `images/NNNN.png` has exactly the size and pixel format of the
  original; differences are limited to the text rectangles; `--planches`
  writes a before/after sheet per image for checking.

Format notes for anyone redoing these images (calendar cell layout, map
label rows and their alpha, GAME INFO rank boxes, music room buttons
duplicated pixel for pixel on two sheets, clean backgrounds available in
the archive, shadow and glow styles) are in
[file-formats.md](file-formats.md#11-images-in-p_girldat).

The images are retouched game images: **they are not distributed**. The
player builds them from their own archive (decision D15).

## 8. Building the patch

What a player needs: the installed game (executable 1.01), Python 3, this
repository, and for the text images numpy, Pillow (with FreeType) and the
free fonts listed in section 7. One command builds the whole patch folder
from the player's own game and the published translation:

```sh
python3 -I outils/pg_construire.py --jeu GAME --sortie en --polices FONTS
# without numpy/Pillow: --sans-images (the images then keep their Japanese text)
```

It runs, in order:

```sh
python3 -I outils/pg_texte.py extraire GAME/p_girl.scr WORK
python3 -I outils/pg_texte.py fusionner WORK translation/      # every .jsonl and .zip below it
python3 -I outils/pg_texte.py reinjecter GAME/p_girl.scr WORK free.scr \
        --glossaire translation/glossary.tsv
python3 -I outils/pg_texte.py reinjecter GAME/p_girl.scr WORK cut40.scr \
        --glossaire translation/glossary.tsv --couper 40
python3 -I outils/pg_correctif.py free.scr cut40.scr translation/strings.tsv en/
python3 -I outils/pg_images.py construire --jeu GAME --textes translation/images.tsv \
        --polices FONTS --sortie en/images
```

The translation may come in several parts. Every `.jsonl` file and `.zip`
archive of `.jsonl` files under the translation folder is read; another
part kept elsewhere is added with `--partie PATH` (a file, an archive or a
folder; repeatable). A unit found in no part keeps the original Japanese
text of the player's copy, and the tool prints how many units that is.
In this repository the adult scenes are in `translation/adult-scenes.zip`
(see [translation.md](translation.md#the-adult-scenes-archive)), merged by
default; `--sans-archive` leaves the archives of the translation folder
out (1 480 units then stay in Japanese).

Then give `en/` to the engine: `--correctif en/` on a computer, or copy it
to `PrimeGirl/en/` on Android. Without the folder the game runs in
Japanese; an image missing from `en/images/` simply keeps its Japanese
text.

Checked on 14 December 2026 with the published files: the free script
built from `translation/` (plain files and archive) is **identical byte
for byte** to the one built from the private work files (1 119 379 bytes,
all 36 166 commands identical to the original's), and so is the script
wrapped at 40 characters. Built with `--sans-archive`, the script keeps
the same 36 166 commands with 1 480 units in Japanese; the rewritten
engine plays it (2 million frames of automatic play, same coverage as the
complete script) and lays it out with no line past the margin.

Later work and open points (see [decisions.md](decisions.md)):

- the author's rule asks for player tools in Rust, as one executable that
  does these steps at once and is validated byte for byte against the
  Python prototype; postponed (D3);
- whether remade images could ever be distributed rather than built by
  the player is still open (D15).
