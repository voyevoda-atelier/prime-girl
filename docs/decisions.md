# Decision log

Every significant choice made while porting PRIME GIRL, with its context,
the options considered, the reason and the consequences. "Decided by"
says who settled it:

- **the author**: the person who runs this project (Voyevoda);
- **we**: the working sessions in which an AI assistant did the work under
  the author's direction (see
  [how the work was done](README.md#how-the-work-was-done)), within the
  author's standing rules;
- **review**: an independent review (a separate AI pass, see
  [reconstruction.md](reconstruction.md#36-independent-reviews)) that
  proposed the change, which we then applied.

Dates are those of the commit or of the note where the decision was
recorded (2026). Where a reason or an author is not certain, the entry
says so.

Translation choices (style, names, recurring terms) are not listed here:
they are in [translation-choices.md](translation-choices.md), with who
made them; the method is in [translation.md](translation.md).

| # | Decision | Date |
|---|---|---|
| [D1](#d1-rewrite-the-engine-instead-of-emulating-it) | Rewrite the engine instead of emulating it | 13 Dec |
| [D2](#d2-rust-and-sdl3) | Rust and SDL3 | 13 Dec |
| [D3](#d3-python-prototype-first-rust-validated-against-it) | Python prototype first, Rust validated against it | 13 Dec |
| [D4](#d4-read-the-original-game-files-as-they-are) | Read the original game files as they are | 13 Dec |
| [D5](#d5-read-the-executables-tables-from-the-players-copy) | Read the executable's tables from the player's copy | 13 Dec |
| [D6](#d6-follow-the-original-to-the-letter-deviate-only-on-purpose) | Follow the original to the letter, deviate only on purpose | 13 Dec |
| [D7](#d7-save-positions-as-command-anchors-plus-script-fingerprints) | Save positions as command anchors plus script fingerprints | 13 Dec |
| [D8](#d8-our-own-text-save-format) | Our own text save format | 13 Dec |
| [D9](#d9-saves-that-resist-truncation-and-kills) | Saves that resist truncation and kills | 14 Dec |
| [D10](#d10-english-as-the-target-language) | English as the target language | 8 Dec |
| [D11](#d11-proportional-arimo-by-default-fixed-cell-as-a-fallback) | Proportional Arimo by default, fixed cell as a fallback | 13 Dec |
| [D12](#d12-the-40-character-rule) | The 40-character rule | 13 Dec |
| [D13](#d13-the-patch-sits-beside-the-game) | The patch sits beside the game | 13 Dec |
| [D14](#d14-executable-strings-through-a-translation-table) | Executable strings through a translation table | 13 Dec |
| [D15](#d15-text-images-remade-by-a-tool-not-distributed) | Text images remade by a tool, not distributed | 14 Dec |
| [D16](#d16-music-generaluser-gs-instead-of-microsofts-bank) | Music: GeneralUser GS instead of Microsoft's bank | 13 Dec |
| [D17](#d17-one-engine-loop-for-desktop-and-android) | One engine loop for desktop and Android | 13 Dec |
| [D18](#d18-touch-gestures-mapped-to-mouse-and-keyboard) | Touch gestures mapped to mouse and keyboard | 13 Dec |
| [D19](#d19-confirm-title-on-touch-screens) | Confirm TITLE on touch screens | 14 Dec |
| [D20](#d20-saves-in-primegirlsave) | Saves in `PrimeGirl/save/` | 14 Dec |
| [D21](#d21-fonts-on-android) | Fonts on Android | 13 Dec |
| [D22](#d22-no-build-machine-paths-in-the-apk) | No build-machine paths in the APK | 14 Dec |
| [D23](#d23-a-neutral-package-name) | A neutral package name | 13 Dec |
| [D24](#d24-icon-after-the-game-box) | Icon after the game box | 14 Dec |
| [D25](#d25-deliberate-deviations-from-the-original) | Deliberate deviations from the original | 13–14 Dec |
| [D26](#d26-what-was-postponed-or-left-out) | What was postponed or left out | 14 Dec |
| [D27](#d27-complete-port-title-modes-included) | Complete port, title modes included | 13–14 Dec |
| [D28](#d28-never-run-the-original-so-far) | Never run the original (so far) | open |
| [D29](#d29-licence) | Licence | 14 Dec |
| [D30](#d30-english-for-the-documents) | English for the documents | open |
| [D31](#d31-publishing-executable-addresses-and-image-ranks) | Publishing executable addresses and image ranks | 14 Dec |
| [D32](#d32-how-much-is-reviewed) | How much is reviewed | 13 Dec |
| [D33](#d33-the-translation-model-after-a-comparative-trial) | The translation model, after a comparative trial | 13 Dec |
| [D34](#d34-adult-scenes-in-a-separate-archive) | Adult scenes in a separate archive | 14 Dec |

---

## D1. Rewrite the engine instead of emulating it

- **Context.** PRIME GIRL is a 2001 Windows game on an in-house engine no
  tool knows. To play it on an Android phone there were three routes.
- **Options.** (a) Run the Windows executable under an x86 Windows
  emulation layer on Android (Wine-based apps); (b) convert the script to
  an existing free engine (Ren'Py, ONScripter); (c) write a new
  interpreter that reads the original files.
- **Decision.** (c), a complete rewrite of the engine.
- **Why.** (a) depends on DirectX 8, DirectMusic and DirectShow working
  under emulation, gives a 640 × 480 mouse interface on a touch screen and
  cannot be fixed or translated cleanly: the original engine cannot wrap
  or log Latin text (see [original-engine.md](original-engine.md#5-text-window-and-pages)).
  (b) would mean redistributing a converted script, that is, game data.
  (c) keeps the player's files untouched, allows a proper English text
  layout, touch controls and safe saves, and documents the engine.
- **Consequences.** Every behaviour had to be read in the executable; the
  rewrite needs proof that it behaves like the original (see
  [reconstruction.md](reconstruction.md#3-proof-strategy)). No emulator,
  no Windows code, no game data in the result.
- **Decided by.** We, on 13 Dec, following the author's rule that a
  proprietary engine with no free implementation is reimplemented. The author did
  not choose between the three options explicitly.

## D2. Rust and SDL3

- **Context.** A rewritten engine must run on macOS (development) and
  Android (target), and later possibly elsewhere.
- **Options.** C++ (as for engines we only adapt), Rust; SDL2, SDL3, a
  native Android layer.
- **Decision.** Rust (edition 2024) with SDL3 through `sdl3-sys`, and
  pure-Rust libraries for PNG, MP3, MPEG-1 video, MIDI synthesis and font
  rendering.
- **Why.** The author's standing rule (9 Dec): an engine rewritten from
  scratch is written in Rust, built for Android with `cargo-ndk`. SDL3
  gives window, scaling, audio, input and the Android activity in one
  library, and the project already used it for another port. Pure-Rust
  dependencies mean nothing but SDL needs a C cross-compiler.
- **Consequences.** One code base for desktop and Android (D17). The only
  native library to build is `libSDL3.so`.
- **Decided by.** The author (Rust, standing rule); we (SDL3 and the
  crates), 13 Dec.

## D3. Python prototype first, Rust validated against it

- **Context.** The format was unknown and had to be explored quickly.
- **Decision.** Explore and document each format with a Python prototype
  (`outils/pg_archive.py`, `outils/pg_script.py`), then write the Rust
  decoder and require that it produces **the same element list** as the
  prototype on the whole script (`tests/contre_python.rs`).
- **Why.** The author's rule on languages (9 Dec). Two decoders written in two
  languages catch each other's mistakes.
- **Consequences.** The translation tools (`pg_texte.py`, `pg_images.py`,
  `pg_correctif.py`, `pg_construire.py`) are still Python; the author's
  rule asks for Rust tools for players and translators, validated byte for
  byte against these prototypes. Postponed: the Python tools are
  published as they are, and the Rust versions are later work.
- **Decided by.** The author (rule); we (application).

## D4. Read the original game files as they are

- **Decision.** The engine reads `p_girl.scr`, `.dat`, `.se`, `.vc`, the
  MIDI files and the movies from the player's installed copy, unchanged,
  and never writes into the game folder. No conversion step, no extracted
  assets.
- **Why.** Nothing of the game may be distributed, and the player's files
  must never be modified (author's rules). Reading the originals directly
  also makes the engine usable by anyone who owns the game.
- **Consequences.** The engine must decode PNG, palettised BMP (8-bit and
  one 4-bit image), WAV (16-bit and two 8-bit sounds), MP3, MIDI and
  MPEG-1 itself. Tools that write (translation reinjection) refuse to
  write into the game folder.
- **Decided by.** The author (rules), 13 Dec.

## D5. Read the executable's tables from the player's copy

- **Context.** The map table, the menu strings and the save-slot labels
  are inside `P_GIRL.EXE`, not in the script.
- **Options.** Copy the tables into our source; ship them as a data file;
  read them from the player's executable.
- **Decision.** Read them from the player's `P_GIRL.EXE` at start-up,
  after recognising the version by size and FNV-1a 64 hash; refuse any
  other executable rather than read at a guessed address.
- **Why.** Same principle as in the author's other ports: what belongs to
  the game is read from the player's files, not copied into our code (with
  the exception noted below). The version
  check came from the review, which showed that a shifted executable would
  otherwise be read silently.
- **Consequences.** Only version 1.01 is supported; 1.00 would need its
  addresses. **Not yet applied to the menu widget layouts**, which are
  still constants in `moteur/src/systeme.rs` (positions and sizes of
  buttons). They are kept as interface coordinates for now; reading them
  from the executable as well is possible later work.
- **Decided by.** We, 13 Dec; version check after review.

## D6. Follow the original to the letter, deviate only on purpose

- **Decision.** Default values, timings and quirks are those read in the
  executable, even odd ones: effect durations at one third of their
  nominal value, keywords in cyan, a fade-out that ends early, effect 1
  showing nothing, characters removed by every background change. Every
  departure is written down as a deviation (D25) or an addition.
- **Why.** The goal is the original game, not a remake. The first review
  found two wrong defaults (text delay and effect speed) that had been
  guessed instead of read; since then, nothing is guessed silently.
- **Decided by.** We, 13 Dec (after the first review).

## D7. Save positions as command anchors plus script fingerprints

- **Context.** The original saves byte offsets into the script. Our
  translated script changes size with every correction; a save would
  resume at the wrong place after a patch update, or after switching
  language.
- **Options.** Keep byte offsets and invalidate saves on any change;
  store anchors.
- **Decision.** Store each position (checkpoint and every return address)
  as an **anchor**: the number of commands before it, plus the index of
  the text line in the block (always 0 for a checkpoint), with two
  fingerprints: of the commands, and of the whole file. Byte offsets are
  stored too and used only when the script is byte-identical.
- **Why.** A translation keeps the 36 166 commands identical and in the
  same order, so an anchor designates the same place in every language.
- **Consequences.** A save made in Japanese loads in English and the
  reverse; a save survives a patch update. If the commands themselves
  differ (another patch version that changed a command), the anchors are
  still tried and the player is warned instead of refused. Tested by
  `sauvegarde_japonaise_relue_en_anglais` and cross-language runs.
- **Decided by.** Review proposal (13 Dec), applied by us the same day.

## D8. Our own text save format

- **Context.** The original `P_GIRL.sav` is a 32 KB binary of byte
  offsets, known only from code reading.
- **Decision.** Our own format: plain text `key values` files, one per
  slot plus one for global data (see
  [file-formats.md](file-formats.md#7-save-files-of-the-rewritten-engine)).
  `P_GIRL.sav` is neither read nor written.
- **Why.** The original format cannot hold anchors (D7), was never
  confirmed on a real file, and a binary blob is hard to check or repair.
  Text files are easy to inspect, copy and validate field by field.
- **Consequences.** Saves from the original game cannot be imported.
  Since the original has never been run here, nobody has such saves yet.
- **Decided by.** We, 13 Dec.

## D9. Saves that resist truncation and kills

- **Context.** Review of the first save code: a truncated slot was
  accepted silently, files were not flushed before renaming, a damaged
  global file reset all progress and was then overwritten.
- **Decision.** Version line and final `fin` line; every field required
  once and range-checked; write to a temporary file, `sync_all`, rename,
  flush the folder; `systeme.bak` copy of the global file, rewritten only
  after the main file reads back identical; a damaged file is renamed
  `systeme-abime-N.txt`, never overwritten; an older `.bak` holding
  progress missing from memory is kept as `systeme-ancien-N.txt`; a global
  file present but unreadable (permissions, I/O error) blocks all progress
  writing for the session, with a message; a damaged slot is shown as
  damaged and never loaded.
- **Why.** Losing a long visual-novel playthrough is the worst failure a
  port can have, and phones kill apps at any time.
- **Consequences.** Tests cut a slot at every byte and the global file at
  every line (`tests/fichiers.rs`); nine brutal kills of the app on the
  emulator, including during a write, never left an empty or partial file.
- **Decided by.** Review findings (13–14 Dec), applied by us on 14 Dec.

## D10. English as the target language

- **Decision.** Translate into English (American spelling).
- **Why.** The author's rule (8 Dec): English by default, French only when a
  French translation already exists. PRIME GIRL has no translation at
  all.
- **Decided by.** The author.

## D11. Proportional Arimo by default, fixed cell as a fallback

- **Context.** The original draws a fixed 11-or-12-pixel cell per
  single-byte character in MS Gothic, which is not free; it never wraps.
- **Options.** (a) Imitate the original: a fixed-pitch free font in a
  fixed cell, script pre-wrapped at a column count; (b) a proportional
  free font with word wrapping in the engine.
- **Decision.** (b) by default: **Arimo** (metric-compatible with Arial,
  SIL OFL 1.1, from the Google Fonts repository) in bold, word-wrapped at
  587 px by the engine, with a script injected **without** pre-wrapping.
  (a) stays available: the patch ships two scripts, `p_girl.scr` (free
  text) and `p_girl-40.scr` (pre-wrapped at 40 columns), and OPTION
  switches between them during play.
- **Why.** The author compared screenshots of both and answered "probably
  option 2", the proportional font. That it is more readable is our
  judgement, not the author's words. The fixed cell keeps the "terminal"
  look of the original for those who want it.
- **Consequences.** Width is checked in pixels (`--mesurer-texte`) rather
  than by counting characters. In the published translation no line goes
  past the 587 px margin (one line ended at 592 px until the corrections
  of 14 December). Keywords had to stay clickable when a page
  is full (the engine extends keyword rectangles on every character).
- **Decided by.** The author, 13 Dec ("revisable").

## D12. The 40-character rule

- **Context.** Before the font choice, translators needed a fixed width.
  The text area is 462 px wide after the indent; at 11 px per Latin
  letter that is 42 columns, but the original's simulated bold may make
  each letter 12 px.
- **Decision.** At most **40 half-width characters per line and three
  lines of text** per page (plus the name line); menu options at most 40
  displayed characters with final punctuation. `pg_texte.py controler`
  checks it; `--couper 40` pre-wraps the fixed-cell script.
- **Why.** 40 fits even at 12 px per letter; 38 was found to cost the tone
  of the dialogue.
- **Consequences.** The rule still governs the fixed-cell script; with the
  proportional font it became a pixel check.
- **Decided by.** We, during the first translated batch (13 Dec). The
  author did not object, but we have no record of an explicit decision by
  the author.

## D13. The patch sits beside the game

- **Decision.** The English translation is a folder (`en/` on Android)
  next to the untouched game files: two translated scripts, a string
  table, replacement images. The engine reads it with `--correctif`. The
  original archives and script are never modified; images in the patch
  folder take precedence over the archive by rank.
- **Why.** The author's rules: never modify the player's files; a patch
  contains only what is new. Keeping the patch separate also lets the
  player switch languages by removing a folder.
- **Consequences.** The patch scripts are still derived from the game
  script (they contain its commands): they are built **on the player's
  machine** from the player's script and the translation files (see
  [translation-patch.md](translation-patch.md)), not distributed as such.
  What is published is the translation as text (`translation/`: id,
  speaker and English of each unit, the string table, the image labels,
  the glossary) and one command, `outils/pg_construire.py`, that builds the
  patch folder from the player's game and that text (14 Dec).
- **Decided by.** The author (rules); we (layout), 13 Dec.

## D14. Executable strings through a translation table

- **Decision.** Strings shown by the executable (save-slot day and
  time-slot labels, confirmations, error messages) are read from the
  player's `P_GIRL.EXE` in Japanese and replaced, when present, by
  `chaines.tsv` (`id<TAB>text`). Windows message boxes are replaced by
  dialogs drawn by the engine.
- **Why.** No Japanese text copied into our code; the translation table
  holds only English.
- **Decided by.** We, 13 Dec.

## D15. Text images remade by a tool, not distributed

- **Context.** About 40 images carry Japanese text; 28 of them are remade (calendar, map labels,
  GAME INFO, music room titles, title cards, phone screens, greeting
  cards). A translated PNG is still a retouched game image.
- **Decision.** The images are remade by `outils/pg_images.py`, which
  reads the original image from the player's archive, rebuilds the
  background under the text and draws the English with free fonts. The
  tool contains only coordinates, colours and recipes; the English
  strings are in a separate file of the translation.
- **Why.** Retouched game images cannot be published; a recipe that the
  player runs on their own files can.
- **Consequences.** The player must run the tool (Python 3 with numpy and
  Pillow today; Rust later per D3) and needs the free fonts. This
  repository distributes no remade image. Whether remade images could
  ever be distributed instead is still open: the review asked for it to be
  settled, and the author has not decided it.
- **Decided by.** We, 14 Dec.

## D16. Music: GeneralUser GS instead of Microsoft's bank

- **Context.** The original plays MIDI through DirectMusic with
  Microsoft's `gm.dls`, which is not free. A SoundFont is needed.
- **Options.** GeneralUser GS 2.0.3 (about 32 MB, permissive licence),
  FluidR3_GM (145 MB, MIT), TimGM6mb (6 MB, GPL-2).
- **Decision.** GeneralUser GS 2.0.3 bundled in the Android app with its
  licence; a `.sf2` placed by the player in the game folder takes
  precedence. On a computer the bank is given with `--banque`.
- **Why.** The author listened to rendered excerpts and found them
  acceptable. Reference for tuning: a render with Apple's DLS bank,
  close to the original's Roland-made GS set; ours comes out about 4 dB
  quieter.
- **Decided by.** The author, 13 Dec.

## D17. One engine loop for desktop and Android

- **Decision.** The Android library `libmain.so` exports `SDL_main` and
  calls the desktop launcher (`moteur/src/main.rs`, included as a module)
  with command-line style options built by the Java activity. Android
  specifics live in `moteur/src/plateforme.rs` and the Java wrapper.
- **Why.** One code path to test; every desktop test covers the phone
  build's logic.
- **Decided by.** We, 13 Dec.

## D18. Touch gestures mapped to mouse and keyboard

- **Decision.** Gestures are translated into SDL mouse, wheel and key
  events, so the engine sees only a mouse and a keyboard: tap = left click;
  long press (0.5 s) = right click; vertical drag = wheel (LOG, gallery
  pictures); two fingers = Ctrl held (skip); Back = close the open menu or
  go up one level, else ask to quit; a tap in the top band opens the menu
  bar (no hover on touch). Small buttons get touch areas of at least
  48 × 24 game pixels; minimise and full-screen buttons are hidden.
- **Why.** No touch-specific code in the engine; one tap still means
  "next" as in the original.
- **Consequences.** A tap in the top band over one of the two map places
  that start under it picks the place, not the bar. The game clock stops
  while a menu is open, so a timed choice cannot expire behind a menu.
- **Decided by.** We, 13–14 Dec.

## D19. Confirm TITLE on touch screens

- **Context.** The original's TITLE button returns to the title at once,
  without confirmation. On a phone a stray tap would lose the unsaved
  game.
- **Decision.** On touch, TITLE asks for confirmation (strings
  `moteur.titre.titre`, `moteur.confirmer.titre`). With a mouse it behaves
  like the original. Inside a title mode it goes up one level without
  confirmation, like the original.
- **Decided by.** Review suggestion, applied by us on 14 Dec.

## D20. Saves in `PrimeGirl/save/`

- **Context.** The first Android build kept saves in the app's private
  storage, which Android erases when the app is uninstalled.
- **Decision.** Saves go to `save/` inside the game folder on shared
  storage (`/sdcard/PrimeGirl/save/`). Older saves are moved there on first
  start, never overwriting a file already present. Nothing else is
  written to the game folder.
- **Why.** Saves survive reinstalling and can be copied like any file.
- **Consequences.** The app needs "all files access", granted by the
  player in the system settings screen the app opens.
- **Decided by.** We, 14 Dec, after a review remark.

## D21. Fonts on Android

- **Decision.** Arimo is compiled into `libmain.so`. Japanese text (the
  original script, the bracket characters of names in the English
  script) uses the system CJK font if present, otherwise a subset of Noto
  Sans CJK JP (SIL OFL 1.1) reduced to code page 932 with `hb-subset`
  (about 4 MB instead of 19) and shipped in the APK.
- **Why.** MS Gothic is not free; the system font is usually there.
- **Consequence (15 Dec).** Whatever Japanese font is found, text is placed
  on MS Gothic's baseline: 220/256 of the em below the top of the line,
  19 px at 22 px. Before, the baseline came from the font found: 19 px with
  Hiragino on a Mac, 26 px with Noto Sans CJK on Android, whose ascent
  includes its line gap. On Android every letter sat 7 px lower than the
  keyword rectangles (one line height from the top of the line, as in the
  original): a keyword under the finger was red at the top and cyan at the
  bottom, the bottom of the line above turned red too, and a tap on the
  lower part of a keyword could miss it. Reported by the author after
  playing on the phone, reproduced on the emulator. The Mac rendering is
  unchanged (ten screenshots identical byte for byte). The figures for MS
  Gothic are its commonly known metrics, not read from the font file.
- **Decided by.** We, 13 Dec; baseline, we, 15 Dec.

## D22. No build-machine paths in the APK

- **Decision.** `compiler.sh` maps every build path to a neutral name
  (`--remap-path-prefix` for Rust, `-ffile-prefix-map` for SDL) and fails
  if `strings` still finds the home folder or the user name in
  `libmain.so`, `libSDL3.so` or anywhere in the APK.
- **Why.** Published binaries must carry no personal data. The review
  found hundreds of absolute paths in the first APK.
- **Decided by.** Review finding, applied by us on 14 Dec.

## D23. A neutral package name

- **Decision.** Android package `org.github.primegirl.port`, without the
  studio's name.
- **Why.** The port is unofficial and must not look like a product of the
  studio.
- **Decided by.** We, 13 Dec.

## D24. Icon after the game box

- **Context.** The app needs an icon; the author's rule is to start from
  the game's existing artwork rather than invent one.
- **Options.** A character portrait, the logo, the title screen (all from
  the game files), or the box illustration.
- **Decision.** The box illustration with the blue "PRIME / GIRL" logo
  on two lines, made by a script. The box art is not in the game
  files: the script starts from a photo of the game box; the logo comes
  from one of the game's images.
- **Consequences.** That icon is built locally from a photograph and a
  game image; neither it nor the script that makes it (whose settings fit
  one photograph) is in this repository. An APK built from this
  repository has a neutral icon (Android's default). Whether the box icon
  may be published, as the title logos were for another of the author's
  projects, is still open.
- **Decided by.** The author, 14 Dec.

## D25. Deliberate deviations from the original

Each of these is a conscious departure; everything else aims at the
original's behaviour.

| Deviation | Original | Ours | Why | By, date |
|---|---|---|---|---|
| Stack restored when leaving a replayed scene | a scene left inside a subroutine leaves its return address; after about ten such exits in one visit, "call stack full" | the depth at scene start is restored when returning to the list | the Back key makes the case likely on a phone | review E2, we, 14 Dec |
| SAVE and LOAD kept off in title modes | the script turns them off; a replayed scene could turn SAVE back on | off for the whole mode; saving refuses in a mode | no save must be born from a replay | we, 14 Dec |
| Random seed | `srand(hour + minute + second)`; extra draws when marking labels and gallery images | fixed seed, no draw when marking | randomness never decides a branch; a fixed seed makes test runs reproducible | we, 13 Dec (commit `0c21fd5`); the 14 Dec review judged the difference harmless |
| Latin text | no delay, not logged, keyword rectangle not extended, no wrapping | same delay as Japanese, logged, keywords clickable, word wrap | the original was not meant for Latin text | review, we, 13 Dec |
| Page overflow | cannot happen in the Japanese script | a fifth line gets tighter spacing; beyond, the page continues after a click; no checkpoint on a continuation page | safety net for translations | we, 13 Dec |
| LOG | short history | up to 2 000 lines, scrollable | readability | we, 13 Dec |
| Skip everything | SKIP stops at unread text | Ctrl held or two fingers skip all text | convenience | we, 13 Dec |
| TITLE on touch | no confirmation | confirmation | D19 | we, 14 Dec |
| Clock under menus | keeps running | stops while a menu is open or the app is in background | a timed choice must not expire behind a menu | review, we, 14 Dec |
| Effects timing | one step per 16 ms frame | stepped in 16 ms ticks whatever the display rate | same look on 60, 90 or 120 Hz screens | we, 13 Dec |
| Hovered keyword turns red, its shadow stays black | the whole rectangle of the word is recoloured, shadow included (`FUN_0040bfd0` at full strength) | exactly the letters of the word are recoloured, each pixel keeping its coverage (the engine remembers which pixels each keyword drew); the click area is still the rectangle | with anti-aliased letters a red shadow fuses with the word into a red smear (14 Dec); Arimo's descenders (g, p, y) reach one or two pixels past the rectangle, so a rectangle leaves their tips cyan and reddens the tips of the line above (15 Dec) | we, 14 and 15 Dec |
| Safeties | division by zero, opcode range, stack overflow unguarded | division by zero gives 0; bad values in saves refused; an unknown command is logged and skipped | a crash must not lose a game | we, 13–14 Dec |
| `r[0]` changed during a replayed scene | does nothing (dead end) | back to the title | no screen without exit | we, 14 Dec |
| Right click while a thumbnail page is drawing | back to the title | ignored until the page is ready | harmless difference, left as is | we, 14 Dec |
| Volume "Total" | its effect on DirectSound channels was not read | applied to all channels | assumption | we, 13 Dec |
| Movies | DirectShow, stretched | decoded in Rust, scaled ×2 bilinear | no DirectShow | we, 13 Dec |

## D26. What was postponed or left out

- **Images with uncertain text** (seven props in the gallery whose text
  could not be read with certainty), **shop signs in backgrounds** and
  **logos**: left in Japanese.
- **Image transitions never used by the script** (background wipes 2–9,
  character wipes 2 and 6): rendered as a fade and logged. Their
  floating-point details were not read.
- **`P_GIRL.sav`** of the original: not supported (D8).
- **Menu widget layouts** still in the source (D5).
- **Version 1.00** of the executable: not supported (no copy examined).
- **The tools in Rust** (D3): the player and translator tools are still
  the Python prototypes.
- **Physical phone checks**: the author installed the app on a real
  foldable phone on 14 December 2026 and reported one defect after the
  first session (fixed, D25); a long playthrough, sound, folding and the
  outer screen on that phone have not been reported yet.
- **Release signing**: the APK built today is signed with a debug key; a
  release key and signing for distribution are still to do.

None of these is abandoned: the author's rule is that a port covers the
whole game, and leaving a part out for good needs a technical reason and
the author's decision.

## D27. Complete port, title modes included

- **Context.** The gallery, scene replay and music room were first
  postponed (a notice was shown instead).
- **Decision.** Implement them from the executable (14 Dec), with the
  bonus scenarios unlocked by the completion rank.
- **Why.** The author's rule (13 Dec): a port covers the whole game; splitting
  into versions is fine, silently dropping a part is not.
- **Decided by.** The author (rule); we (implementation).

## D28. Never run the original (so far)

- **Context.** Comparing with the original on screen would settle the
  remaining unknowns (simulated-bold width, wipe details, sound levels).
- **Status.** Not done: the original has never been run, in a virtual
  machine or otherwise. Whether to do it later is open. Until then,
  everything in these documents is a reading of code, and the documents
  say so.

## D29. Licence

- **Decision.** The code (Rust engine, Android app, Python tools) and the
  documentation of this repository are under the **MIT licence**
  ([LICENSE](../LICENSE)). The English translation is not: it derives from
  the game's script, whose rights remain with their holders, so it is
  published for preservation without any licence granted, and will be
  withdrawn at the request of a rights holder. Third-party components keep
  their own licences, listed in [credits.md](credits.md).
- **Why.** A short permissive licence for what is entirely this project's,
  compatible with everything the engine embeds or links (OFL font,
  Apache, BSD, zlib and MIT crates, Symphonia under MPL-2.0 file by file);
  no licence can be granted on a text derived from a work this project
  does not own.
- **Decided by.** The author, 14 Dec.

## D30. English for the documents

- **Status.** These documents and the README are written in English, the
  source code and the tools' messages in French. English was the working
  sessions' default, taken from the author's rule that published work is
  in English by default; the author has not confirmed it for the
  documents, and translating the code comments is still open.
- **Decided by.** We, 14 Dec (default, to be confirmed by the author).

## D31. Publishing executable addresses and image ranks

- **Context.** [original-engine.md](original-engine.md) and
  [file-formats.md](file-formats.md) give function addresses in
  `P_GIRL.EXE` 1.01 and the ranks of images in `p_girl.dat`, so that
  others can check the reading and remake the text images. They contain no
  game data, but they are a detailed map of a commercial program.
- **Decision.** Keep them. They are facts about a program, not its code,
  and they are what makes the documentation checkable; removing them
  would not hide the method, which the documents describe openly.
- **Decided by.** We, 14 Dec, following the independent review.

## D32. How much is reviewed

- **Context.** Independent AI reviews are what makes conclusions
  trustworthy without the original running, but each one is costly. The
  first wave of translation reviews (batches 2 to 9, read in full, several
  agents at once) was judged too expensive by the author.
- **Decision.** Reviews by sample (every menu, every adult scene, a random
  quarter of the rest; a whole batch only if the sample shows it weak);
  one complete review, once, at the very end of the project, before
  publishing the translation; at most two agents working at the same time,
  all tasks together. Automated checks stay complete.
- **Consequences.** During translation, 6 172 of the 11 610 units were
  read against the Japanese by a reviewer. The complete review was then
  made on 14 December over the 5 438 units not yet compared, so that every
  unit has been read against the Japanese once; see
  [translation.md](translation.md#how-much-was-reviewed).
- **Decided by.** The author, 13 Dec.

## D33. The translation model, after a comparative trial

- **Context.** After the cost of the first wave, the working session
  proposed trying a cheaper AI model for translation; the author approved
  the plan.
- **Decision.** One batch translated by a smaller, cheaper model and a
  comparable one by the larger model used so far, both reviewed by sample
  by a third model without being told which model did which. Smaller
  model: 0.6 meaning errors and 6 points to revisit per hundred units
  reviewed, English that read as translated; larger model: no meaning
  error, 0.6 points to revisit; both used about the same number of tokens.
  The larger model was kept for the rest.
- **Consequences.** The result rests on one batch per model: indicative,
  not a measurement.
- **Decided by.** Trial approved by the author; the conclusion (keep the
  larger model) was ours, 13 Dec.

## D34. Adult scenes in a separate archive

- **Context.** Plain-text files in a public repository are shown on its
  web pages and indexed by its code search, and text that has once been
  published in a repository's history cannot be taken back without
  rewriting it.
- **Options.** Everything in plain text; the adult scenes in a compressed
  archive inside the repository; the translation in another repository or
  on another host.
- **Decision.** The English of the adult scenes (1 480 units) is exported
  to `translation/adult-scenes.zip`, a plain zip archive with one
  `.jsonl` file per batch; the ranges are listed by identifier in
  `translation/adult-scenes.tsv`, with no text. The build tool merges the
  archive by default, so the game built from this repository is the same
  as with every unit in plain text; `--sans-archive` leaves those units in
  Japanese. The documentation does not describe these scenes: a single
  content warning, at the top of the README, is enough.
- **Why.** The text is neither displayed nor indexed, the translation
  stays complete, and the choice can be changed later by moving files
  only (the tools read any part, folder, archive or file).
- **Consequences.** No password: the archive keeps the text out of sight,
  not out of reach, and does not by itself make acceptable what a host
  would refuse.
- **Decided by.** The author, 14 Dec.
