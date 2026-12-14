# Credits and licences

## The game

**PRIME GIRL** was developed by Falstaff and published by TRIFACT in 2001
([VNDB v16597](https://vndb.org/v16597)). All rights to the game, its
story, art, music, voices and program belong to their owners. This project
is not affiliated with them. PRIME GIRL and its logo are named only to
identify the game this engine runs.

## This project

The engine, the Android wrapper, the tools, the documentation and the
English translation were written for this project. The code and the
documentation are under the [MIT licence](../LICENSE)
([decision D29](decisions.md#d29-licence)); the `LICENSE` file holds the
MIT text only. Not covered: the translation, which derives from the game's
script, whose rights remain with their holders (it is published for
preservation, without any licence granted, and will be withdrawn at the
request of a rights holder); the game, its files and anything built from
them; and the third-party components below, which keep their own
licences.

## Third-party components

What is in this repository, and what a build contains.

### In the repository

| Component | Where | Licence |
|---|---|---|
| **Arimo** font by Steve Matteson (Google Fonts repository, `ofl/arimo`) | `moteur/polices/Arimo[wght].ttf`, embedded in the engine binary | SIL Open Font License 1.1, `moteur/polices/OFL.txt` |
| Gradle wrapper | `android/gradlew`, `android/gradle/wrapper/` | Apache License 2.0 (jar identical to the one Gradle publishes for 8.10) |
| Noto Sans CJK licence text | `android/licences/NotoSansCJK-OFL.txt` | SIL OFL 1.1 (the text of the licence of a font you provide) |

### Compiled into the engine (Rust crates, from crates.io)

| Crate | Version | Licence | Use |
|---|---|---|---|
| `sdl3-sys` | 0.7.4 | Zlib | bindings to SDL 3 |
| `rustysynth` (Nobuaki Tanaka) | 1.3.8 | MIT | MIDI synthesis with a SoundFont |
| `plmpeg` | 0.1.0 | BSD-3-Clause AND MIT | MPEG-1 video (a Rust port of PL_MPEG) |
| `symphonia`, `symphonia-core`, `symphonia-bundle-mp3`, `symphonia-metadata` | 0.6.1 | MPL-2.0 | MP3 voices and the movies' MPEG audio |
| `ab_glyph`, `ab_glyph_rasterizer`, `owned_ttf_parser` | 0.2.33, 0.1.10, 0.25.3 | Apache-2.0 | font rendering |
| `ttf-parser` | 0.25.1 | MIT OR Apache-2.0 | font parsing |
| `png` | 0.18.1 | MIT OR Apache-2.0 | PNG images |
| `encoding_rs` | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause | Shift-JIS text |
| `flate2`, `miniz_oxide`, `fdeflate`, `crc32fast`, `adler2`, `simd-adler32` | | MIT, Apache-2.0, Zlib or 0BSD (each crate's own terms; `adler2`: 0BSD OR MIT OR Apache-2.0) | compression for PNG |
| `bitflags`, `bytemuck`, `cfg-if`, `lazy_static`, `log`, `num-complex`, `num-traits`, `regex-lite`, `scopeguard`, `simdutf8`, `smallvec`, `multiversion_no_op` | | MIT OR Apache-2.0 (`bytemuck` also Zlib) | support |

Exact versions are pinned in `moteur/Cargo.lock` and
`android/rust/Cargo.lock`.

### Built by `android/compiler.sh` from sources you provide

| Component | Licence | In the APK |
|---|---|---|
| **SDL 3.4.22** (`libSDL3.so` and its Java classes) | zlib | yes |
| **GeneralUser GS 2.0.3** SoundFont by S. Christian Collins ([site](https://schristiancollins.com/generaluser.php)), or another bank of your choice | its own licence (use without restriction, including in software projects, and modification; the licence file is copied next to the bank in the APK) | yes, about 32 MB |
| **Noto Sans CJK JP** by Adobe and Google, reduced to code page 932 | SIL OFL 1.1 (copied into the APK; the subset keeps the font's names, which do not use the reserved name "Source") | yes, about 4 MB |

### Used by the tools, not shipped

| Component | Licence | Use |
|---|---|---|
| Liberation Serif 2.1.5 (Red Hat) | SIL OFL 1.1 | text images: title cards, GAME INFO |
| Liberation Sans Narrow 1.07.5 (Red Hat) | Liberation Fonts licence (GPL v2 with a font exception) | text images |
| Caveat, Kaushan Script, Yuji Boku (Google Fonts repository) | SIL OFL 1.1 | handwritten greeting cards |
| numpy, Pillow | BSD-3-Clause, MIT-CMU | image tool |
| Ghidra (NSA) | Apache License 2.0 | decompiling the original executable (the two helper scripts in `ghidra/scripts/` are this project's) |

## Licence texts in a binary

The MIT, Apache-2.0, BSD and zlib licences ask for their notice to go with
binary copies, and MPL-2.0 asks to say where the source of Symphonia can be
found. This project publishes no binary. Anyone who distributes an APK or
an engine binary built from it should ship these notices with it: the APK
built today carries the licences of the fonts and of the sound bank, not
yet those of the Rust crates and SDL.
