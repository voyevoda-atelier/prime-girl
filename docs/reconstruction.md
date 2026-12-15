# How the engine was rebuilt

This page tells how we went from an unknown 2001 executable to a Rust
engine that plays PRIME GIRL on macOS and Android, and how we convinced
ourselves that it behaves like the original without ever running the
original. What the original does is in
[original-engine.md](original-engine.md); the formats are in
[file-formats.md](file-formats.md); the reasons behind each choice are in
[decisions.md](decisions.md).

The whole port, from the first look at the files to an APK installed on a
phone, took about two days of work (13 and 14 December 2026). An AI
assistant did the investigation and wrote the code under the author's
direction (see [how the work was done](README.md#how-the-work-was-done)).

## 1. Reverse engineering

### 1.1 Identifying the files

Nothing was known: no tool on the usual lists (GARbro and the like) reads
this engine. A first pass with a hex viewer and a short Python script was
enough for the data files:

- the three archives start with a table of increasing `u32` whose first
  value divided by 4 gives the entry count and whose last value is the
  file size; the entries start with PNG, BMP, RIFF or MP3 signatures;
- `p_girl.scr` looked random, but inverting every byte revealed Shift-JIS
  text in clear, interleaved with binary data;
- the MIDI files and the two MPEG-1 movies are standard.

So: no compression, no encryption, and everything hard was in the script's
binary parts.

### 1.2 Decompiling the executable

The executable is a 278 KB PE32 file built with MSVC, not packed. We
decompiled it with **Ghidra 12.2 in headless mode** (no user interface):

- `ghidra/scripts/DecompAll.java` decompiles every function of the
  program into one C file, which we then read and searched as text;
- `ghidra/scripts/DecompAt.java` creates a function at each given address
  (where auto-analysis had missed one) and decompiles it.

The decompiled output is a derived work of the game's executable: it stays
out of the repository.

Ghidra was a guide, not the source of truth. Three traps made us read the
assembly instead:

- **Lost `this`.** The script commands are called through a table of
  33 C++ member-function pointers; Ghidra loses the `ECX` register on
  those calls and mis-decompiles some handlers (the background command
  shows "unaffected" registers). Their assembly is short and was read
  directly.
- **Virtual-call relays.** The interesting virtual functions (text,
  voice, sound, music, map, end of replay) go through a vtable of small
  relays that adjust `this` and jump; each relay has to be followed to the
  real code.
- **Virtual bases.** The program uses MSVC virtual inheritance: the same
  offset (`+0x50`) means "cumulated game time" in one object and
  "duration of the last frame" in another, depending on the virtual base
  table. We followed the vbtable in the assembly before trusting any
  field name.

We started from the script loader, then the interpreter loop and the command table it indexes, then each of
the 33 handlers, then the functions they call (text, effects, sound,
menus). Every function we relied on is named by its address in the
documents, so the reading can be checked.

### 1.3 Reading the script

As soon as the command sizes were known, we wrote a disassembler,
`outils/pg_script.py`:

- `desassembler` writes a readable listing: labels, named commands with
  decoded operands, text;
- `verifier` proves the decoding is complete: every one of the
  1 016 842 bytes is explained (header plus 36 166 commands and 30 394 text
  lines, no skipped byte, no undecodable element), reassembling the
  decoded elements gives the **identical file**, all 7 531 labels and the
  53 table64 entries land on element starts, all 7 145 jump targets are
  valid labels, and every voice, sound, image, MIDI and movie number is
  within the counts of the player's archives and header lists.

A disassembler that only round-trips would prove nothing (it copies bytes
back). What gives these checks their weight is that an error in any
command size shifts everything after it: labels then fall inside elements
and bytes go unexplained. The independent review measured this: it
corrupted the length of each of the 28 opcodes present by −1, +1, +2 and
+4 bytes, and **all 112 corruptions were detected**.

The script itself then answered questions the code could not: for example,
that every keyword choice has exactly as many elements as keywords in the
preceding text (643 out of 643), that the voice command's last field
always matches the speaker's bracketed name, or that MP3 durations
correlate with the length of the text at the same rank (0.855), which
confirmed that voice numbers are archive ranks.

### 1.4 A second, independent reading

Each important conclusion was checked by an independent reviewer (a
separate AI agent, on a different model, which did not see our reasoning).
For the format, the reviewer disassembled the executable again with
`objdump`, read the handlers function by function and **wrote a second
decoder from that reading alone**. Both decoders cut the script into
exactly the same elements. The review also found a real error in our
notes (the sprite and the face sheet of the character command were
swapped) and several imprecisions; all are corrected in the documents.
Section 3.6 lists what each review found.

## 2. The Rust engine

### 2.1 Overview

`moteur/` is a Cargo crate (library `prime_girl` plus a launcher binary)
of about 11 700 lines in `src/`, plus integration tests. It depends on SDL3 (window, rendering, audio,
input) through `sdl3-sys`, and on pure-Rust crates: `png`, `symphonia`
(MP3 and MPEG audio layer II), `plmpeg` (MPEG-1 video), `rustysynth` (MIDI
synthesis from a SoundFont), `ab_glyph` (TrueType rendering) and
`encoding_rs` (Shift-JIS). None of them has C code to cross-compile.

| Module | Role |
|---|---|
| `script.rs` | script loader and decoder: header, values, elements, commands |
| `archive.rs` | the three archives |
| `exe.rs` | PE reader, version recognition, map table and strings of `P_GIRL.EXE` |
| `jeu.rs` | the core: interpreter, scene, text, characters, choices, voices and sounds |
| `effets.rs` | the effect manager: shake, snow, rain, animated background, chips, the C runtime `rand()` |
| `image.rs` | 32-bit surfaces and the original's copy and blend routines |
| `police.rs`, `mise_en_page.rs` | fonts (Japanese, Arimo, fixed cell, simulated bold) and word wrapping |
| `son.rs`, `musique.rs`, `video.rs` | WAV/MP3 decoding, MIDI through `rustysynth`, MPEG-1 demultiplexer and decoder |
| `systeme.rs` | system menus, save slots, global data, confirmations, LOG |
| `reprise.rs` | checkpoints and anchors (language-independent positions), save reading |
| `chaines.rs` | executable strings and the translation table |
| `modes.rs` | gallery, scene replay, music room |
| `parcours.rs` | exploratory runs and save/reload comparison (testing) |
| `plateforme.rs` | touch gestures, background handling, SDL hints (window builds only) |
| `main.rs` | launcher: options, headless modes, the SDL window loop |

Source comments cite, for each function, the original function it
reproduces (`FUN_…` address), so the code and the reading can be compared
function by function.

### 2.2 The frame

The window loop (`main.rs`) runs at the display's refresh with vsync. Each
frame it converts SDL events into an input structure (clicks, wheel, keys,
"skip held") and calls `Jeu::image(now, input, audio)`, which does what
the original's frame function does:

1. advance blocking effects; if one is running, the script waits;
2. otherwise animate eyes and mouths, then, by state, run the script,
   wait for a click or a delay, wait for a sound, fade the music out;
3. compose the screen: scene, non-blocking effects, chip, text window,
   then the system menu or title-mode layer if one is open.

Game time is a millisecond clock that the platform can pause (menus,
background). Effects that draw random numbers per frame are advanced in
16 ms ticks, the original's minimum frame, whatever the screen's refresh
rate.

The interpreter works on the decoded element list rather than on raw
bytes: the pointer is an element index, and byte offsets are computed only
when the original's arithmetic needs them (labels, table64, field `0x74`,
saves). Running a command either returns control to the frame (wait,
choice, blocking effect) or continues with the next element.

### 2.3 Rendering

Everything is drawn in software into 640 × 480 surfaces of `u32` pixels
(`0xAARRGGBB`, the same byte order as the original's 32-bit DIBs), with
the original's operations reproduced one by one: colour-keyed copy (key
from a COLORREF, from pixel (0, 0), or none), alpha blend in 1/128 steps,
the fade and darkening formulas, the tint of sprites. Colours given by the
script or the executable are Windows COLORREF values and are converted.
The final image is uploaded to one streaming SDL texture and scaled to the
window with letterboxing (`SDL_LOGICAL_PRESENTATION_LETTERBOX`).

### 2.4 Text

Japanese text is drawn with a Japanese system font (or one given with
`--police`) at 22 px, with the original's advance rules. For a translated
script, Latin characters use **Arimo** (embedded in the binary) either
proportionally with word wrapping at 587 px (`mise_en_page.rs`: greedy,
breaks only at spaces outside `<…>`, `<` and `>` take no width) or in a
fixed 11-pixel cell like MS Gothic's half-width characters. Keyword
rectangles grow with every character, so Latin keywords are clickable.
Letters always sit on MS Gothic's baseline, whatever Japanese font the
system provides, so that they line up with those rectangles; a hovered
keyword is recoloured letter by letter
([decisions.md](decisions.md#d21-fonts-on-android)).
`--mesurer-texte` lays out the whole script without playing it and reports
lines beyond the margin and pages over four lines.

### 2.5 Sound

The engine talks to sound through an `Audio` trait: play a decoded PCM on
a channel (voice, effect, movie), stop, ask whether it is still playing,
read the voice level at the play cursor (for lip sync), and play, stop or
set the volume of the MIDI music. The SDL implementation opens one audio
stream per channel (44.1 kHz stereo 16-bit) and a music stream whose
callback renders `rustysynth`. A headless implementation treats sounds as
finished at once, which lets the script run without audio.

A trap worth knowing: an SDL audio stream that is not flushed
(`SDL_FlushAudioStream`) after the last data keeps its tail buffered, so
a voice never "ends" and a script waiting for it hangs.

### 2.6 Saves, menus and modes

`systeme.rs` draws the menus with the game's interface sheets at the
positions read in the executable, and handles slots and global data in
the text format of [file-formats.md](file-formats.md#7-save-files-of-the-rewritten-engine).
A checkpoint (`reprise.rs`) is taken by the same three events as in the
original (background change, character command, new page); for a
background change it is taken after the characters are removed, because
our checkpoint also records the characters, which the original's does
not; a save writes the last checkpoint as anchors. `modes.rs` implements
the three title modes as the original builds them: generated choices of
type 4, one thumbnail drawn per frame by a blocking effect, and the exit
paths of the original's virtual function 0.

## 3. Proof strategy

The original was never run, so "it looks right" proves little. We relied
on checks that do not need the original.

### 3.1 Two decoders

`tests/contre_python.rs` runs the Python prototype through
`outils/pg_canon.py` (one canonical line per element) and compares it with
the Rust decoder's output on the player's script: **66 560 elements
identical** on the Japanese script, and the same on the two English
scripts of the patch (60 076 elements for the free-text one, 68 028 for
the pre-wrapped one; same 36 166 commands). The test reads the game folder from the environment
variable `PG_JEU`; without it, tests that need game files are skipped.

### 3.2 Unit and semantic tests

About fifty tests (48 at the time of writing): CRT `rand()` sequence,
effect progressions, chip sequences, word wrapping, anchors, music fade
blocking the script, snow and the wait for the last flakes, ASCII keywords,
calls and returns, the completion rank, the title modes (thumbnails by
images seen, scrolling of a large picture, music room, the 53 scenes
replayed, bonus scenarios), save files cut at every byte, damaged and
older global files.

### 3.3 Exploratory runs

`--parcours SEED --images N` plays the game alone, without window or sound,
for N frames: text and effects are instant, clicks are simulated, and at
each choice the policy takes the option **taken least often so far at
that place**, ties broken by a seeded generator. Every new playthrough
therefore differs from the previous ones, and neglected options end up
being tried. The run measures coverage on the decoded script: commands,
text lines, labels, choice options, maps and places, scenes, and endings
(recognised by the shape of their dispatch).

The first version clicked the first option every time: the review measured
that 3 million frames covered only 23% of the commands, saturating after
40 000. With the "least taken" policy, three seeds of 4 million frames
each reach about 96% of the commands each, 97% of the elements together,
**all 39 map commands and every place they offer, and 13 endings out of
13**.
What remains is two blocks that nothing references, and branches that
need combinations of affection variables the draw did not gather.

The runs also measure the engine's own omissions: until `reinit_partie`
computed the completion rank, a whole bonus scenario could not be
reached. The same runs on the English script give the same coverage and
the same 13 endings.

### 3.4 Reloading must equal the continuous game

The strongest check concerns saves. Comparing a reloaded state with the
state that was written proves only that the file is faithful, not that
the right state was written. So `--sauver-charger N` runs two machines:

1. machine C plays and records each decision by command rank;
2. at random moments (one in three waits for a choice, one in three for a
   checkpoint set by a background change), C saves to a slot;
3. machine R loads that slot, possibly with another script
   (`--recharger-avec`, for example English after Japanese), and replays
   C's decisions;
4. the states, expressed as anchors, are compared after every decision
   and at every following checkpoint.

This found a real bug that the snapshot test could not see: the
background command took its checkpoint before removing the characters, so
a reloaded game showed characters the continuous game had removed (16
differences in 89 trials on the old code). After the fix: **12 runs of
4 million frames** (seeds 1, 2, 4; Japanese and English; reloaded in the
same and in the other language), about 1 240 saves per run, 2 456 to
2 490 decisions and 21 600 to 46 600 checkpoints compared each: **0
differences**, and 13 endings out of 13 for each language.

One subtlety had to be handled: in passages with instant text (the
epilogues), page breaks depend on how much text has accumulated, which a
save does not store; the original rebuilds the screen from the checkpoint.
So after a reload the next page breaks may fall elsewhere while
characters, variables and background stay the same. Only checkpoints that
follow a background or character command are compared in that case.

### 3.5 Scene replay against the list of units

The translation tool computes, by reading the script, which text units
each replayable scene can display (2 113). A test replays all 53 scenes
under 16 choice policies, in one visit of the list and each from a fresh
entry of the title: **2 111 of the 2 113 units are displayed, none
outside the list**. The two missing units need variable values that
neither the title entry nor any replayed scene sets.

### 3.6 Independent reviews

Six reviews, each by a separate AI pass that redid the analysis instead
of reading ours. What they found:

| Review | Main findings |
|---|---|
| Script format | format confirmed by a second decoder; character command fields swapped in our notes; stack depth 10, not 11; a third caller of the checkpoint (new page) |
| Text extraction | a voice that waits ends a page (our page rule was wrong); line width rule; header field `0x74` is a code offset and must be recomputed; 37 never-displayed units |
| Engine v1 | four errors: choices ignored `r[0]` (so the map could not work), the page was not cleared after a choice, `reinit_partie` did not reset `r[0]`, the map command was unhandled; two default speeds guessed instead of read; exploratory run covering only 23% |
| Media and Latin text | positions must be anchors, not byte offsets; Latin text needs a delay and logging; no checkpoint on a continuation page; the 11-px cell is a choice, not a measurement |
| Menus and saves | characters reappearing after a reload (found by comparing with the continuous game); truncated slots accepted; no flush before rename; no backup of global data; LOG not cleared; clock running under menus |
| Title modes and images | changing font during a replayed scene left the script; stack leak in replay (original behaviour, made likely by the Back key); build paths in the APK; images to settle before publication |

Every finding was either fixed, with a test that fails on the old code
where possible, or recorded as a decision.

### 3.7 What is not verified

- **Anything against the original**: it has never been run.
- **Sound by ear**: the author listened to rendered excerpts of the MIDI
  music with the chosen SoundFont; in the engine,
  music, voices, effects and movie sound were measured playing on a Mac's
  speakers, not judged by ear in detail. The Android emulator has no sound
  output.
- **The real phone**: the author installed the app on a real foldable
  phone on 14 December 2026 and reported one defect after the first
  session (fixed); a long playthrough, sound, folding and the outer screen
  on that phone have not been reported yet. Everything Android below was
  seen on an emulator configured like the phone.
- The exact width of a Latin letter in the original's simulated bold.

## 4. Android

### 4.1 Build

`android/` is a Gradle project around SDL's Java activity:

- **SDL 3.4.22** is built from the official source archive (its SHA-256
  is checked by `compiler.sh`) with CMake and the NDK, as `libSDL3.so`;
  SDL's Java classes are added to the app's sources.
- **`libmain.so`** (`android/rust/`) is a Rust `cdylib` that exports
  `SDL_main` and includes the desktop launcher `moteur/src/main.rs` as a
  module, so the phone runs exactly the desktop loop. It is built with
  `cargo ndk -t arm64-v8a -P 29`, linking against the freshly built
  `libSDL3.so`. Standard output and error are redirected to a pipe read by
  a thread that writes each line to the Android log, otherwise every
  `eprintln!` would be lost.
- Paths of the build machine are remapped and the script fails if any
  remain in the binaries (decision D22).
- The SoundFont and the Japanese fallback font are copied into the APK's
  assets with their licences (`noCompress` so they can be read in place).

Target: arm64-v8a, Android 10 (API 29) or later.

### 4.2 Activities and files

- `StartActivity` checks "all files access" (opening the system settings
  screen if needed) and the presence of the game files; if something is
  missing, it lists the missing files on a plain screen.
- `PrimeGirlActivity` (extends `SDLActivity`) builds the engine's
  arguments: the game folder `PrimeGirl/` on shared storage, the patch
  folder `en/` if present, the fallback font, the sound bank (the
  player's `.sf2` in the game folder if any, else the bundled one), the
  save folder `save/`, and options from an optional `options.txt`.
- On first start, saves of older builds are moved from the app's private
  storage to `save/` (copy, flush, read back, compare, then delete; an
  existing file is never overwritten).

### 4.3 Touch and lifecycle

- SDL's own touch-to-mouse translation is turned off; `plateforme.rs`
  turns fingers into mouse, wheel and key events pushed into SDL's queue
  (decision D18), so the engine has no touch code.
- **Background.** SDL blocks the loop and pauses audio when the app goes
  to the background, but the background and foreground events are
  delivered **only to event watchers** (`SDL_AddEventWatch`), never through
  `SDL_PollEvent`. A watcher measures the pause, so the game clock can skip
  it, and raises a flag; SDL lets the loop run **once** more before
  blocking, during which the engine writes the global data. Android may
  then kill the app without losing progress.
- **Back key** (`SDL_HINT_ANDROID_TRAP_BACK_BUTTON`): closes the open
  menu, goes up one level in a title mode, else asks to quit; a quit
  request from the system ends the activity without confirmation.
- Keys pushed with `SDL_PushEvent` do not change `SDL_GetModState`, so
  Ctrl (the skip key, two fingers on touch) is tracked from its own events.

### 4.4 Screen

Landscape only, immersive full screen, 60 Hz requested. On the foldable's
inner screen the 640 × 480 image is scaled about 3.8 times with thin side
bands; on the outer screen (simulated) about 2.6 times with wide bands.
Rotation was tested on the emulator; real folding was not. Menu buttons
were sized for fingers (about 12 × 9 mm on the inner screen); save slots
are 19 game pixels high, tight but usable.

### 4.5 Measured on the emulator

Paused on a choice: 6.6–8% of one CPU core, 146 MB of memory (PSS). No
error from the app in the log. Saves: capture before saving and after
loading identical byte for byte (on the map and in a scene with
characters); four saves in a row then a forced stop during the last one:
no half-written file; a slot cut by hand is shown as damaged and refused.

## 5. Tools

| Tool | Language | What it does |
|---|---|---|
| `outils/pg_archive.py` | Python | list or extract the entries of an archive (numbered by rank) |
| `outils/pg_script.py` | Python | `desassembler` (listing), `verifier` (completeness and consistency checks against the game folder) |
| `outils/pg_canon.py` | Python | canonical element list, for the Rust-versus-Python test |
| `outils/pg_texte.py` | Python | translation work files: `extraire`, `controler`, `reinjecter`, `comparer`, `flot`, `rejeu`, `essai`, `exporter`, `fusionner` (see [translation-patch.md](translation-patch.md)) |
| `outils/pg_correctif.py` | Python | assemble the patch folder (two scripts, string table, images folder) |
| `outils/pg_images.py` | Python (numpy, Pillow) | remake the images that carry text, from the player's archive |
| `outils/pg_construire.py` | Python | the whole patch in one command, from the player's game and `translation/` (plain files and archive; `--sans-archive`, `--partie`) |
| `outils/test_pg_texte.py` | Python | unit tests of the text tool on small scripts made in the test |
| `android/compiler.sh` | shell | build SDL, `libmain.so`, the APK; check for leftover paths |
| `ghidra/scripts/*.java` | Java | headless decompilation helpers |

The engine itself has options meant for development (`--aide` lists
them): `--sans-fenetre` (headless), `--parcours`, `--sauver-charger`,
`--recharger-avec` (sections 3.3, 3.4), `--mesurer-texte` (text layout),
`--etiquette N` (start at a label, for testing a scene), `--captures DIR`
(write frames as PNG with a description of the text on the page),
`--scenario FILE` (simulated input at fixed times, for screenshots),
`--extraits DIR SECONDS` (render each MIDI piece to WAV with the chosen
bank), `--jusqua-carte`, `--trace`, `--clic-auto`.
