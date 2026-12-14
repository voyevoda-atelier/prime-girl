# PRIME GIRL: documentation

This folder explains how a forgotten 2001 visual novel was made playable
again on a phone and on a modern computer, and translated into English:
what the original engine does, how it was rebuilt in Rust, what was
decided along the way and why, and how the translation was made. It is
written for players who want to play the game, for people who want to
port or translate another old game, and for anyone curious about how these
games work.

Nothing here is taken from the game beyond the names of commands, fields
and files, a few short Japanese quotations commented in
[translation-choices.md](translation-choices.md), and the addresses of
functions and tables in its executable (given so that others can check the
reading; see [decision D31](decisions.md#d31-publishing-executable-addresses-and-image-ranks)).
The original game was never run: what is said about it comes from reading
its executable and script, and each page marks what is inferred or unknown.

> Adult content: see the warning at the top of the [README](../README.md).

## Why

PRIME GIRL (Falstaff / TRIFACT, 2001, [VNDB v16597](https://vndb.org/v16597))
is a Japanese-only adult visual novel that was never re-released or
translated, on an in-house engine that nothing else could read. A
visual novel is almost all reading, which suits a phone; the phone is, for
the author, the best format for one. Rewriting the engine was the only way
to run the game's own files there without emulating Windows, and the same
work made a proper English text layout possible.

The author has been a full-stack developer for about ten years and has very
little free time; working with an AI assistant is what makes hobby
projects like this one possible. A second aim is to make lesser-known works
readable through AI-assisted translations, with their method and limits
stated. Everything is published so that others can use it and build on it:
issues and pull requests are welcome.

## Playing

- [Getting started](getting-started.md): from this repository and your own
  copy of the game to the game running, step by step.
- [The game](the-game.md): what it is, the edition the port targets, files
  to provide, saves, content.
- [Building](building.md): engine, tests, Android app.
- [Android](android.md): files on the phone, touch controls, saves.

## The engine

| Page | For whom | Contents |
|---|---|---|
| [original-engine.md](original-engine.md) | anyone curious about the 2001 engine | how the original "Driver" engine works: script machine, text window, keywords, choices, calendar and map, backgrounds, characters, effects, sound, movies, menus, saves, completion rank, title modes, quirks, unknowns |
| [file-formats.md](file-formats.md) | tool writers | byte-level formats: archives and their image layout, the script (inversion, header, elements, values, every command), MIDI and movies, tables inside the executable, the original save file, our save files, the patch folder |
| [reconstruction.md](reconstruction.md) | programmers | how the engine was reverse engineered and rebuilt, the Rust engine's architecture, how it was shown to behave right without the original, the Android port, the tools |
| [decisions.md](decisions.md) | everyone | every significant choice, with its reason and who made it |

## The translation

| Page | Contents |
|---|---|
| [translation.md](translation.md) | method, how much was reviewed, limits, the adult scenes archive, status of the published text |
| [translation-choices.md](translation-choices.md) | suffixes, registers, names, recurring terms, with short commented quotations |
| [translation-patch.md](translation-patch.md) | extraction, units, what a translation must keep, reinjection and its checks, text width, executable strings, text images, building the patch |
| [../translation/README.md](../translation/README.md) | the published files and their format |

## State

- [What is verified, what is not](status.md), with the known limitations.
- [Credits and licences](credits.md).

## How the work was done

The port and the translation were done on 13 and 14 December 2026 as a
personal hobby project. Its author chose the game, provided the game
files, made the decisions recorded as the author's in
[decisions.md](decisions.md) and [translation-choices.md](translation-choices.md)
(among them the font of the English text after comparing screenshots, the
sound bank after listening to excerpts, the translation's suffixes and
names, some names read by ear from the voices, and the icon of the
author's own build), and played the port on a phone, where the first
defect was reported. An AI assistant did the reverse engineering and wrote
the engine, the app, the tools, the translation and these pages, under the
author's direction; separate AI passes reviewed the main technical
conclusions and the whole translation against the Japanese, without seeing
the reasoning they checked. The author does not read Japanese and reviews
the English by samples and in play.

Everything on Android was first checked on an emulator set up like the
author's foldable phone; what was and was not checked on the phone itself
is in [status.md](status.md).

The source code (identifiers, comments) and the command-line messages are
in French, the working language of the project; the documentation is in
English.
