# Getting started

From "I have this repository and my copy of PRIME GIRL" to the game running
in English on a computer or on an Android phone. Building is described in
more detail in [building.md](building.md); the app's behaviour on Android in
[android.md](android.md).

> PRIME GIRL is an adult game. See the content warning at the top of the
> [README](../README.md).

## 1. Check your copy of the game

You need the game **installed** (the files below are in the installation
folder, not as such on the CD), with the executable at **version 1.01**,
the only version the engine accepts.

| File | Size in the copy used for this port |
|---|---|
| `P_GIRL.EXE` | 278 528 bytes (version 1.01; the string `PRIME GIRL Version 1.01` is inside) |
| `p_girl.scr` | 1 016 842 bytes |
| `p_girl.dat` | 200 673 224 bytes |
| `p_girl.se` | 13 756 266 bytes |
| `p_girl.vc` | 185 277 878 bytes |
| `PGOP.mpg`, `PGED.mpg` | 72 386 564 and 111 249 412 bytes |
| `bgm01.mid` … `bgm15.mid`, `bgm15S.mid`, `bgm16D.mid` | 17 small MIDI files (`bgm15S.mid` is not used) |

Other files of the installation (`dsetup.dll`, uninstaller) are not needed.
If your `P_GIRL.EXE` is another version, the engine reports "version de
P_GIRL.EXE non reconnue … seule la 1.01 est connue" and does not read it
(it reads tables at fixed addresses of version 1.01 and refuses to guess):
the town map and the executable's strings are then missing, and the game
cannot be played through. (Read in the code; no other version was tried.)
Only this one copy of the game was examined; a copy whose data files
differ has not been seen.

About 580 MB in all. Call this folder `GAME` below.

## 2. Get the free resources

