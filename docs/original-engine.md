# The original engine of PRIME GIRL

PRIME GIRL (Falstaff / TRIFACT, 2001, Windows, 18+) runs on an in-house
engine that calls itself a "driver" in its own error messages. No public
tool reads its files, no other game is known to use it, and as far as we
know nothing had been written about it before. This page describes how
the engine works, as we read it in the game's executable. The byte-level
layout of every file is in [file-formats.md](file-formats.md); how we
rebuilt the engine is in [reconstruction.md](reconstruction.md).

## How to read this page

Everything below comes from the executable `P_GIRL.EXE` **version 1.01**
(PE32 x86, built with MSVC, 278 528 bytes), decompiled with Ghidra and read in the
disassembly where Ghidra was unreliable, and from the game's own script,
checked with our disassembler. Addresses such as `FUN_004031e0` or
`0x413600` are those of version 1.01; they are given so that others can
check our reading. Version 1.00 was never examined.

**The original game has never been run** by us, neither on Windows nor in
a virtual machine nor under Wine. Nothing here was observed on the
original: it is a reading of code. We use these labels:

| Label | Meaning |
|---|---|
| *read* | read in the decompiled or disassembled executable |
| *checked* | read, and also confirmed against the whole script by our disassembler (counts, ranges, shapes) |
| *seen* | also seen on screen or heard, but **in our rewritten engine**, which follows the reading; not a comparison with the original |
| *inferred* | deduced without direct proof; may be wrong |
| *unknown* | not established |

Two independent reviews (a second decoder written from scratch, a second
disassembly read function by function) confirmed the script format and
most of the semantics; their corrections are included.

## 1. The game's files

| File | Role |
|---|---|
| `P_GIRL.EXE` | the engine; also holds some game data (map table, interface layouts, strings) |
| `p_girl.scr` | the whole script: one file, every byte inverted |
| `p_girl.dat` | image archive: backgrounds, sprites, interface sheets, gallery thumbnails (PNG and palettised BMP) |
| `p_girl.se` | sound effects archive (WAV) |
| `p_girl.vc` | voice archive (MP3) |
| `bgmNN*.mid` | music, standard MIDI files, named in the script header |
| `PGOP.mpg`, `PGED.mpg` | opening and ending movies (MPEG-1 system streams) |
| `P_GIRL.sav` | created by the game: settings, global progress and 16 save slots |

The archive and save paths are built as folder + `P_GIRL` + extension
(`wsprintf("%s%s%s", …)`, FUN_00401450, FUN_004101e0). The archives have
no file names: the script refers to an image, a sound or a voice by its
**rank** in the archive (*checked* for all three). There is no compression
and no encryption beyond the byte inversion of the script. No registry key
and no `.ini` file were found: settings live in `P_GIRL.sav`.

## 2. Architecture in one picture

```text
            Windows message loop (one frame >= 16 ms)
                          |
                    frame (FUN_00401c30)
   +----------------------+-----------------------------+
   | blocking effects running?  -> yes: only advance them |
   | no: eyes/mouths, then by state:                      |
   |   0 run script  1 wait click/delay  2 wait sound     |
   |   3 music fade-out  8 gallery picture  9 movie       |
   +------------------------------------------------------+
                          |
   compose: scene surface -> screen, non-blocking effects
   (snow, rain), chip, text window (always on top)
```

The game is a C++ program with virtual bases (MSVC). The interpreter, the
effect manager, the sound objects and the "game" class share one large
object; the "virtual" functions that matter (text, voice, sound, music,
end of replay, map) go through the vtable at `0x4342c4`, made of small
relays (`sub ecx,[ecx-4]; add ecx,k; jmp`) that must be followed by hand
to find the real code.

Drawing is done in software into 32-bit DIB surfaces (GDI `BitBlt`,
`StretchDIBits`, `TextOutA` for text). DirectSound plays voices and sound
effects, DirectMusic plays MIDI, DirectShow plays the movies, ACM decodes
MP3.

## 3. Start-up and the title entry point

- The script is read whole, every byte is inverted (`~b`, FUN_00415b00),
  and the header is parsed (FUN_004101e0). The first two 16-bit words must
  be `0x49` and `0x90`, the "driver version" the script was compiled for;
  otherwise the engine refuses with a "script and driver versions differ"
  message (*read*).
- The script pointer starts at the beginning of the code (`0x410c97`).
  The code begins with a call to the opening sequence (logos, opening
  movie) and then reaches the title menu (*checked*).
- A second entry point is hidden in the header: field `0x74` is a **byte
  offset into the code**, used when the game returns to the title
  (`0x401b3b`–`0x401b43`: pointer = start of code + field). In PRIME GIRL
  it points just after the opening call, so returning to the title skips
  the logos (*read*). Anyone who changes the length of text before that
  point must recompute this field; it looks like an ordinary counter.
