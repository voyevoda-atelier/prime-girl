# The game: PRIME GIRL

> Adult content: see the warning at the top of the [README](../README.md).

## What it is

| | |
|---|---|
| Title | PRIME GIRL (the Japanese title is the same words in katakana) |
| Developer / publisher | Falstaff / TRIFACT |
| Released | 26 October 2001, Japan, Windows, CD-ROM, rated 18+ |
| Language | Japanese only; no official translation |
| Length | about 9 hours (VNDB) |
| VNDB | [v16597](https://vndb.org/v16597) (release `r38020`) |

PRIME GIRL is a visual novel with a calendar and a town map. It follows
Takuya Minagawa, a programmer at a small software firm, over four weeks of
winter, from Christmas Eve 2000 to 20 January 2001, in a fictional city
called Ayakane. Its cast are working adults and students around a small
cocktail bar; there is no school setting. Days are cut into time slots;
in the free ones, the player picks a place on the map, and whom Takuya
meets decides what follows. Choices are either a menu or **keywords**
inside a line of dialogue that the player clicks. There is no narration:
every line is spoken or is one of Takuya's thoughts, and everyone but
Takuya is voiced. The game has thirteen endings, an event gallery, a scene
replay list, a music room and two bonus scenarios unlocked by progress.
The music is MIDI.

Why it is worth the effort: it was never re-released, never translated
and, before this project, nothing could read its files outside the
original Windows executable, which depends on DirectX 8-era Windows
components. The engine is its own ("Driver", as its error messages call
it), and no other game is known to use it.

## Characters

| Character | Age | |
|---|---|---|
| Takuya Minagawa | 23 | programmer at Office ASH, the player character |
| Kiriko Nanase | 20 | junior college student |
| Ryo Izaya | 23 | office worker at a large company |
| Makoto Izaya | 19 | Ryo's younger sister |
| Kei Kamine | 23 | works at an auto repair shop |
| Tadasuke Enomoto | 23 | Takuya's best friend since middle school |
| Maya-san | 28 | runs the bar "maya" |

The ages of Kiriko, Ryo, Kei and Tadasuke are given by the script, in
Takuya's recap of the evening of 24 December, and Maya-san states hers;
the script gives no figure for Takuya and Makoto, whose ages come from
VNDB's character entries for the game. VNDB's ages agree with the script
wherever the script gives one. The script says twice that Makoto "has
school" (gakkō, a word that covers any school, college included) without
saying which; the translation writes "class" (units 8f037_07379 and
8f13a_07384).

## Availability

VNDB lists a single release, the 2001 CD (catalogue number TFT-XG-01),
and no other edition: no re-release, no download edition, no English
release (checked through VNDB's public API on 14 December 2026). The game
is out of print and is only found second-hand. This project does not link
to any copy of the game and will not send one.

## The edition this port targets

The installed game with **`P_GIRL.EXE` version 1.01** (278 528 bytes). The
engine recognises the executable by size and hash and reads a few tables
from it; any other executable is refused. Version 1.00 was never examined.

The port was developed and tested with **one installed copy** of the
game, with the 1.01 executable; the files of the CD itself were not
examined. File sizes of that copy are listed in
[getting-started.md](getting-started.md#1-check-your-copy-of-the-game).

## Files to provide

| File | What it holds |
|---|---|
| `p_girl.scr` | the script (commands and Japanese text, every byte inverted) |
| `p_girl.dat` | 954 images (PNG and palettised BMP) |
| `p_girl.se` | 122 sound effects (WAV) |
| `p_girl.vc` | 6 669 voices (MP3) |
| `bgm*.mid` | the music (MIDI) |
| `PGOP.mpg`, `PGED.mpg` | opening and ending movies (MPEG-1) |
| `P_GIRL.EXE` | the original program: not run, a few tables are read from it |

None of these is in this repository. Formats:
[file-formats.md](file-formats.md).

## Saves

The rewritten engine has its own plain-text save files (16 slots and the
global data), described in [file-formats.md](file-formats.md#7-save-files-of-the-rewritten-engine);
where they are: [getting-started.md](getting-started.md#5-saves). Saves of
the original game (`P_GIRL.sav`) are neither read nor written. A save made
in Japanese loads in English and the reverse.

## Content

An adult game; see the warning at the top of the [README](../README.md).
The English of its sex scenes is kept in a compressed archive of the
repository rather than in the plain-text files
([decision D34](decisions.md#d34-adult-scenes-in-a-separate-archive)).
The plain-text files contain no explicit passage.

## Known issues

- The original game has never been run by this project: the engine's
  behaviour is a reading of the executable, not a comparison on screen.
- Image transitions that the script never uses are drawn as a fade.
- Seven props in the gallery whose text could not be read with certainty,
  shop signs in backgrounds and logos keep their Japanese text.
- Full list: [status.md](status.md).
