# PRIME GIRL

Play the 2001 Japanese visual novel **PRIME GIRL** (Falstaff / TRIFACT) on a
phone or a modern computer, in Japanese or in English, using **your own copy
of the game**. This repository holds a new engine written from scratch in
Rust, an Android app around it, and an English translation of the game (the
first we know of), published as text with the tools that apply it to your copy.

> **Content warning.** PRIME GIRL is an adult game (18+), released in 2001
> for Windows, in Japanese only, and never released outside Japan. The
> English translation covers the whole game, including its sex scenes,
> some of which depict sexual violence. All the characters involved are
> adults ([characters](docs/the-game.md#characters)). It is not meant for
> minors.
>
> The English of these scenes is not in the plain-text files but in
> [`translation/adult-scenes.zip`](translation/README.md#the-adult-scenes-archive),
> which the build tool merges by default and can leave out. The
> translation is published to preserve a forgotten work.

> **Unofficial fan project, not affiliated with or endorsed by Falstaff,
> TRIFACT or any rights holder.** This repository contains no file of the
> game: no script, image, sound, music, movie or executable, and no picture
> of the game. The engine reads the files of a copy you own, as they are,
> and never modifies them. No APK and no game file is provided, and none
> will be sent on request.

**Platforms:** Android (arm64, Android 10 or later) and macOS. Linux and
Windows builds are expected to work but have not been tried. iOS: not done.

Game page on VNDB: [v16597](https://vndb.org/v16597). VNDB lists one
release only, the Japanese Windows CD of 26 October 2001, and **no English
release** (checked on 14 December 2026). The game has been out of print for
many years and has no digital edition listed on VNDB, so it can only be
found second-hand; this project does not link to any copy.

## Contents

- [Getting started](#getting-started)
- [What you need to provide](#what-you-need-to-provide)
- [Building](#building)
- [The English translation](#the-english-translation)
- [Documentation](#documentation)
- [Known limitations](#known-limitations)
- [Requests and feedback](#requests-and-feedback)
- [Credits and licences](#credits-and-licences)
- [How the work was done](#how-the-work-was-done)

## Getting started

There is no ready-made APK: you build the engine (and the app) once, build
the English patch from your own game files, then play. In short:

1. Install the game on a Windows machine, or copy an existing installation,
   and make sure `P_GIRL.EXE` is **version 1.01**.
2. Build the English patch folder from your copy:
   `python3 -I outils/pg_construire.py --jeu GAME --sortie en --polices FONTS`
   (`--sans-images` instead of `--polices` if you do not want the remade
   text images).
3. **Computer:** `cd moteur && cargo build --release`, then
   `./target/release/prime-girl GAME --correctif ../en --banque BANK.sf2`.
4. **Android:** `android/compiler.sh --banque BANK.sf2 --police-japonaise
   NotoSansCJK-Regular.ttc`, copy the game files to `PrimeGirl/` and the
   patch to `PrimeGirl/en/` on the phone, install the APK, open it and allow
   "all files access".

The step-by-step guide, with the exact file list, saves and a
troubleshooting table, is [docs/getting-started.md](docs/getting-started.md).

## What you need to provide

From your installed copy of the game (version 1.01 of the executable):

```text
p_girl.scr  p_girl.dat  p_girl.se  p_girl.vc  P_GIRL.EXE
PGOP.mpg    PGED.mpg    bgm*.mid   (bgm01.mid … bgm15.mid, bgm16D.mid)
```

`P_GIRL.EXE` is never run: the engine reads a few tables from it (the map,
some strings) after checking that it is version 1.01. For the music you
also need a General MIDI SoundFont (`.sf2`); the guide names the one the
Android app bundles. Details: [docs/the-game.md](docs/the-game.md).

## Building

Building was done on macOS (Apple silicon) only.

- **Computer:** Rust (edition 2024) and SDL 3 with its `pkg-config` file.
  `cargo build --release` in `moteur/`; `cargo test` runs the tests (those
  that need the game read its folder from `PG_JEU`, and are skipped
  without it).
- **Android:** Android SDK and NDK 28, JDK 17, CMake, Ninja, `rustup` with
  the `aarch64-linux-android` target, `cargo-ndk`, and the SDL 3.4.22
  source archive; `android/compiler.sh` builds SDL, the Rust library and
  the APK, and fails if a path of the build machine is left in the
  binaries.

Exact steps and versions: [docs/building.md](docs/building.md).

## The English translation

The translation is published **as text, without the Japanese**:
[`translation/`](translation/README.md) holds every one of the 11 610 text
units of the script (identifier, speaker, English), 1 480 of them in the
archive `adult-scenes.zip`; the strings of the
executable, the English labels of the remade text images, and a bilingual
glossary. The patch the engine reads is built on your machine from your own
game files and that text, by `outils/pg_construire.py`, which merges the
archive by default (`--sans-archive` leaves those scenes in Japanese).

It was translated by an AI assistant and reviewed against the Japanese by
a second, independent AI pass; the author does not read Japanese and
reviews the English by samples and in play. The method, how much was
reviewed and the known limits are in
[docs/translation.md](docs/translation.md); the choices (suffixes, names,
recurring terms) in [docs/translation-choices.md](docs/translation-choices.md).
Corrections are welcome: quote the line's identifier and say what the
original means.

## Documentation

[docs/README.md](docs/README.md) is the table of contents. The main pages:

- [Getting started](docs/getting-started.md), [Building](docs/building.md),
  [Android](docs/android.md)
- [The game](docs/the-game.md): edition, files, saves, content
- [The original engine](docs/original-engine.md) and its
  [file formats](docs/file-formats.md)
- [How the engine was rebuilt](docs/reconstruction.md) and the
  [decision log](docs/decisions.md)
- [The translation](docs/translation.md), its
  [choices](docs/translation-choices.md) and the
  [patch, technical side](docs/translation-patch.md)
- [What is verified, what is not](docs/status.md)
- [Credits and licences](docs/credits.md)

The source code (identifiers and comments) and the command-line messages of
the engine and tools are in French; the folder names are French too
(`moteur` = engine, `outils` = tools). The documentation is in English.

## Known limitations

- **The original game has never been run** by this project. Everything the
  engine does comes from reading the executable and the script; nothing was
  compared on screen with the original.
- On Android, everything was checked on an emulator set up like a foldable
  phone; on the author's phone the app has been installed and played for a
  first session, but sound, folding and the outer screen were not checked
  there.
- Only version 1.01 of `P_GIRL.EXE` is supported.
- Seven props in the gallery, shop signs in backgrounds and logos keep their
  Japanese text.
- The player tools are Python prototypes (numpy and Pillow for the images);
  the planned single Rust tool is not written.
- APKs built from this repository are signed with a debug key and have
  Android's default icon.
- The English of the adult scenes cannot be read on the repository's web
  pages: it is in `translation/adult-scenes.zip`, merged when the patch is
  built.

Full list: [docs/status.md](docs/status.md).

## Requests and feedback

This is a hobby project, done in spare time, with no promise of support.

- **Something does not work**: open an issue and say which copy of the game
  you have (the size of `P_GIRL.EXE` is enough to tell the version), your
  system or phone and Android version, and what you see.
- **A translation error**: open an issue or a pull request with the unit's
  identifier (for example `007dc_00001`), the current English, and what the
  original means.
- **Another platform** (iOS, Windows, Linux builds): open an issue. The
  engine is plain Rust on SDL 3, and other targets can be looked at if
  there is interest.
- **Another visual novel** you would like to play on a phone: requests are
  welcome as issues too. Whether it is feasible depends on the game's
  engine.
- **Rights holders**: to have something removed from this repository, open
  an issue saying what and why; it will be handled promptly. If an official
  English release of PRIME GIRL is announced, the translation will be
  withdrawn.

Please do not post game files, download links or keys in issues. This
project provides no APK and no game file, and will not send any on request.

## Credits and licences

- **PRIME GIRL** is a work of Falstaff, published by TRIFACT (2001). All
  rights to the game, its story, art, music and voices belong to their
  owners. PRIME GIRL and its logo are named here only to identify the game
  this engine runs.
- Third-party components: SDL 3 (zlib), Rust crates (MIT, Apache-2.0,
  BSD-3-Clause, MPL-2.0 for Symphonia, zlib), the Arimo font (SIL OFL 1.1,
  in `moteur/polices/`), and, for an Android build, the GeneralUser GS
  SoundFont and a subset of Noto Sans CJK JP (SIL OFL 1.1) that you provide.
  Each one, what it does and what a build embeds:
  [docs/credits.md](docs/credits.md).
- This project's code (engine, Android app, tools) and documentation:
  [MIT licence](LICENSE) (see [decision D29](docs/decisions.md#d29-licence)).
- Not covered by that licence: the English translation in `translation/`,
  which derives from the game's script, whose rights remain with their
  holders (it is published for preservation, without any licence granted,
  and will be withdrawn at the request of a rights holder); the game, its
  files and anything you build from them; and the third-party components,
  which keep their own licences.

## How the work was done

This is a personal hobby project. Its author chose the game, provided the
game files and made the decisions recorded as the author's in
[docs/decisions.md](docs/decisions.md) and
[docs/translation-choices.md](docs/translation-choices.md) (among them the
English font, the music bank after listening to excerpts, and the
translation's suffixes and names), and reported the first defect found
when playing the port on a phone. An AI assistant did the reverse
engineering, wrote the engine, the app, the tools, the translation and
the documentation, under the author's direction; a second, independent
AI pass reviewed the engine's key conclusions and the translation
against the Japanese. Every page says what was verified and what was not.