- The title menu is a choice with a time limit: left alone for about half
  a minute, it jumps back to the opening sequence (*checked* in the
  script; *seen* in our engine).
- Before the title menu, the script runs `reinit_partie` (opcode 0x00),
  which computes the **completion rank** that decides which bonus entries
  the title shows (section 17).

## 4. The script machine

### 4.1 Text and commands in one stream

The code is a single byte stream in which commands and Shift-JIS text are
mixed. The interpreter (FUN_00411030) classifies the byte under the
pointer with the C runtime's `_mbbtype(c, 0)` under code page 932
(*read*):

- illegal or control byte (including `0x00`): skipped, one byte;
- single byte `#` (`0x23`): a **command**; the next byte is the opcode,
  the handler is taken from a table of 33 member pointers (12 bytes each,
  at `0x855714`, filled by FUN_0040fa20) and the pointer is advanced by 2
  before the call;
- any other single byte: one text character; `$x` takes 2 bytes; `<` and
  `>` open and close a **keyword**;
- Shift-JIS lead byte: one 2-byte character.

After each character, a following `0x00` ends the line (it is consumed and
the cursor moves to the next line, FUN_00411670). Text therefore has no
instruction of its own: a line of dialogue is simply bytes sitting between
commands.

There is **no bounds check** on the opcode: a code above `0x20` would make
the interpreter call through garbage. The code ends with a `return` followed
by the bytes `exit` and `0x00`, which the interpreter would take for a line
of text; it is never reached.

### 4.2 Values and variables

Most operands are a 4-byte "value" (FUN_00412ba0) whose top 7 bits give its
nature (*checked*):

| Tag | Nature |
|---|---|
| `0x10000000` | variable `g[i]`: game variables, part of a save |
| `0x20000000` | variable `s[i]`: system variables, global (survive across games) |
| `0x40000000` | register `r[i]`, 10 registers |
| `0x80000000` | number marked **image** |
| `0x08000000` | number marked **operator** |
| none | plain number, 25-bit sign-extended or full 32-bit |

The index or number is in the low 25 bits. The counts of `g` and `s`
variables and their initial values come from the script header (216 and 38
in PRIME GIRL). The registers have fixed roles in the script:

| Register | Use |
|---|---|
| `r[0]` | mode of choices and of title modes: 0 normal, 1 map, 2 gallery, 3 scene replay, 5 music room |
| `r[1]` | number of the last background image loaded (written by the engine) |
| `r[2]`… | call arguments |
| `r[5]` | place chosen on the map, plus one |

Arithmetic (FUN_00412720): 0 `+`, 1 `-`, 2 `*`, 3 `/`, 4 assign, 5 `&`,
6 `|`, 7 `^`, 8 `~`. Comparisons (FUN_004127d0): 9 `>`, 10 `>=`, 11 `<`,
12 `<=`, 13 `==`, 14 `!=`. Division by zero is not guarded (*read*).

### 4.3 Labels, read flags and skip

Jump targets in commands are **label numbers**, never byte offsets. The
header holds the label table: for each label, its offset from the start of
the code and a "track" flag. Jumping to label *n* sets the pointer to
start of code + offset; a negative label means the start of the code
(FUN_00411a20). When a tracked label is reached, the engine records it as
read in a one-byte-per-label array; reaching a tracked label not yet read
turns off skip mode. This is how "skip read text only" works (FUN_004130d0,
*read*). The array stores `rand(255) + 1`, not 1: only non-zero matters.

### 4.4 Calls and the stack

`appel` (call) pushes the return position as an offset from the start of
the code and stores its arguments in `r[2]` onward; `retour` pops. The
stack has **10 levels**. The check is made after the increment
(`cmp eax, 0xa; jle` at `0x4132f8`), so the 11th call first writes outside
the stack, into the next field of the object, and only then shows an error
(*read*). `reinit_partie` empties the stack and sets `r[0]` to 0.

### 4.5 Checkpoints: what a save really records

The engine does not save "where you are". It saves the last
**checkpoint**, a copy of the script position, the `g` variables and the
registers taken by FUN_00412f60. Three places take a checkpoint (*read*):

- `fond` (background change, opcode 0x13), at `0x413688`, before the
  characters are removed (virtual call at `0x413814`); the checkpoint holds
  no character state, so this order does not matter in the original (our
  engine, whose checkpoint also records the characters, takes it after the
  removal);
- `perso` (character, opcode 0x1b);
- the text output, when a new page starts (`0x4126ef`).

