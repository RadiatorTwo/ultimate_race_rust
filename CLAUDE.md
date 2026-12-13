# CLAUDE.md — Ultim@te Race Pro in Rust

Hand-over for future sessions. What is done and what is open: **PLAN.md** (keep it current).

## Goal

A native port of Ultim@te Race Pro (1998, Kalisto; MicroProse) with recomp_kit: the player's own EXE recompiled to native
code (Cranelift), Windows and DirectX in Rust (`win32` crate), playable on Windows and Linux.
Only code is shared; players supply their own game files. **Never commit anything derived
from the EXE** (translated code, extracted data). `game_files/` is git-ignored. Function
boundaries (`data/functions.json`) and our notes by address (`data/symbols.txt`) are fine.

## Rules

- Confirm before anything outward-facing or destructive (pushing, deleting).
- Clean Rust first, performance later.
- The GPU is never the limit with this old game: a low frame rate is CPU side (game code,
  our code, draw calls, driver). Measure (recomp_kit GUIDE 8a).
- Better than the original: glitches are fixed whether or not the original has them.
- **No environment variables, ever** (also not for scripted tests). They stay set until
  deleted by hand and every shell writes them differently. Temporary things (file paths,
  screenshots, scripted input, debug and comparison switches) are command-line arguments of
  the EXE. Permanent settings that do not come from the game belong in the port's own menu
  (registry). Cheat keys: Cargo feature `cheats`, never in a release. Never add an `env()`
  switch and never tell anyone to set an environment variable (recomp_kit GUIDE section 0).
- **Do not be lazy. Finish what was reported.** Done means every part of the report is fixed
  and checked (screenshot or test), not the first cause found. Example: "the vehicle is
  blurry and flickers in motion" is not done when the wheels are fixed and the body is
  ignored. What turns up along the way and belongs to the problem is investigated now, not
  mentioned in passing (unrelated finds go into PLAN.md). If something stays open, say so
  plainly with the reason. Never call a partial fix done.
- Replay recordings with exactly the settings they were made with.

## How it works

- The framework, copied from recomp_kit into `crates/` (`recomp`: discovery, lifter, JIT,
  runtime; `win32`: the Windows layer; `tools`: `rtools`). This project's own copy: change it
  freely, with a test for the lifter (`crates/recomp/tests/`). recomp_kit's docs/GUIDE.md is
  the way through a new port, docs/LESSONS.md the known traps. A fix that other games need
  too: also into recomp_kit (ask the user).
- `src/lib.rs`: `Identity` (names, paths, registry key, CD) and `impl Game` (functions,
  self-modifying code, hooks, extensions), `GAME`; `src/main.rs` runs it.
- `launcher/`: the launcher (recomp_kit's `crates/launcher`, a workspace of its own:
  `cargo build --release --manifest-path launcher/Cargo.toml`); `launcher/src/look.rs` its
  look, in the style of the game's menus (GUIDE 8g).
- `src/hooks.rs`: game functions replaced by Rust (`call_original` runs the game's own).
- `data/symbols.txt`: what we know about the game's functions and data, by address.
- Switches are command-line options of the EXE (`recomp::config::env` reads `--name=value`,
  or `--name` alone for 1; no environment variable is read): `--trace-api` every import call,
  `--trace-msg` window messages, `--watch` where the game is every 2 s, `--shot=file.png`
  screenshots, `--input="5000:click@320,240 8000:Enter"` scripted input, `--record=file.txt`
  records input, `--audio-out=file.wav` writes the sound as it is played, `--no-video`, `--window=1280x960`, `--count=file` calls per function. The
  EXE's path, if given, is the first argument that is not an option.

## Known facts about the game

- The EXE: `Ultim@te Race Pro.exe` of the US CD (MSVC, with .reloc; 4925 functions found
  without Ghidra). The CD image lies in `game_files/cd/` (cue + 2 tracks: track 1 data,
  track 2 one audio track, taken as Ogg Vorbis into `game_files/Music` at the first start).
  The game folder `ULTIM@TE RACE PRO` was taken out of the image with
  `rtools iso <track 1.bin> --extract game_files/cdroot` and moved to `game_files/`. Files
  lie on the CD as they are (no cabinets). `install_dir` (`C:\Microprose\Ultim@te Race Pro`)
  is a guess.
- Registry key `HKLM\Software\Microprose\Ultim@te Race Pro` (plain text in the EXE); the
  game has not read it so far.
- Files: `BIN\DATA.BIN` is an archive ("LIBSYSHEADER1.0", names like `MISCPICT/PLEASEWA.TGA`
  with their offsets). The game first tries the loose file next to the EXE, then the archive.
  It opens `D:\ULTIM@TE RACE PRO\ULTIM@TE RACE PRO.EXE` (the CD check, passes).
- Renderers: 3Dfx Glide (`GLIDE2X.DLL` by LoadLibrary/GetProcAddress: ours), Direct3D
  (execute buffers, not in the kit), PowerVR (`SGL.DLL`), software. It goes on to Glide only
  when `LoadLibraryA("SGL.DLL")` fails with error 1157 (Windows 9x's ERROR_DLL_NOT_FOUND):
  any other code means "PowerVR there but broken" (a message box).
- Menus: DirectDraw, 640x480 for the logos, then 800x600x16; mouse through GetCursorPos
  (scripted clicks are in 800x600 frame pixels). Pictures are TGA files loaded into 24-bit
  system-memory surfaces (`CreateSurface` with a 24-bit pixel format), then converted by the
  game to the 16-bit screen (555).
- Races: Glide 640x480, `grDrawPolygon` with vertices that carry the SDK's "snap"
  (x + 3 * 2^18, removed in `glide.rs` `unsnap`), W-buffer (mode 2, function 3), table fog
  (`guFogGenerateExp`), ~780 polygons a frame on the training track.
- Its own error messages go through 0x494040 (hooked: the text is logged as "game error").
- `rtools dis <exe> all` lists every function (~340 000 lines): grep it for an address.

## Next steps

See PLAN.md.
