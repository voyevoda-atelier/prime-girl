# File formats of PRIME GIRL

Byte-level specification of every file the game uses, detailed enough to
write a reader. Engine semantics (what a command *does*) are in
[original-engine.md](original-engine.md); this page says how things are
*encoded*. No game data is reproduced: counts and ranges are given as they
appear in the 2001 release with executable 1.01, as examples of structure.

Conventions: all integers are **little-endian**. `u8/s8`, `u16/s16`,
`u32/i32` are unsigned/signed integers of 8, 16, 32 bits. "Rank" means the
0-based index of an entry in an archive. Offsets written `0x…` inside a
file are byte offsets from the start of that file unless said otherwise;
addresses written `0x4…` are virtual addresses in `P_GIRL.EXE` 1.01.

Reference implementations in this repository: `outils/pg_archive.py`
(archives), `outils/pg_script.py` (script, Python prototype),
`moteur/src/archive.rs`, `moteur/src/script.rs`, `moteur/src/exe.rs`
(Rust). The Rust script decoder produces the same element list as the
Python prototype on the whole script (see
[reconstruction.md](reconstruction.md#3-proof-strategy)).

## 1. Archives: `p_girl.dat`, `p_girl.se`, `p_girl.vc`

The three archives share one format: a table of absolute offsets, then the
data. There are no names, sizes, types or flags.

```text
offset 0            u32 table[0]   = size of the table in bytes = 4 × N
offset 4            u32 table[1]
...
offset 4 × (N − 1)  u32 table[N−1] = file size (sentinel)
table[0] ...        data of entry 0, entry 1, ... back to back
```

- Entry *i* (0 ≤ *i* < N − 1) occupies bytes `table[i]` to `table[i+1]`.
  The first entry starts right after the table, so `table[0]` is both the
  table size and the start of entry 0.
- The last value is the file size: it is a sentinel, not an entry. N − 1
  is the number of usable entries.
- Offsets are non-decreasing. A reader should check that and that the last
  value equals the file size; both hold for the three archives.
- The original reader (FUN_004157e0) seeks to `4 × i`, reads two `u32`,
  and reads the difference.
- Entry types are recognised by their magic bytes: `\x89PNG`, `BM`,
  `RIFF`, MP3 frame sync (`FF FB`, `FF FA`) or `ID3`.

| Archive | Usable entries | Content |
|---|---|---|
| `p_girl.dat` | 954 | 695 PNG and 259 BMP |
| `p_girl.se` | 122 | WAV, PCM mono 22 050 Hz: 16-bit, except ranks 20 and 96 (8-bit) |
| `p_girl.vc` | 6 669 | MP3 |

The script refers to images, sounds and voices **directly by rank**.

### 1.1 Images in `p_girl.dat`

PNG images are standard (RGB for backgrounds, RGBA for sprites and some
interface sheets). The BMPs are palettised: 258 are 8-bit, and rank 15
(the snow and rain particles, 18 × 56) is 4-bit. The engine works in
32-bit surfaces; images are copied either opaque, with a colour key, or
blended (see [original-engine.md](original-engine.md#10-characters)). The
PNG alpha channel is generally **not** used by the original's copy
routines: transparency comes from colour keys (a COLORREF, or the colour of
pixel (0, 0) when the key is `0x400000`, or an opaque copy for
`0x800000`).

Layout of ranks in this release (all derived from the script header,
section 2.3, or from constants in the executable):

| Ranks | Content | Where the number comes from |
|---|---|---|
| 0–8 | "parts": interface sheets used by choices and title modes (0: title-mode buttons and song titles, 496 × 800; 1–3: map labels for day, evening, night, 160 × 768 RGBA) | header `[0x30]` + part index |
| 9–21 (some) | interface sheets known to us: 9 text-window tiles, calendar and menu bar (640 × 455); 10 LOAD/SAVE; 11 OPTION; 12 VOLUME; 13 GAME INFO (418 × 443, keyed on pixel (0, 0)); 15 snow and rain particles; 19 music room background; 20, 21 backgrounds of the thumbnail lists | constants in the executable |
| 22–74 | character body sprites (RGBA, 480 px high) | `perso` sprite field |
| 75–279 | gallery images (205) | header `[0x5c]`, `[0x60]` |
| 280–484 | gallery thumbnails (BMP 160 × 60: normal half, hovered half) | `[0x5c] + [0x60] + i` |
| 485–537 | scene-replay thumbnails (BMP 160 × 60) | `[0x5c] + 2·[0x60] + i` |
| up to 843 | other backgrounds and event pictures | `fond` value |
| 620–736, 737–808 | two ranges of backgrounds stored as day / evening / night triplets | header `[0x4c]`, `[0x54]` and `[0x50]`, `[0x58]` |
| 844–950 | eyes-and-mouths sheets | header `[0x38]` + animation index |
| 951–953 | chip images | header `[0x34]` + chip index |

Image sizes in this release: 497 of the PNGs are 640 × 480 RGB; 15 are
1280 × 480 (double-width pictures for panning or for the animated
background effect); sprites are RGBA, 480 px high; 258 of the BMPs are the
160 × 60 thumbnails.

**Sheets worth knowing for translators** (text drawn into images): the
calendar cells on sheet 9 (102 × 56 per day, six per row from y = 81),
the map labels on sheets 1–3 (two 80-px columns, normal and hover, twelve
64-px rows, one per place in the order of the executable's place table),
GAME INFO (sheet 13), and the song titles of the music room (sheet 0,
buttons of 192 × 40, normal at x = 0 and hover at x = 192, sixteen rows;
sheet 19 repeats the same sixteen buttons pixel for pixel, at
(48 + 204·(k div 8), 48 + 40·(k mod 8)): remake sheet 0, then copy).
More notes for anyone redrawing text in images:

- the calendar's month is a small square at the left of each day cell;
  the last cell of the grid is empty and gives a clean background for it;
- the map label sheets are RGBA and their alpha follows the text, but the
  engine copies them opaque or with a colour key: after redrawing a label,
  rebuild the alpha too;
- GAME INFO has six rank boxes of 120 × 24 stacked at x 298–417 (highest
  rank on top), and the current rank box is copied once more into the
  panel: redo it after the boxes;
- most title cards have their bare background stored as another entry of
  the archive, and the incoming-call phone screens differ only by the
  name, so each is a clean background for the others;
- title cards use white text with a soft drop shadow offset by (2, 2);
  some add a coloured outline and glow.

See [translation-patch.md](translation-patch.md#7-images).

### 1.2 `p_girl.se`

Each entry is a complete RIFF WAVE file, PCM, mono, 22 050 Hz, 16-bit
except ranks 20 and 96, which are 8-bit (unsigned, as WAV requires).
A reader must rely on the `fmt ` chunk; the original hands the data to
DirectSound.

### 1.3 `p_girl.vc`

Each entry is a complete MP3 file (MPEG audio layer III). The original
decodes them through the Windows ACM codec. Our engine decodes them with
`symphonia`.

## 2. Script: `p_girl.scr`

One file holds the whole script (about 1 MB in this release): a header
then the code.

### 2.1 Byte inversion

Every byte of the file is inverted (`b' = ~b = b XOR 0xFF`, FUN_00415b00).
After inversion the file starts with the signature below; a reader can
accept both forms by testing the signature first, as ours do.

### 2.2 Header

The header is read sequentially (FUN_004101e0):

| Order | Size | Content |
|---|---|---|
| 1 | 2 + 2 | `u16 0x49`, `u16 0x90`: driver version the script was built for |
| 2 | 26 × 4 | 26 `i32` fields, stored by the engine at offsets `0x10`…`0x74` of its script structure (table 2.3); field `[off]` is at file offset `4 + (off − 0x10)` |
| 3 | `[0x10]` × 8 | **labels**: `i32` offset from the start of the code, `i32` track flag (0/1) |
| 4 | `[0x64]` × 4 | **table64**: `i32` offsets from the start of the code (scene-replay entries) |
| 5 | `[0x14]` × 4 | initial values of the `g` variables |
| 6 | `[0x18]` × 4 | initial values of the `s` variables |
| 7 | `[0x1c]` × 12 | **parts**: `i32` preload flag, `i32` colour key, `i16` cell width, `i16` cell height (0 = whole image); the last three as our engine uses them |
| 8 | `[0x20]` × 8 | **chips**: `i32` colour key, `i16` cell width, `i16` cell height |
| 9 | `[0x24]` × 20 | **animations** (face sheets): `i32` colour key, then 8 × `i16`: eyes x, y, w, h, mouth x, y, w, h |
| 10 | if `[0x28]` > 0 | **movie names**: name block (below) |
| 11 | if `[0x2c]` > 0 | **MIDI names**: name block |
| 12 | 4 (+ …) | `i32` flag; if non-zero: `u16` length *L* and *L* bytes, then, if `[0x10]` > 0, `i32` *k* and *k* × `[0x10]` bytes. Zero in PRIME GIRL: this form is known from the loader only |
| 13 | 4 | `i32` size of the code |
| 14 | rest | the code |

**Name block**: `u16` length *L*, then *L* bytes. The block starts with
*n* × `u16` offsets, each relative to the start of the block (just after
the length), pointing at NUL-terminated ASCII file names stored after the
offsets. *n* is the count from the header field, not stored in the block.

The code starts right after the code-size field; it should end at the end
of the file. In this release the header is 64 083 bytes long.

### 2.3 Header fields

Values of this release in parentheses. "Used" means we found the read in
the executable.

| Field | Meaning | |
|---|---|---|
| `0x10` | number of labels (7 531) | used |
| `0x14` | number of `g` variables (216) | used |
| `0x18` | number of `s` variables (38) | used |
| `0x1c` | number of parts (9) | used |
| `0x20` | number of chips (3) | used |
| `0x24` | number of animations (107) | used |
| `0x28` | number of movies (2) | used |
| `0x2c` | number of MIDI files (16) | used |
| `0x30` | first image of the parts (0) | used |
| `0x34` | first image of the chips (951) | used |
| `0x38` | first image of the face sheets (844) | used |
| `0x3c`, `0x40`, `0x44` | -1, 0, -1 | no read found |
| `0x48` | 6 669 = entries of `p_girl.vc` | no read found; meaning *inferred* |
| `0x4c`, `0x54` | variant range A: first image (620), count (117) | used |
| `0x50`, `0x58` | variant range B: first image (737), count (72) | used |
| `0x5c` | first gallery image (75) | used |
| `0x60` | number of gallery images and of "image seen" bytes (205) | used |
| `0x64` | number of table64 entries and of "scene seen" bytes (53) | used |
| `0x68` | size of a third tracking array (0) | used |
| `0x6c`, `0x70` | an image range: first (266), count (14): double-size backgrounds never scrolled in the gallery | used |
| `0x74` | **byte offset in the code** of the title entry point (48) | used; must be recomputed when text before it changes length |

Four header items are byte offsets into the code and must be rewritten
whenever text length changes: the label offsets, the table64 offsets,
field `0x74` and the code size. Nothing else in the file contains an
offset: jump targets in commands are label numbers.

### 2.4 Code: elements

The code is a stream of **elements**. Classify the byte at the current
position with `_mbbtype` under code page 932:

| Byte | Class |
|---|---|
| `0x81`–`0x9F`, `0xE0`–`0xFC` | lead byte of a 2-byte Shift-JIS character |
| `0x20`–`0x7E`, `0xA1`–`0xDF` | single-byte character |
| anything else (`0x00`–`0x1F`, `0x7F`, `0x80`, `0xA0`, `0xFD`–`0xFF`) | ignored, one byte |

Then:

- `#` (`0x23`, single-byte): a **command**. The next byte is the opcode
  (`0x00`–`0x20`), followed by its operands (section 2.6). The original
  does not check the opcode range.
- any other character: start of a **text element**, which runs character
  by character (a lead byte takes 2 bytes; `$` also takes 2 bytes, itself
  and the next) until a `0x00` byte (consumed, ends the line), a `#`, or an
  ignored byte (not consumed).
- an ignored byte: skipped. In this release there is none: every `0x00`
  in the code ends a line of text.

Inside text, `<` and `>` (single-byte) open and close a keyword and do not
move the cursor. A line made of `【`, a name and `】` (`81 79` … `81 7A`)
is a speaker name by convention only; the engine treats it as text.

This release's code: 36 166 commands and 30 394 lines of text, and every
byte is accounted for. The last element is the 5-byte line `exit` after
the final `retour`: unreachable, and to be excluded by text extractors.

### 2.5 Operand "value" (`V`)

A 4-byte `u32` *w*:

| `w & 0xFE000000` | Decoding |
|---|---|
| `0x10000000` | variable `g[w & 0x1FFFFFF]` |
| `0x20000000` | variable `s[w & 0x1FFFFFF]` |
| `0x40000000` | register `r[w & 0x1FFFFFF]` |
| `0x80000000` | number marked **image**: `w & 0x1FFFFFF` |
| `0x08000000` | number marked **operator**: `w & 0x1FFFFFF` |
| `0x00000000`, bit 24 clear | non-negative number `w` |
| `0x00000000`, bit 24 set | negative number, 25-bit: `w − 2^25` |
| `0xFE000000`, bit 24 set | negative number, full 32-bit: `(i32) w` |
| other | invalid |

The script compiler wrote negative numbers in both forms; a tool that wants
to rewrite the script identically must keep the form (our decoders call the
25-bit one `imm25`). `L` below is a value that must be a variable (g, s or
r).

Operators (values marked operator): arithmetic 0 `+`, 1 `-`, 2 `*`, 3 `/`,
4 assign, 5 `&`, 6 `|`, 7 `^`, 8 `~`; comparisons 9 `>`, 10 `>=`, 11 `<`,
12 `<=`, 13 `==`, 14 `!=`.

### 2.6 Commands

Operand layout after `#` and the opcode. Types: `V` value (4 bytes), `L`
variable reference (4 bytes), `s8`, `s16`, `z` NUL-terminated string.
Names are ours ([original-engine.md](original-engine.md#46-command-reference)
gives the meaning). Opcodes marked † never occur in this release; their
layout comes from the handler only.

| Op | Name | Operands |
|---|---|---|
| 00 | `reinit_partie` | — |
| 01 | `appel_sys` | `V` function number |
| 02 | `aller` | `V` label |
| 03 † | `marque_lu` | `s16` label |
| 04 | `sauf_si` | `V` label, `s16` *n*, `V` mode, then *n* × (`V` left, `V` operator, `V` right) |
| 05 | `calcul` | `s8` *k*, `L` target; if *k* = 3: `V` value; otherwise `V` a, `V` operator, `V` b |
| 06 | `appel` | `s16` label, `s8` *n*, *n* × `V` arguments |
| 07 | `retour` | — |
| 08 | `texte_instant` | `s8` |
| 09 | `bouton_menu` | `s8` button id (-10, -11, -12), `s8` enabled |
| 0a | `regle_1af8` | `V` |
| 0b | `saut_lu` | `V` |
| 0c | `scene_vue` | `s16` scene index |
| 0d | `fin_rejeu` | `s8` |
| 0e † | `suivi_b` | `s16` |
| 0f † | `fin_rejeu_f` | `s8` (same handler as 0d) |
| 10 | `musique` | `s8` mode; if mode is 1 or 2: `V` MIDI index |
| 11 | `voix` | `s16` voice rank, `s8` wait, `s8` speaker |
| 12 | `son` | `s16` sound rank (-1 stop), `s8` mode |
| 13 | `fond` | 5 × `V`: image or colour, duration, transition, x, y |
| 14 † | `image` | 10 × `V` |
| 15 | `effet_0b` (shake) | `s8` a, `s16` b, `s16` c |
| 16 | `attente` | `V` duration, `s8` (read and ignored) |
| 17 † | `chrono` | `s16`, `V` |
| 18 | `choix` | see 2.7 |
| 19 | `carte` | `V` map id, `s16` part image |
| 1a | `effet` | `s8` *k*; if *k* is `0x13` or `0x18`: `s8` a; if *k* is `0x17`: `s8` a, `s8` b; otherwise nothing |
| 1b | `perso` | `s8` a, `s8` b, `s16` sprite, `s16` sheet, `s8` face, `s8` f, `s8` g, `s8` h |
| 1c | `fenetre_texte` | `s8` |
| 1d | `panoramique` | 5 × `s16`: duration, x1, y1, x2, y2 |
| 1e | `effet_15` (animated background) | `s16` interval in ms |
| 1f | `video` | `V` movie index, `s8` clickable |
| 20 | `puce` | `s8` *k*; if *k* = 0: 6 × `V` (image, x, y, sequence, duration, interval) |

Notes:

- `calcul` with *k* = 4 occurs with an unmarked operator value for
  "+ 1"; the handler computes `a op b` the same way.
- `appel` has no argument in this release (*n* = 0 everywhere).
- In `sauf_si`, the operator is the middle value of each triple. The mode
  value is marked operator when it is 5 (238 commands) or 6 (24); the
  other 1 035 carry a plain -1.

### 2.7 `choix` (opcode 0x18)

```text
s8  nb                 number of elements
s8  type               0 (keyword choice, window kept), 1–3 (window
                       hidden), 4 (window kept); the script uses 0 (643)
                       and 3 (5, title menu)
V   delay              ms; > 0: time limit
V   delay label        label jumped to when the time limit expires
s16 part               only if type = 3: image rank of the part sheet
nb × element:
    s8  kind
    V   target         label (or place, page action...)
    kind 1, 2: V x, V y, z text
    kind 3:    V x, V y, s8 row
    kind 4:    V x, V y, V w, V h
    kind 0:    nothing (the element is the next keyword of the last message)
```

Special coordinates: `0x100000` centred (FUN_00413040, which handles
only this one); `0x40000`, `0x80000`, `0x200000` relative to the previous
element or the current position, handled in the choice routine itself.
For kind 0, the k-th element of the choice takes the rectangle of the k-th
keyword written since the last click wait or
choice; a valid script has as many kind-0 elements as keywords.

### 2.8 Text encoding rules (for anyone writing text back)

- Encoding: Shift-JIS as understood by Windows code page 932.
- A line ends with `0x00`. An empty line (two `0x00` in a row) is not
  representable as text: the second `0x00` is an ignored byte.
- Forbidden in text: `#` (opens a command), `$` (escape, 2 bytes), control
  bytes, and the bytes `0x80`, `0xA0`, `0xFD`–`0xFF`, which the engine
  would skip.
- `<` and `>` must be balanced on one line and not nested.
- A whole line of the form `【…】` is displayed as a speaker name line.

## 3. MIDI files

Standard MIDI files, all **format 1**, division 480 ticks per quarter note,
one SysEx message each, initial tempo 250 000 µs per quarter note;
controllers 0, 7, 10, 11, 32, 91 and 93 are used. The script header's
MIDI name block lists 16 file names; the game folder contains one more
file, `bgm15S.mid`, that is never referenced (and is the only one without
controllers 0 and 32). The original plays them with DirectMusic and the
Microsoft GS sound set; a reimplementation needs its own General MIDI
SoundFont.

## 4. Movies: `PGOP.mpg`, `PGED.mpg`

MPEG-1 **system streams** (ISO/IEC 11172-1): video stream `0xE0`, MPEG-1
video 320 × 240 at 30 frames per second (frame-rate code 5 in the
sequence header; 4 078 pictures for 2 min 16 s and 6 268 for 3 min 29 s),
about 4 Mb/s; audio stream
`0xC0`, MPEG-1 layer II, 44.1 kHz stereo, 192 kb/s. The movie index of
opcode 0x1f is a rank in the header's movie name block. Our engine
demultiplexes the packs itself (`moteur/src/video.rs`), decodes video with
`plmpeg` and audio with `symphonia`, and converts YCbCr to RGB with the
integer BT.601 coefficients of PL_MPEG.

## 5. Data inside `P_GIRL.EXE`

Some game data is not in the script but in the executable. Our engine
reads these tables **from the player's own `P_GIRL.EXE`** after
recognising its version (size and FNV-1a 64 hash of the whole file;
anything else is refused), so no copy is distributed. Addresses are
virtual addresses of version 1.01; convert them through the PE section
table (`moteur/src/exe.rs`).

| Address | Content |
|---|---|
| `0x438190` | **map table**: records of 13 `i32` (map id, then 12 flags "place offered"), ended by a record whose id is -1 (21 maps) |
| `0x438608` | **place coordinates**: 12 × (`i32` x, `i32` y) |
| `0x438738` | OPTION widget table, 13 records of 14 `i32` |
| `0x438a10` | VOLUME widget table, 10 records |
| `0x438c40` | menu bar widget table, 9 records |
| `0x438e38` | table of 28 pointers to the day labels used in save-slot labels (index = `g[0]`) |
| `0x438ea8` | table of 9 pointers to time-slot labels (index 0 empty) |
| `0x4391c0` | save-slot label template (printf) |
| `0x439944` | "number + sentence" template for load / overwrite confirmations |
| `0x4394e4`… | confirmation sentences, dialog titles and save error messages (Shift-JIS) |

A widget record is: two integers (1 and -1 in every record), then id,
source x, source y, destination x, destination y, width, height, then
state values (for example the first record of the menu bar table at
`0x438c40`). Hover uses the source shifted by one
width, disabled by two widths. (Our engine currently carries the widget
layouts as constants in its source; the map table and strings are read
from the executable. See [decisions.md](decisions.md).)

## 6. The original save file: `P_GIRL.sav`

**Read in the code only.** The game never ran: no real `P_GIRL.sav` was
examined, and the slot layout below was not reviewed independently. Our
engine does not read or write this file.

One file of **0x8000 bytes**, rewritten whole at every save (FUN_00411c60
with sizes 0x8000, 0x580, 0x2800; FUN_00415890).

System part, offset 0 to 0x2800 (written by FUN_00411cf0, read by
FUN_00412cc0), in order:

| Field | Size |
|---|---|
| `u32 0x49` (version) | 4 |
| effect speed, text delay | 2 × 4 |
| six settings | 6 × 4 |
| font name | 0x20 bytes, NUL-terminated |
| music and two sound channels: volume and state (*inferred*) | 4 × 2 × 4 |
| `s[0..37]` | 38 × 4 |
| "image seen" bytes | `[0x60]` = 205 |
| "scene seen" bytes | `[0x64]` = 53 |
| third tracking array | `[0x68]` = 0 |
| one byte per label: read or not | `[0x10]` = 7 531 |

Slots: 16 × 0x580 bytes from offset 0x2800. A slot (written by
FUN_00406740) holds, in order: `u32 1` (occupied); date as 6 × `u16`
(year, month, day, hour, minute, second); `g[0..215]` of the checkpoint;
the `0x0a` flag; the checkpoint's **byte offset in the code**; an argument
of the checkpoint; 9 `u32` of display state (including background x, y and
stack depth); 10 registers; 10 return **offsets**; the variant range of
the last background; then 3 character records of 7 `u32` (number, sprite,
sheet, face, f, g, h). Anything else on screen is rebuilt by replaying from
the checkpoint (*inferred*).

## 7. Save files of the rewritten engine

Our engine uses its own text format instead of `P_GIRL.sav`, for the
reasons given in [decisions.md](decisions.md). All files are UTF-8 text,
one `key values…` per line, `#` lines are comments. Folder: `save/` next
to the game files on Android, `--sauvegardes DIR` or the platform's user
data folder on a computer; never the game folder itself.

### 7.1 Positions: anchors

A position in the script is written as an **anchor** `c t k`:

- *c*: number of commands before the position;
- *t*: index of the text line within the text block that follows command
  *c* − 1 (0 at the start of the block);
- *k*: 1 if the position is command *c* itself, else 0.

Because a translation keeps every command identical and in the same order
(only text between commands changes), an anchor designates the same place
in the Japanese script and in any translated script. Pages always start at
the beginning of a text block, so checkpoint anchors have *t* = 0.

Two fingerprints identify the script: `empreinte-commandes`, FNV-1a 64 of
the bytes of all commands in order (identical for the original and its
translations), and `empreinte-script`, FNV-1a 64 of the whole file.

### 7.2 Slot file `emplacement-NN.txt` (NN = 01…16)

```text
# comment line
version 2
libelle <label as shown, for humans; the screen recomposes it>
date <year> <month> <day> <hour> <minute> <second>
empreinte-commandes <16 hex digits>
empreinte-script <16 hex digits>
position <anchor>
decalage <byte offset of the position in the code>
g <216 integers>
r <10 integers>
pile <anchor> ; <anchor> ; ...          (return addresses, at most 10)
pile-decalages <offset> <offset> ...      (same, as byte offsets)
fond <is image 0/1> <image or COLORREF> <x> <y>
perso <id> <sprite> <sheet> <face> <f> <g> <h>    (exactly three lines; id -1 = empty)
musique <index or -1> <looped flag>
son-boucle <looping sound rank or -1>
effet-durable <-1 | 0x15 | 0x17 | 0x18 as decimal> <argument>
plage-variante <0, 1 or 2>
regle-1af8 <value>
texte-instant <0/1>
boutons-menu <SAVE> <LOAD> <TITLE>      (0/1 each)
fin
```

Reading rules: every field above except `libelle`, `date` and
`empreinte-script` is required (`perso` exactly three times, the others
exactly once); every value is range-checked (variable count, sound and
MIDI counts, the `s8`/`s16` ranges of the commands, stack depth ≤ 10);
the file must end with `fin`. If the script is byte-identical
(`empreinte-script` matches), the byte offsets are used and must agree with
the anchors; otherwise the anchors are used. If even the command
fingerprint differs (a different version of a patch), the anchors are still
tried and the player is warned. Any failure: the slot is shown as damaged
and never loaded. Version 1 files (no `fin` line, written before
14 December 2026) are still read.

### 7.3 Global file `systeme.txt`

```text
version 2
s <38 integers>
lu <one 0/1 per label>
galerie <one 0/1 per gallery image>
scenes <one 0/1 per replayable scene>
delai-texte <0..2>
vitesse-effets <1..3>
volumes <total> <music> <voice> <effects>     (0..100)
muets <four 0/1>
gras <0/1>
ombre <0/1>
plein-ecran <0/1>
proportionnel <0/1>        (optional: font choice of the English patch)
fin
```

`s`, `lu`, `galerie` and `scenes` are required and must have the exact
length; repeated keys are refused. Companion files: `systeme.bak` (copy of
the last good `systeme.txt`, written only after the main file has been
written and read back identical), `systeme-abime-N.txt` (a damaged file
set aside, never overwritten), `systeme-ancien-N.txt` (an older `.bak`
that contained progress missing from memory, kept aside).

All files are written to a temporary name, flushed (`sync_all`), renamed
over the old one, then the folder is flushed.

## 8. Patch folder (English translation)

Read by our engine with `--correctif DIR` (on Android: `PrimeGirl/en/`).
Details in [translation-patch.md](translation-patch.md).

| File | Format |
|---|---|
| `p_girl.scr` | translated script, same format as the original (byte-inverted like it), text not pre-wrapped: for the proportional font |
| `p_girl-40.scr` | the same translation pre-wrapped at 40 half-width columns: for the fixed-cell font |
| `chaines.tsv` | UTF-8, one `id<TAB>text` per line, `#` comments; escapes `\n`, `\t`, `\\` |
| `images/NNNN.png` | replacement for image rank NNNN of `p_girl.dat`, same size and pixel format as the original; taken before the archive |
| `options.txt` | optional engine options, one or more per line; paths relative to the file's folder |

`chaines.tsv` identifiers: `exe.date.MMDD` (day labels),
`exe.creneau.1`…`8` (time slots), `exe.format.emplacement` (slot label
template), `exe.format.numero`, `exe.confirmer.*`, `exe.titre.*`,
`exe.erreur.*` (dialogs), and `moteur.*` for strings that exist only in the
rewritten engine (for example the confirmation it adds to TITLE on touch
screens).
