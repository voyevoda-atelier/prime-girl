# What is verified, what is not

The state of the port and of the translation on 14 December 2026, with how
each point was checked. "Seen" means seen in the rewritten engine, never
compared with the original game, which this project has never run.

## Status

| Part | State |
|---|---|
| Script interpreter (all 33 commands of the engine, 28 of them used by the game) | done |
| Backgrounds, characters with blinking and lip movement, time-of-day variants, text, keyword choices, calendar, map | done |
| Voices, sound effects, MIDI music (SoundFont), opening and ending movies | done |
| Effects used by the game: fades, shake, snow, rain, pan, animated background, chips | done |
| System menus: LOAD, SAVE (16 slots), OPTION, VOLUME, GAME INFO, LOG, SKIP, TITLE | done |
| Title modes: gallery, scene replay, music room, bonus scenarios | done |
| English: script, strings of the executable, 28 remade text images | done; see [translation.md](translation.md) for the review |
| macOS | the whole game plays |
| Android (arm64) | complete on an emulator; installed on a real foldable phone and played there for a first session |
| Linux, Windows | not tried |

## Verified

**Formats and engine**

- Every byte of the script is explained (1 016 842 of 1 016 842: header and
  36 166 commands, 30 394 text lines); disassembling and reassembling gives
  the file back byte for byte; all 7 531 labels and 7 145 jump targets are
  valid; every reference to an image, sound, voice, MIDI piece or movie is
  within its archive.
- A second decoder, written separately by an independent reviewer, splits
  the script the same way; 112 trials with falsified lengths were all
  detected.
- The Rust decoder produces the same element list as the Python prototype
  on the whole script (test `contre_python.rs`).
- Automated playthroughs (headless; at each choice the option taken least
  often so far at that place, ties broken by a seeded generator; 4 million
  frames per seed): all 13 endings reached over three seeds, in Japanese
  and in English; 96% of the commands per seed, 39 of 39 maps.
- Saves: reloading at random points gives the same game as not having
  saved: 12 runs of 4 million frames (Japanese and English, reloaded in the
  same and in the other language), 0 differences, about 1 240 saves per
  run. Slot files cut at every byte and the global file at every line are
  refused cleanly (`tests/fichiers.rs`).
- Scene replay: 2 111 of the 2 113 units the script lets the 53 scenes
  display were displayed, none outside that list.
- Six independent reviews of the reverse engineering, the text tools and
  the engine; every finding was fixed or recorded as a decision
  ([reconstruction.md](reconstruction.md#36-independent-reviews)).

**Translation**

- Round trip: an untouched extract gives the original script back byte for
  byte; every unit "translated" by its own Japanese too.
- The translated script keeps all 36 166 commands identical and in order,
  and every label in front of the same command.
- `pg_texte.py controler` on the finished translation: 0 errors, 0 page
  overflow, 532 menus with no problem, 35 of 35 speakers translated; no
  line past the margin in the engine's measure.
- The patch built from the published `translation/` folder (plain files
  and the adult scenes archive) is identical byte for byte to the one
  built from the private working files. Built without the archive, the
  script plays and lays out the same, with 1 480 units in Japanese.
- Every unit compared with the Japanese at least once, never by a person
  ([translation.md](translation.md#how-much-was-reviewed)).

**On screen and by ear (in the rewritten engine)**

- On macOS: title, dialogue, keyword choices, menus, saves, gallery, scene
  replay, music room, bonus scenarios, text images; music, voices, sound
  effects and the movies' sound played through a Mac's speakers and
  measured.
- On the Android emulator (inner screen 2448 × 1848, 420 dpi, Android 17;
  outer screen simulated): every menu by touch, saves and loads with
  byte-identical screenshots before saving and after loading, background
  and return, forced stops, the Back key, two-finger skip, title modes.
- On a real foldable phone: installed and played by the author. One defect
  reported, in two steps: the keyword under the finger was badly coloured.
  A first fix (its shadow) was not enough; the cause, text placed too low
  with Android's Japanese font, was found and fixed on 15 December. That
  second fix was checked on a Mac with the Android font, not on a phone.

## Not verified

- **Anything against the original game**: it has never been run, in a
  virtual machine or otherwise. A few details could only be inferred (the
  width of a Latin letter in the original's simulated bold, the exact
  timing of some effects, the original's volume levels); see
  [original-engine.md](original-engine.md#21-what-we-do-not-know).
- **On the real phone**: sound, folding and unfolding during play, the
  outer screen, a long playthrough, battery and heat.
- **Sound by ear in detail**: the author listened to excerpts of the MIDI
  music rendered with the chosen SoundFont; the rest was measured, not
  judged by ear. The emulator has no sound output.
- **Other copies of the game**: only one installed copy (executable 1.01)
  was examined; the CD and version 1.00 were not.
- **Linux and Windows** builds.
- **The bonus scenarios unlocked by playing**: their unlocking conditions
  were read in the script and the executable and the scenarios played from
  a test entry point, not reached by an actual playthrough.
- **A human check of the English against the Japanese**: none (the author
  does not read Japanese).

## Known limitations

- Not confirmed in play: in the automated run, three pages of the bonus
  scenario continue after a click (the run plays without voices, and the
  wait for the end of a voice is then not set; what happens when a voice
  is missing or turned off in the settings was not checked); and the run
  reports the calls of system call 1, which open the title modes (gallery,
  scene replay, music room), as not handled, since it does not enter those
  modes.
- Image transitions that the script never uses (background wipes 2 to 9,
  character wipes 2 and 6) are drawn as a fade.
- Seven gallery props whose text could not be read with certainty, shop
  signs in backgrounds and logos keep their Japanese text.
- Only `P_GIRL.EXE` 1.01 is supported; saves of the original game
  (`P_GIRL.sav`) cannot be imported.
- The positions and sizes of the menu buttons are constants in the engine,
  not read from the executable ([decision D5](decisions.md#d5-read-the-executables-tables-from-the-players-copy)).
- Deliberate differences from the original (TITLE asks for confirmation on
  touch, the clock stops under menus, a fixed random seed, Latin text
  wrapped and logged, and others) are listed in
  [decision D25](decisions.md#d25-deliberate-deviations-from-the-original).
- The player tools are Python prototypes; the image tool needs numpy and
  Pillow. The single Rust tool the project's rules ask for is not written.
- APKs built from this repository are debug-signed, arm64 only, with
  Android's default icon.
- The source code and the tools' messages are in French.
- The English of the adult scenes is in an archive
  (`translation/adult-scenes.zip`), not in the plain-text files: it is
  merged by default when the patch is built, but it cannot be read on the
  repository's web pages ([decision D34](decisions.md#d34-adult-scenes-in-a-separate-archive)).