Loading a save resumes at that checkpoint and rebuilds the screen from
there. A consequence: the stored position and the return addresses are
**byte offsets** into the script, so a save only works with the exact
script that made it.

### 4.6 Command reference

The operand layout of each command is in
[file-formats.md](file-formats.md#26-commands). The names are ours. All
sizes are *checked*; meanings are *read* unless marked.

| Op | Name | What it does |
|---|---|---|
| 00 | `reinit_partie` | computes the completion rank into `s[1]`, the share of gallery images seen into `s[2]` and of scenes seen into `s[3]`; resets `g` to its initial values, empties the stack, sets `r[0]` = 0 |
| 01 | `appel_sys` | system call through a 2-entry table: 0 does nothing; 1 opens a title mode chosen by `r[0]` (2 gallery, 3 scene replay, 5 music room) |
| 02 | `aller` | jump to a label |
| 03 | `marque_lu` | mark a label as read (handler exists; not used in the script) |
| 04 | `sauf_si` | **jump if the condition is false**; up to *n* conditions; mode ≤ 0: first condition only; 5: jump if any is false; 6: jump if all are false; any other positive mode: never jump |
| 05 | `calcul` | `var = value` or `var = a op b` |
| 06 | `appel` | call a label with arguments in `r[2]`… |
| 07 | `retour` | return |
| 08 | `texte_instant` | non-zero: text appears without delay (and effects run at base speed) |
| 09 | `bouton_menu` | enable or disable a menu-bar button: -10 SAVE, -11 LOAD, -12 TITLE |
| 0a | `regle_1af8` | sets a flag that allows the effect-speed setting to apply (one use in the script, value 1) |
| 0b | `saut_lu` | writes the skip flag (*inferred* purpose) |
| 0c | `scene_vue` | marks a replayable scene as seen |
| 0d, 0f | `fin_rejeu` | end of a replayed scene: no effect in normal play; in a title mode, 0 fades to black (3000 ms) and 1 returns to the scene list (or to the title) |
| 0e | `suivi_b` | marks an entry of a third tracking array, empty in this game |
| 10 | `musique` | 1 play once, 2 play looped, 3 fade out (the script waits), other: stop now |
| 11 | `voix` | play voice *n*; optionally wait for its end; the last field is the speaker number used for lip sync |
| 12 | `son` | play sound effect *n*: 1 play and wait, 0 or 2 play, 3 loop, -1 stop |
| 13 | `fond` | background: image or colour, duration, transition, x, y; removes the characters; takes a checkpoint |
| 14 | `image` | 10-value layer drawing (not used in the script) |
| 15 | shake | screen shake (section 11) |
| 16 | `attente` | wait: 0 for a click, > 0 for *n* ms (skippable), < 0 for *n* ms (not skippable) |
| 17 | `chrono` | timer start / stop / wait (not used in the script) |
| 18 | `choix` | choice (section 7) |
| 19 | `carte` | map menu (section 8) |
| 1a | `effet` | snow, rain, or wait until no effect of a type remains |
| 1b | `perso` | show or remove a character (section 10); takes a checkpoint |
| 1c | `fenetre_texte` | set the text window state (the script only hides it) |
| 1d | `panoramique` | pan the background over a duration (blocking) |
| 1e | animated background | alternate the two halves of a double-size background every *n* ms |
| 1f | `video` | play a movie; optionally a click stops it |
| 20 | `puce` | show or hide a "chip", a small animated sprite |

Opcodes 03, 0e, 0f, 14 and 17 never occur in PRIME GIRL's script; their
operand layout is known from the handlers only.

## 5. Text window and pages

All values *read* in FUN_00401450, FUN_004031e0, FUN_00411670 and
FUN_00402b90, and *seen* in our engine.

- **Geometry.** The text window is the strip (0, 380, 640, 100). The first
  line starts at (102, 385); line spacing is 23 px; usable height 92 px, so
  **four lines per page**. The first line of a page is normally the
  speaker's name in brackets `【…】`, an ordinary line with no special
  treatment; following lines start 23 px further right, at x = 125.
- **Font.** Dialogue is drawn with GDI in a 22-pixel font (`CreateFontA`
  with height -22, `SHIFTJIS_CHARSET`), weight 900 when the BOLD option is
  on (the default) and 400 otherwise, "MS Gothic" by default and
  selectable in OPTION. A separate 16-pixel font is used for the
  interface. A black shadow at (+1, +1) is drawn if the option is on.
- **No automatic wrapping.** The cursor advances by each character's width
  and is never compared with a margin; only a `0x00` byte starts a new line.
  The Japanese lines of the script end at most at x = 587 (21 full-width
  characters from x = 125); the LOG and SKIP buttons are drawn over the
  text from x = 608.
- **Speed.** A double-byte character waits *delay* × 16 ms (delay = 1 by
  default) and advances 20 to 22 px. A **single-byte** character (ASCII,
  half-width kana) advances by its measured width with **no delay**.
- **Pages.** A page ends, and the next text clears it, after a click wait,
  after a choice, after a **voice that waits for its end**, or when four
  lines are full. A full page is cleared at the next character without
  waiting for a click. Clearing fills the text layer with the colour key
  `0xff00ff` and takes a checkpoint.
- **Window drawing.** Each frame the window rectangle is restored from the
  scene, darkened by half, the text layer is laid on top with the magenta
  key, then the interface sheet (image 9 of the archive) supplies the
  calendar tile of the current day, the time-of-day tile, and the LOG and
  SKIP buttons.
- **History.** A line is added to the LOG only on the double-byte path: a
  line made only of single-byte characters is never logged. The original
  LOG shows a short window of recent lines.

These details matter for a translation: with the original executable, an
English line would appear instantly, would not wrap, would not be logged,
and (next section) would not be clickable as a keyword.

## 6. Keywords

`<` switches the text colour to `0xffff00` and opens a keyword rectangle;
`>` restores white (`0xffffff`). These are Windows **COLORREF** values
(`0x00BBGGRR`), so the keywords are **cyan**, not yellow. In a choice, the
hovered keyword is redrawn in `0xff`, red; the shadow turns red too.

The k-th keyword's rectangle is stored in the k-th element of the next
choice. Its right edge is updated only by double-byte characters, so a
keyword made only of ASCII would get a wrong, near-empty clickable area
(*inferred* from the code, never tested on the original).

## 7. Choices

A `choix` (opcode 0x18) has a type, an optional time limit with a target
label, and *n* elements. Element kinds (*read*; the script uses only kinds
0 (1 437 elements) and 3 (19); kind 4 is built by the executable itself,
for the title modes):

| Kind | Element |
|---|---|
| 0 | **a keyword of the message just shown**: no text or rectangle in the command |
| 1, 2 | text drawn at (x, y) |
| 3 | a cell of an image "part" (an interface sheet), at (x, y), with a row number |
| 4 | a rectangle (x, y, w, h) |

Coordinates can be special values: `0x100000` centred; `0x40000`,
`0x80000`, `0x200000` "as the previous element" or "current position".

**Keyword choices** are the game's signature mechanic: the player answers
by clicking one of the cyan words in the last line of dialogue. The script
has 643 of them (1 437 keywords in all); in every case the number of
elements equals the number of keywords written since the last wait or
choice (*checked*). Menus that look like lists of sentences are also
keyword choices: each option is a whole line between `<` and `>`.

Choice types 1 to 3 hide the text window while the choice is shown;
types 0 and 4 do not. The script uses type 0 (the 643 keyword choices)
and type 3 (5 choices of the title menu) only. When a time limit is set and expires, the engine jumps to
the timeout label (marked as read).

**What a click does depends on `r[0]`** (FUN_00403770, table `0x4038a4`):

| `r[0]` | Effect of clicking element with target *t* |
|---|---|
| 0 | jump to label *t*, marked read (normal play) |
| 1 | **`r[5] = t + 1`, no jump**: the map |
| 2, 5 | gallery or music-room action *t* |
| 3 | scene replay: start scene *t*, or a normal jump inside a scene being replayed |
| 4 | nothing (the choice stays) |

Every end of choice marks the page as full, so the next line of text opens
a fresh page.

## 8. Calendar and map

The story runs on a calendar: `g[0]` is the day (0 = the first day of the
calendar) and `g[2]` the time slot. The text window shows a calendar tile
cut from the interface sheet: source ((`g[0]` mod 6) × 102,
(`g[0]` / 6) × 56 + 81), size 102 × 56, drawn at (0, 380); and a time-slot
tile ((`g[2]` − 1) mod 6 × 102, ((`g[2]` − 1) / 6) × 44 + 361), 102 × 44,
at (0, 436) (*read*, *seen*). The main loop of the script dispatches on
`g[0]`; for some days there are two entries selected by `g[3]`, one per
story route (*checked*).

The **map** is where the player picks where to go. The `carte` command
(opcode 0x19) gives only a map number and an image part. The list of maps,
and which of the 12 places each map offers, is **not in the script but in
the executable**: a table at `0x438190` of records of 13 integers (map id,
then 12 flags "place offered"), ended by id -1, and the coordinates of the
12 places at `0x438608` (21 maps in version 1.01, *read*). The command
builds a type-3 choice on the fly, one element per offered place, using
the map part image with the time-of-day variant added, and runs it through
the ordinary choice handler. The script sets `r[0]` = 1 around the
command, so the click stores **place + 1 in `r[5]`** without jumping; the
script then tests `r[5]` (*read*, and *checked*: the 39 `carte` commands
are always surrounded by `r[0]` = 1 and followed by tests of `r[5]` for
values 1 to 12).

## 9. Backgrounds

`fond` (opcode 0x13) takes five values: an image (a value marked image) or
an RGB colour, a duration in ms, a transition, and x, y. The test is "the
value has a non-zero tag", not strictly "marked image" (*read*).

- **Time-of-day variants.** The header defines two ranges of background
  images that exist in three versions (day, evening, night) stored side by
  side. A background in either range is replaced by image + 1 when
  `g[2]` = 5, image + 2 when 6 ≤ `g[2]` ≤ 8 (FUN_00412b20, FUN_00411920).
  The first range also tints the characters (section 10).
- **Transitions.** Duration < 1: immediate copy. Effect 0: cross-fade.
  **Effect 1: nothing is displayed** (the image is only loaded). Effects
  2–5: strip wipes in four directions. Effects 6–9: sliding wipes. Above 9:
  nothing. Negative: drawn at random from 0–9. All 1 746 `fond` commands of
  PRIME GIRL use effect 0, so the wipes are never seen.
- **Speed.** Effect durations are scaled by *speed* / 3 (FUN_0040d950),
  where *speed* is the effect-speed setting (1 by default) only if the
  flag set by opcode 0x0a is on and instant text is off, otherwise 1
  (FUN_00413060). So by default a "2000 ms" fade lasts 666 ms.
- **Side effects.** Every background change **removes all characters**
  (virtual call at `0x413814`), removes an animated background, takes a
  checkpoint, stores the image number in `r[1]` and marks the image as seen
  in the gallery array if it belongs to the gallery range, even when the
  image could not be loaded (FUN_00412e70).
- **Pan** (opcode 0x1d, blocking): moves the source rectangle of the
  background from (x1, y1) to (x2, y2) over a duration; the end point
  becomes the background position (linear interpolation *inferred*).
- **Animated background** (opcode 0x1e, non-blocking): a background twice
  as wide (or twice as tall) as the screen shows its two halves alternately
  every *n* ms (60 ms in all 17 uses); removed by the next `fond`.

## 10. Characters

`perso` (opcode 0x1b) has eight small fields: *a* (transition or removal),
*b* (character number), the **sprite** (rank of the body image in the
archive; -1 = no body, face only, used when the face is drawn over an
event picture), the **sheet** (rank of the eyes-and-mouths sheet), the
**face** column, and *f*, *g*, *h* (*read*; an early version of our notes
swapped sprite and sheet, the review corrected it).

- **Slots.** Three slots of `0x84` bytes, found by character number.
- **Placement.** Body at x = (640 − w) / 2 when *h* = 0, x = 0 when *h* = 1,
  x = 640 − w when *h* = 2; y = 480 − height. Without body, (0, 0).
- **Faces.** The sheet's descriptor comes from the header's animation table
  (`sheet − first sheet image`): colour key, eyes rectangle, mouth
  rectangle. Eyes are drawn at body + (ex, ey) from source column
  `ew × face`; mouth at body + (mx, my) from source column `mw × face`, row
  `eh × 3 + frame × mh`. *f* shifts the eye row and *g* the mouth row
  (1 or 6: +2 heights, 3 or 7: +1).
- **Transitions** (*a*): 0, 3, 4 immediate; 1, 5 fade (3000 ms nominal);
  2, 6 strip wipes (never used); *a* ≥ 4 removes the character.
- **Blinking** only when *f* = 0 (FUN_00414e70): each frame, once the
  timer is due, a 1-in-50 draw starts 1 or 2 blinks, frames {0, 1, 2, 1}
  every 32 to 96 ms, then a 3-second pause.
- **Lip sync** only when *g* = 4 (FUN_00415050), for the character whose
  number matches the last voice's speaker field. The engine reads the
  **current sample** under the play cursor of the voice buffer: beyond
  ±`0x90` the mouth moves (frames {0, 1, 2, 1} or {0, 1, 0, 1} chosen at
  random, one every 96 ms); it closes after 3 frames of silence, or at
  once when the voice ends. This is an amplitude gate, not phoneme sync.
- **Tint.** In the evening and at night, if the last background was in the
  first variant range, sprites are blended 32/128 towards `0x0066cc`
  (COLORREF, an orange) in the evening or black at night; the sheet's
  colour key is spared.
- **Body fade**: `a' = a >> 1` (128 if that gives 127),
  `(s·a' + d·(128 − a')) >> 7`.

## 11. Effects

An effect manager owns two lists of slots (FUN_0040c840): list 0 (104
slots) for **blocking** effects, during which the script does not advance,
and list 1 (128 slots) for non-blocking ones drawn over the scene. Each
slot has a type; the update function of each type is in a table at
`0x8551ac`. Time is the cumulated game time in ms; **a frame lasts at
least 16 ms**. Progress is linear: `(T − start) × amplitude / duration`,
ending at start + duration − 16.

| Effect | Command | Behaviour (*read*) |
|---|---|---|
| fade | `fond`, `perso` | per-pixel blend `d += ((s − d) × alpha) >> 7`, alpha ≤ 128 |
| shake | 0x15 | blocking; the scene is copied, then each frame drawn at an offset of decreasing amplitude *c* over *b* × speed / 3 ms; *a* = -1 random x and y, 0 vertical, 1 horizontal with alternating sign; the script uses (-1, 1000, 32) six times |
| snow | 0x1a k = 0x17 | a generator emits a flake every {0, 100, 400}[b] ms, optionally pre-filling {118, 44, 12}[b] flakes over the screen; flakes come from image 15 (three sizes), live 5 to 14 s (not scaled by speed), sway along a sine of random phase step and change speed at random |
| rain | 0x1a k = 0x18 | *a* streaks per frame at random positions, random alpha; *a* < 1 stops it; used once |
| wait for effects | 0x1a k = 0x13 | blocks until no slot of type *a* remains in either list |
| pan | 0x1d | see section 9 |
| animated background | 0x1e | see section 9 |

Because snow, rain and shake draw random numbers **every frame**, their
look depends on the 16 ms frame: a rewrite on a 120 Hz screen must step
them in 16 ms ticks or they run twice as fast.

The state of the one "durable" effect (animated background, snow or rain)
and its argument are kept in two fields so that a save can restore them.

## 12. Sound

### Music

MIDI through **DirectMusic 8** with Microsoft's software synthesizer and
its General MIDI / GS bank (`gm.dls`), standard "stereo + reverb" audio
path, 64 channels; no `midiOut`, no MCI (*read*). The header lists the
MIDI file names; the command gives a rank in that list.

- Play once or looped (`SetRepeats(DMUS_SEG_REPEAT_INFINITE)`). Asking for
  the piece **already playing does nothing** (no restart).
- Volume (FUN_004088c0): attenuation in hundredths of dB =
  `((master × v) / 100 − 100) × 25`, silence for v = 0. Music starts at
  **70** (−7.5 dB); voices and effects at 100 (0 dB).
- Fade-out (state 3, the script waits; FUN_004084c0): each frame the
  music setting (the 0–100 value above) is lowered by the frame duration
  in ms, and the attenuation is recomputed with the formula above, so
  × 25: 4 dB per 16 ms frame. The fade goes on until `SetVolume` refuses
  the value or the setting is no longer above −3501. Since DirectX accepts
  only −9600..0 hundredths of dB, starting from 70 the fade stops after
  about 23 frames, roughly 370 ms (*read*; the refusal itself is DirectX
  documentation, not observed).
- All 16 cited files are format 1, 480 ticks per quarter note. The game
  folder has a 17th MIDI file that the script never names.

### Voices and sound effects

Voices are MP3 (decoded through ACM), effects are 22 050 Hz mono WAV
(16-bit, except two 8-bit sounds), both played with DirectSound. A voice can make the script wait for its
end; a click during an ordinary click-wait stops the voice. Effects with
mode 3 loop (`Play(0, 0, DSBPLAY_LOOPING)`). The voice command's last field
is the speaker number, which matches the bracketed names without exception
(*checked*). The protagonist has no voice.

## 13. Movies

DirectShow (`RenderFile`): the video window becomes a child of the game
window and is sized to the whole client area, so the 320 × 240 movie is
**stretched to 640 × 480**. The movie ends at its end or, if the command
allows it, at a left or right click. **Music is not stopped.** Both files
are MPEG-1 system streams: video 320 × 240 at 30 frames per second
(4 Mb/s), audio MPEG-1 layer II 44.1 kHz stereo 192 kb/s (*read*; stream
parameters measured on the files).

## 14. Chips

A "chip" (opcode 0x20) is a small looping sprite drawn over the screen
(not the scene): image, position, frame sequence, total duration (0 =
endless) and interval. Sequences are fixed in the executable: (0, 1, 2),
(0, 1, 2, 1), (0), (1), (2), each looping. The first frame shown is the
**second** of the sequence, because the sequence advances before the first
draw (FUN_0040d680, *read*). Chips, snow and rain never cover the text
window, which is redrawn last from the scene.

## 15. System menus

The menus are drawn with interface sheets from the archive, positioned by
tables of 14 integers per widget inside the executable (two integers, 1
and -1, then id, source x/y, destination x/y, width, height, states); a hovered button uses the source
shifted by one width (red variant), a disabled one by two widths (*read*;
*seen* in our engine, which draws them the same way).

- **Menu bar**: a fake title bar at the top of the screen, 38 px high,
  that appears when the mouse rests there. Buttons: LOAD, SAVE, OPTION,
  VOLUME, GAME INFO, TITLE, minimise, full screen, close. LOAD is active
  from the title; SAVE and TITLE are switched on and off by the script
  (opcode 0x09). **TITLE returns to the title without confirmation**;
  closing the game asks for confirmation.
- **LOAD / SAVE**: 16 slots. A slot label is built from a printf template
  in the executable, `%s%s  %4d/%2d/%2d  %2d:%.2d:%.2d`: the in-game day
  and time slot (two string tables in the executable), then the real date
  and time. Confirmations (load, overwrite an occupied slot, quit) are
  Windows `MessageBox` dialogs whose text is composed with `wsprintf`.
- **OPTION**: text speed (three steps), effect speed (three steps), BOLD,
  shadow, screen mode (window or full screen), font name (any installed
  font, filtered by a test we did not fully read).
- **VOLUME**: four sliders (Total, MIDI, Voice, SE) with mute buttons.
- **GAME INFO**: endings seen (13 flags `s[5..17]`), completion rank, six
  character gauges drawn from `g[5..10]` (shown as "?" while the matching
  `g[11..16]` is 0; *inferred*: affection and "met"), current day circled
  on a calendar.
- **LOG** and **SKIP**: two buttons on the right of the text window. SKIP
  runs until the next choice and stops at unread text (section 4.3). We
  found no "skip everything" key in the original; the Ctrl key of our
  rewrite is an addition.
- **Right click**: hides the text window; a click shows it again. It also
  cancels a menu.

## 16. The original save file

`P_GIRL.sav`, 0x8000 bytes, rewritten whole at every save: a system part
of 0x2800 bytes (settings, font name, volumes, `s[]`, gallery and scene
flags, one byte per label read) followed by **16 slots of 0x580 bytes**
(date, `g[]`, checkpoint offset, registers, return offsets, display state,
three character records). The layout is in
[file-formats.md](file-formats.md#6-the-original-save-file-p_girlsav).
It was **read in the code only**: the game never ran, so no real `.sav`
file was ever examined, and our engine neither reads nor writes it.

## 17. Global data and the completion rank

The `s[]` variables, the "image seen" array of the gallery (one byte per
gallery image), the "scene seen" array (one byte per replayable scene) and
the "label read" array survive across games. Each time `reinit_partie`
runs, it computes (FUN_004038c0, FUN_00405390):

- `s[2]` = percentage of gallery images seen (1 as soon as one is seen);
- `s[3]` = percentage of scenes seen;
- `s[1]` = **completion rank** 0 to 5: 5 if 100% of the gallery images
  are seen **and** the 13 ending flags `s[5..17]` are set; otherwise 4, 3,
  2, 1 from 91, 71, 51, 25% of the images.

The title script reads `s[1]` to add its entries: the gallery, scene
replay and music room, and two bonus scenarios unlocked at ranks 4 and 5
(*checked* in the script and the executable, not seen in the original).
Note that the rank is computed only by this command: a rewrite that
forgets it never unlocks the bonus scenarios.

## 18. Title modes

Entered by `appel_sys 1` with `r[0]` = 2, 3 or 5 (FUN_004021f0). The
title script disables SAVE and LOAD and enables TITLE before the call.
Entering a mode clears effects, choice elements, characters and the text
window and resets the durable state, but **does not stop the music**.

- **Pages of thumbnails** (gallery: one per gallery image; scene replay:
  one per replayable scene): 25 per page, 5 × 5, each 80 × 60 at
  (36 + 88c, 36 + 68l). A thumbnail not yet seen is a "not seen" square
  from the interface sheet; a seen one is a 160 × 60 BMP from the archive,
  left half normal, right half hovered. NEXT, PREV, RETURN buttons and a
  page number image complete the page; everything becomes a type-4 choice.
  The page is drawn **one thumbnail per frame** by a blocking effect. There
  is no completion percentage on these screens (it is in GAME INFO).
- **Gallery picture**: shown full screen; a picture wider or taller than
  the screen scrolls by 4 px per frame on its own, or towards the mouse
  when it is within 80 px of an edge; any click returns to the page.
  Double-size animated backgrounds are excluded from scrolling.
- **Scene replay**: each replayable scene has an entry in the header's
  "table64" (a list of byte offsets into the code). Each entry points at a
  test `sauf_si (r[0] == 3)` followed by the state the scene needs (day,
  time slot, music); the scene ends with the same test then `fin_rejeu 0`,
  `fin_rejeu 1`, `retour`. Starting a scene sets the pointer and nothing
  else: registers and stack are untouched, so the stack still holds the
  title's return address. The `g` variables are those set by the title's
  `reinit_partie`, plus whatever earlier replays in the same visit of the
  list changed (*read*; the review checked the consequences on the 53
  scenes).
- **Music room**: 16 buttons in two columns, STOP and RETURN. The song
  titles are **images** on an interface sheet, not text. Clicking a title
  restarts that piece from the beginning even if it is already playing.
  Nothing shows which piece is playing.
- **Leaving** (TITLE, RETURN, right click on a list, `fin_rejeu 1`): from a
  picture or a scene, back to the list (at the same page); from a list,
  back to the title entry point (start of code + header field `0x74`),
  `r[0]` = 0, LOAD enabled, TITLE disabled.
- **Bonus scenarios** at ranks 4 and 5 are ordinary script calls from the
  title that return to the title.

## 19. Randomness

The engine uses the Microsoft C runtime `rand()` (FUN_0042aa6e) seeded with
`srand(hour + minute + second)`. Random draws feed only visual things:
blinking, snow, rain, shake, a random background transition, and the
values written when marking labels and gallery images (only "non-zero"
matters). No script command stores a random number in a variable, so
**randomness never decides a branch** (*read*).

## 20. Quirks and oddities

Things that surprised us, and that a reimplementation has to know.

- **Byte-inverted script** with text in clear Shift-JIS once inverted back;
  commands and text interleaved with no length prefix: you can only find
  where a command ends by knowing every opcode's layout.
- **Inverted condition**: `sauf_si` jumps when the condition is *false*;
  modes other than 0, 5 and 6 never jump.
- **A code offset hidden in the header** (field `0x74`, the title entry),
  next to 25 counters. Change the text before it and the title return
  breaks.
- **No bounds check on opcodes**, **a stack that overflows before it
  complains**, **division by zero unguarded**.
- **A fake `exit` line** after the final `return`.
- **Unconditional side effects of `fond`**: every background change
  removes the characters and marks the gallery, even during a replayed
  scene and even when the image is missing.
- **Effect 1 shows nothing.**
- **Default speeds run effects at one third** of their nominal duration.
- **One-byte characters are second-class**: no typing delay, not logged,
  keyword rectangle not extended. Nothing in the engine suggests it was
  designed with Latin text in mind.
- **Keywords are cyan**: the value `0xffff00` is a COLORREF, which Windows
  reads as cyan. Whether the authors meant yellow (an RGB value written as
  a COLORREF) or wanted cyan, the code cannot tell.
- **A full page clears without a click**; nothing wraps.
- **The map lives in the executable**, not in the script; the click on a
  place stores a number in a register instead of jumping.
- **The completion rank is computed only by `reinit_partie`.**
- **Saves record the last checkpoint**, not the current line, and use byte
  offsets: any change in text length before a save point breaks old saves.
- **Replaying scenes can overflow the stack**: a scene left in the middle
  of a subroutine (by TITLE) leaves its return address on the stack; after
  enough such exits in one visit of the list, the next call fails
  (*read*; not reproduced on the original).
- **The music fade-out ends early** because DirectX refuses volumes below
  −9600 hundredths of dB, about 370 ms after it starts.
- **Same music twice does nothing**, while the music room always restarts
  the piece.
- **Movies are stretched and do not stop the music.**
- **Lip sync is an amplitude gate** on the current voice sample.
- **Right-clicking while a thumbnail page is still being drawn returns to
  the title.**
- **Dead content**: a few lines of text are never reachable (the text of
  the title screen's system voices, stored after a `return`, and a cut
  scene), and one voice has no text.

## 21. What we do not know

- How the original actually looks and sounds: no comparison was ever made.
- Exact single-byte advance of MS Gothic 22 px in simulated bold (11 or
  12 px; MS Gothic is not available to us).
- The meaning of header fields `0x3c`, `0x40`, `0x44` and `0x48` (no read
  found), part of the `perso` fields *a*, *f*, *g*, *h*, the exact role of
  `saut_lu` (0x0b) and of `$x` in text.
- The floating-point details of the wipe transitions (never used by the
  script).
- Which volume channel applies to movie sound.
- The exact font-list filter in OPTION.
- The detail of a save slot beyond what is listed, and how the original
  rebuilds the screen after loading.
- Version 1.00 of the executable.
