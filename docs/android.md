# Android

What the Android app is, where it looks for the game, how it is
controlled, and how its saves are kept safe. Building it is in
[building.md](building.md#android); the internals (activities, lifecycle,
SDL) in [reconstruction.md](reconstruction.md#4-android).

Everything on this page was checked on an Android emulator set up like a
foldable phone (inner screen 2448 × 1848, 420 dpi, Android 17, arm64),
with the outer screen simulated by changing the display size. On a real
foldable phone the app has been installed and played for a first session
by the author; sound, folding and the outer screen have not been checked
there (see [status.md](status.md)).

## The app

- Package `org.github.primegirl.port`, arm64-v8a, Android 10 (API 29) or
  later, about 41 MB (32 MB of it the sound bank).
- `libmain.so` is the same engine as on a computer (the desktop launcher
  compiled as a library), on SDL 3.4.22 (`libSDL3.so`).
- Landscape, immersive full screen, 60 Hz requested. The 640 × 480 picture
  is scaled to the screen with bands at the sides (about ×3.8 on the inner
  screen of the phone used, ×2.6 on the outer one).
- No network permission. The only permission is "all files access", to
  read the game and write the saves on shared storage.

## Files on the phone

```text
/sdcard/PrimeGirl/            your game files (never modified)
/sdcard/PrimeGirl/en/         English patch (optional): p_girl.scr, p_girl-40.scr,
                              chaines.tsv, images/
/sdcard/PrimeGirl/save/       saves, written by the app
/sdcard/PrimeGirl/*.sf2       optional: your own SoundFont, used instead of the bundled one
/sdcard/PrimeGirl/options.txt optional: engine options, one or more per line
```

The app writes nothing else into `PrimeGirl/`. On start, `StartActivity`
checks the permission (and opens the settings screen if it is missing),
then checks that `p_girl.scr`, `p_girl.dat`, `p_girl.se`, `p_girl.vc` and
`P_GIRL.EXE` are present, and lists what is missing on a plain screen.

Fonts: the English text uses Arimo, built into `libmain.so`. Japanese text
(the original script, the bracket characters around names) uses the
phone's CJK font if there is one (`/system/fonts/NotoSansCJK-Regular.ttc`),
else the subset of Noto Sans CJK JP shipped in the APK.

## Controls

| Gesture | Effect |
|---|---|
| Tap | left click |
| Tap in the top band | menu bar (LOAD, SAVE, OPTION, VOLUME, GAME INFO, TITLE, close); a tap elsewhere closes it |
| Long press (0.5 s), in play | right click: hides the text window |
| Vertical drag in the LOG | scroll (finger down: older lines) |
| Vertical drag on a gallery picture | scroll a picture larger than the screen |
| Two fingers held | skip (like Ctrl held), as long as they stay down |
| Back | closes the open menu; in a title mode goes up one level (picture or replayed scene → list, list → title); otherwise asks to quit |
| Long press on a title-mode list | back to the title (the original's right click) |
| TITLE (bar) | back to the title after a confirmation (touch only; the original asks nothing) |

On touch, the bar only appears on a tap (there is no hover), its buttons
cover its whole height, and the minimise and full-screen buttons are
hidden. A tap in the band over one of the two map places that start under
it picks the place instead of opening the bar. While the bar or a menu is
open, the game and its clock stop, so a timed choice cannot expire behind
a menu. Small buttons (OK, Cancel, arrows) have touch areas of at least
48 × 24 game pixels. OPTION still shows the screen-mode setting, which has
no effect on a phone.

## Saves

- `PrimeGirl/save/` holds `emplacement-01.txt` … `emplacement-16.txt`
  (slots), `systeme.txt` (pictures, scenes and lines seen, endings,
  settings) and its copy `systeme.bak`. They survive uninstalling the app
  and can be copied like any file.
- Every file is written to a temporary name, flushed to storage, then
  renamed; a slot ends with a `fin` line and every value is checked when
  read. An incomplete or damaged slot is shown as "(damaged save file)" in
  LOAD and never loaded.
- If `systeme.txt` is damaged it is renamed `systeme-abime-N.txt` (never
  overwritten) and `systeme.bak` is read instead; if neither can be used, a
  message says so at start-up. If one of them exists but cannot be read
  (permissions, storage error), the app says so and stops writing progress
  for the session rather than overwrite it.
- `systeme.bak` is rewritten only after `systeme.txt` reads back
  correctly. If it held more seen pictures, scenes or lines than the game
  in memory, it is first kept as `systeme-ancien-N.txt`.
- Global data is written as soon as the app goes to the background:
  Android may kill it afterwards without losing progress.
- Saves of an earlier build of the app, kept in its private storage, are
  moved to `save/` on first start; a file already in `save/` is never
  overwritten.
- After copying saves with `adb push`, run `adb shell sync` before
  unplugging or switching off: on the emulator, files pushed just before a
  hard stop came back empty.

## Measured on the emulator

Paused on a choice: 6.6 to 8% of one CPU core, 146 MB of memory (PSS). No
error from the app in the log. Nine brutal stops (forced stop, then the
emulator killed without flushing) at rest, right after a save, right after
going to the background and during a write never left an empty or partial
file; a stop 0.6 s after a choice lost that choice and kept the previous
progress whole.