- **A General MIDI SoundFont** (`.sf2`) for the music. The Android app was
  built and tried with **GeneralUser GS 2.0.3** by S. Christian Collins
  (from [its author's site](https://schristiancollins.com/generaluser.php);
  keep its licence file next to it, named like the bank with
  `-LICENSE.txt`). Without a bank the game plays without music.
- **Fonts for the text images** (only to remake the images that carry
  Japanese text; see [translation-patch.md](translation-patch.md#7-images)):
  Arimo (in `moteur/polices/`), Liberation Serif 2.1.5 and Liberation Sans
  Narrow 1.07.5 (Regular and Bold), Caveat, Kaushan Script and Yuji Boku,
  all in one folder, called `FONTS` below. File names expected: see
  `POLICES` at the top of `outils/pg_images.py`.
- **Python 3**, and for the images **numpy** and **Pillow** (with FreeType).
- For Android: a **Japanese font** to build the fallback font of the app
  (Noto Sans CJK JP, `NotoSansCJK-Regular.ttc`), see
  [building.md](building.md#android).

## 3. Build the English patch (optional)

Skip this step to play in Japanese. From the repository's root:

```sh
python3 -I outils/pg_construire.py --jeu GAME --sortie en --polices FONTS
```

or, without numpy and Pillow (the text images then stay in Japanese):

```sh
python3 -I outils/pg_construire.py --jeu GAME --sortie en --sans-images
```

This reads your `p_girl.scr`, puts the English of `translation/` into it
(the adult scenes come from the archive `translation/adult-scenes.zip`,
merged automatically; add `--sans-archive` to leave them in Japanese, see
[translation.md](translation.md#the-adult-scenes-archive)) and writes the
patch folder `en/`: `p_girl.scr` (free text, for the
proportional font), `p_girl-40.scr` (pre-wrapped, for the fixed-width
font), `chaines.tsv` (strings of the executable) and `images/` (28 remade
images). Nothing is written into `GAME`, and the tool refuses an output
folder inside it. It takes well under a minute (about 20 s with the images on
the machine used).

The patch folder is made from your game files: keep it for yourself, do not
share it.

## 4a. Play on a computer

Build the engine (needs Rust and SDL 3, see [building.md](building.md)):

```sh
cd moteur
cargo build --release
./target/release/prime-girl GAME --correctif ../en --banque BANK.sf2
```

Without `--correctif` the game is in Japanese. Other options:

| Option | Effect |
|---|---|
| `--chasse-fixe` | English in a fixed-width cell, like the original's font, instead of the proportional font (also switchable in OPTION) |
| `--sauvegardes DIR` | save folder; default `~/Library/Application Support/prime-girl` on macOS, `$XDG_DATA_HOME/prime-girl` or `~/.local/share/prime-girl` elsewhere |
| `--police FILE` | Japanese font, if none of the usual system fonts is found |
| `--aide` | list every option (most are for development) |

Mouse and keyboard work as in the original: click to advance, right click
to hide the text window, the bar at the top of the window for LOAD, SAVE,
OPTION, VOLUME, GAME INFO and TITLE; Ctrl held skips.

## 4b. Play on Android

1. **Build the APK** (see [building.md](building.md#android)):

   ```sh
   android/compiler.sh --banque BANK.sf2 --police-japonaise NotoSansCJK-Regular.ttc
   ```

   The APK is `android/app/build/outputs/apk/debug/app-debug.apk` (about
   41 MB, arm64, Android 10 or later).
2. **Copy the game** into a folder `PrimeGirl` at the root of the phone's
   internal storage (`/sdcard/PrimeGirl/`): the files of step 1.
3. **Copy the patch** (if you built one) into `PrimeGirl/en/`: the
   *contents* of `en/`, with its `images/` folder.
4. **Install** the APK and open it. It asks for "all files access": allow it
   in the settings screen it opens, then come back; the game starts.

With `adb` from a computer:

```sh
adb push GAME/. /sdcard/PrimeGirl/
adb push en/. /sdcard/PrimeGirl/en/
adb shell sync
adb install -r android/app/build/outputs/apk/debug/app-debug.apk
```

(`/.` copies the contents of the folder. Run `adb shell sync` before
unplugging: on the emulator, files pushed just before a hard stop came back
empty.)

Touch controls:

| Gesture | Effect |
|---|---|
| Tap | click (next line, choice, button) |
| Tap in the top band | menu bar; a tap elsewhere closes it |
| Long press (0.5 s) | hide the text window (the original's right click) |
| Vertical drag in the LOG or on a large gallery picture | scroll |
| Two fingers held | skip |
| Back | close the open menu or go up one level; otherwise ask to quit |
| TITLE in the bar | back to the title, after a confirmation (touch only) |

## 5. Saves

- 16 save slots, plus global data (pictures and scenes seen, endings,
  settings).
- **Computer:** in the folder given above.
- **Android:** `PrimeGirl/save/` on the phone's storage, next to the game.
  Saves survive uninstalling the app and can be copied like any file.
- Files: `emplacement-01.txt` … `emplacement-16.txt`, `systeme.txt` and its
  copy `systeme.bak` (plain text; format in
  [file-formats.md](file-formats.md#7-save-files-of-the-rewritten-engine)).
- A save made in Japanese loads in English and the reverse, and saves
  survive an update of the patch.
- Saves of the original Windows game (`P_GIRL.sav`) cannot be imported.

## Troubleshooting

| Symptom | Cause and fix |
|---|---|
| "version de P_GIRL.EXE non reconnue" in the log | `P_GIRL.EXE` is not version 1.01, the only version supported |
| The Android app lists missing files | the files are not in `/sdcard/PrimeGirl/` (check the folder name and that the files are not in a subfolder) |
| The Android app keeps opening the settings screen | "all files access" was not allowed for the app |
| Game in Japanese on Android | the patch is not in `PrimeGirl/en/`, or `p_girl.scr` is missing from it |
| Some images still in Japanese | the patch was built with `--sans-images`, or the image is one of those left in Japanese ([status.md](status.md)) |
| No music | no SoundFont: give `--banque` (computer), or build the APK with `--banque` |
| `pg_construire.py` stops at the images | numpy or Pillow missing, or a font file missing from `FONTS` |
| `pg_construire.py` reports errors in `reinjecter` | your `p_girl.scr` differs from the one the translation was made for (compare its size with step 1) |
| A save shows "(damaged save file)" | the slot file is incomplete; it is never loaded. Other slots are not affected |
| Japanese menus show squares (computer) | no Japanese font found: pass `--police FILE` |
