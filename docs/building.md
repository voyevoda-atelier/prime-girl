# Building

How to build the engine on a computer, the Android app, and how to run the
tests. Everything here was done on macOS on Apple silicon (14 December
2026); Linux and Windows were not tried. Versions are those used; others
may work.

## Computer

Requirements:

| Tool | Version used | Notes |
|---|---|---|
| Rust | cargo and rustc 1.100.1 | edition 2024; any recent stable toolchain should do |
| SDL 3 | 3.4.22 | with its `pkg-config` file (`sdl3.pc`), for example from a package manager (`brew install sdl3` on macOS) |
| pkg-config | any | used by the `sdl3-sys` crate to find SDL |
| A Japanese font | system font | Hiragino on macOS, Noto Sans CJK on Linux, MS Gothic on Windows are tried in turn; `--police FILE` otherwise |

```sh
cd moteur
cargo build --release
./target/release/prime-girl --aide
```

The binary is `moteur/target/release/prime-girl`. The Rust dependencies are
downloaded by cargo from crates.io on the first build (list and licences in
[credits.md](credits.md)). The `fenetre` feature (on by default) is the
SDL front end; `cargo build --no-default-features` gives a headless engine
without SDL, used for automated runs (`--sans-fenetre`).

A plain `cargo build` leaves the paths of the build machine (cargo's
registry, the clone) in the binary's panic messages. Before giving a
binary to someone else, build it with those paths replaced, as the
Android script does:

```sh
RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$PWD=/src" cargo build --release
strings -a target/release/prime-girl | grep -c "$HOME"   # expect 0
```

On Windows, the default save folder is computed from `HOME`, which is
usually not set there: pass `--sauvegardes DIR` (untested).

## Tests

### Engine

```sh
cd moteur
cargo test --release
```

Without the game, the tests that need it print "test sauté" (skipped) and
pass. With the game:

| Variable | Value | Used by |
|---|---|---|
| `PG_JEU` | the game folder | most tests: decoding, semantics, modes, saves |
| `PG_SCR` | a `p_girl.scr` (default: `PG_JEU/p_girl.scr`) | `contre_python.rs`: the Rust decoder against the Python prototype, which it runs with `python3` |
| `PG_SCR_EN` | the patch's `p_girl.scr` (`en/p_girl.scr`) | tests on the translated script |
| `PG_REJEU_TSV` | a list written by `python3 -I outils/pg_texte.py rejeu GAME/p_girl.scr translation/ rejeu.tsv` | scene replay against the units each scene should display |

```sh
PG_JEU=GAME PG_SCR_EN=en/p_girl.scr PG_REJEU_TSV=rejeu.tsv cargo test --release
```

The tests read the game files and never write into the game folder.

### Tools

```sh
python3 -I outils/test_pg_texte.py
```

Unit tests of the text tool on small scripts and work files built in the
test (no game file needed): replay flow, menu options, export with an
archive, merging with and without it. With the game, the round trips of
[translation-patch.md](translation-patch.md#4-reinjection) can be rerun:

```sh
python3 -I outils/pg_script.py verifier GAME/p_girl.scr GAME
python3 -I outils/pg_texte.py essai GAME/p_girl.scr /tmp/identite.scr identite
python3 -I outils/pg_texte.py essai GAME/p_girl.scr /tmp/longueurs.scr longueurs --jeu GAME
```

## Android

Requirements:

| Tool | Version used | Notes |
|---|---|---|
| Android SDK | platform 35, build tools as Gradle asks | `ANDROID_HOME` must point to it |
| Android NDK | 28.0.13004108 | `ANDROID_NDK_HOME` must point to it |
| JDK | 17 | `JAVA_HOME` |
| CMake, Ninja | CMake 4.x, Ninja 1.x | to build SDL |
| rustup | with the `aarch64-linux-android` target | `rustup target add aarch64-linux-android`; the script puts rustup's proxies first in `PATH`, because a Rust installed without rustup has no Android target |
| cargo-ndk | 4.x | `cargo install cargo-ndk` |
| HarfBuzz `hb-subset` | any | only with `--police-japonaise` |
| Gradle | 8.10, through the wrapper | the wrapper jar is Gradle's own (SHA-256 `2db75c40…88448046`, as published for 8.10); Android Gradle plugin 8.7.3 |

Third-party sources, not in the repository:

1. **SDL 3.4.22 source archive**: put `SDL3-3.4.22.tar.gz` from
   [SDL's release page](https://github.com/libsdl-org/SDL/releases/tag/release-3.4.22)
   into `android/sources-tierces/`. The script checks its SHA-256
   (`60311d7e…3ec9427`) and refuses another file.
2. **A SoundFont** for the music, given with `--banque FILE.sf2`; the file
   `FILE-LICENSE.txt` must sit next to it and is copied into the APK. The
   app was tried with GeneralUser GS 2.0.3.
3. **Noto Sans CJK JP** (`NotoSansCJK-Regular.ttc`, SIL OFL 1.1), given
   with `--police-japonaise`: reduced with `hb-subset` to the characters of
   code page 932 (about 4 MB) and shipped as the fallback Japanese font for
   phones without a CJK system font.

Then:

```sh
export ANDROID_HOME=/path/to/android-sdk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/28.0.13004108
export JAVA_HOME=/path/to/jdk-17
android/compiler.sh --banque /path/GeneralUser-GS.sf2 \
                    --police-japonaise /path/NotoSansCJK-Regular.ttc
```

Options: `--sans-gradle` (stop after the native libraries),
`--hors-ligne` (run Gradle offline, once its cache is filled). The sound
bank and the fallback font, once copied, stay in
`android/app/src/main/assets/` (ignored by git) for later builds, so the
two options can be left out then.

What the script does:

1. extracts SDL and builds `libSDL3.so` for arm64-v8a, API 29, with the
   NDK's CMake toolchain;
2. builds `libmain.so` (the engine, crate `android/rust`) with
   `cargo ndk -t arm64-v8a -P 29`;
3. copies the sound bank, the font licences and the subset font into the
   app's assets;
4. runs Gradle (`assembleDebug`);
5. checks with `strings` that neither the home folder nor the user name
   of the build machine is left in `libmain.so`, `libSDL3.so` or any entry
   of the APK, and fails otherwise (build paths are remapped to neutral
   names with `--remap-path-prefix` and `-ffile-prefix-map`).

Output: `android/app/build/outputs/apk/debug/app-debug.apk`, arm64-v8a
only, Android 10 (API 29) or later, package `org.github.primegirl.port`.
It is signed with the Android debug key of the build machine, which Gradle
creates if needed: an APK built elsewhere cannot update it without
uninstalling first (saves are on shared storage and survive that). No
release signing is set up.

The launcher icon is Android's default icon
(`android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml`). A
resource folder `android/app/src/icone/res/`, ignored by git, is picked up
if it exists, for a personal icon.

The build script is a POSIX shell script; it uses `shasum` (part of Perl,
present on macOS and most Linux systems).
