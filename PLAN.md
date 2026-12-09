# PLAN — Ultim@te Race Pro

The way through: recomp_kit's docs/GUIDE.md. Tick off what is done, note what was learned.
Framework in `crates/`: copied from recomp_kit b55fe76 2026-12-06, the same as its 850a1de (2026-12-07; this port's framework changes are in it).

## 1. Start

- [x] EXE's SHA-256 in `VERSIONS`, `Identity` filled in (title, exe, folder, registry key, CD label "UR Pro - US")
- [x] functions found: 4925 (`rtools missing`, without a Ghidra export)
- [x] every instruction supported: the 16-bit `pusha`/`popa` were missing (CPUID check at
  0x4d4630), now in the lifter with a test (`tests/misc.rs`, `pusha16`)
- [x] imports listed (175); the 23 missing implemented (see Learned)

## 2. Window and menu

- [x] the game opens its window
- [x] Kalisto logo, "Please wait", the main menu show (`--shot`)
- [x] the menu answers to the mouse: `--input="35000:click@160,144 44000:click@694,550"`
  leads from the main menu (time trial) through "Choose a track" (training track) into a race
  (the main menu shows at about 33 s; a click at 33000 sometimes comes too early)
- [x] keys in the menus: the game has none (arrows, Tab, Enter change nothing in the main
  menu); its menus are mouse only. A pad in the menus needs `Game::menu` (item positions per
  screen, `menupad`): with the gamepad (section 4).

## 3. Playing

- [x] the first race starts and is drawn (Glide): track, car, start gate, sky, the overlay
  "Choose your transmission and accelerate"
- [x] choose the transmission and drive: Left/Right choose automatic/manual on the overlay,
  accelerating starts the race. The game has three control modes ("Choose command", the
  steering wheel in the main menu, `click@487,394`): joystick, keyboard (Up accelerates),
  keyboard + joystick (Shift accelerates, the rest as keyboard). Its default is the third
  (0x43bc32 writes 2 to GeneralParameters + 0x1e, whatever joystick is there): so Up does
  nothing until keyboard is chosen. Q/W gear up/down, Ctrl handbrake, Enter view.
  Checked: automatic to 4th gear at 142 km/h, steering, manual N-1-2-3-4-3.
- [x] the picture while driving: textures, fog, sky, the HUD (gear, speed, lap time, map,
  fps) look right. The car's shadow is the ground's polygons under the car drawn darker
  (vertex colours ~88 instead of ~200, from the game): its hard edges follow the ground's
  triangles, not a Glide fault.
- [ ] sound (the menu's music plays as a WAV from DATA.BIN; CD audio track 2 is asked for
  in the race), videos
- [ ] saving and loading (highscores, options)
- [ ] the whole game played through

## 4. Port

- [ ] setup from the CD or a CD image (`required`, `video_marker`)
- [ ] high resolution, widescreen, settings
- [x] launcher in the game's look (`launcher/src/look.rs`): rust-brown brushed ground, teal
  metal frames, salmon outlined text, red chrome title, amber Play with a chequered flag, its
  own icon; all drawn in code. Tabs Game, Display (`Game::options`: fullscreen, resolution,
  anti-aliasing, textures, frame rate display; also F10 in the game), Saves.
- [x] PowerVR renderer (2026-12-08): SGL.DLL is ours (`crates/win32/src/platform/sgl.rs`), drawn
  through our Glide; glide2x.dll and sgl.dll are both there (a PC with both boards), and the
  game's own Detail Settings screen chooses ("3D Accelerator" box, GeneralParameters + 0xe6:
  0 PC, 1 D3D, 2 3DFX, 3 PVR, 4 ARC1). The launcher's Display tab has the same choice
  ("3D accelerator": 3dfx Voodoo, PowerVR, Software), written into that value
  (`renderer()` in src/lib.rs, `tests/renderer.rs`); launcher only (kit: `Row::launcher_only`),
  as the running game keeps the value in memory and saves it over ours. Before the game's first
  start there is no value: the choice waits in the port's value "Accelerator" and goes into the
game's settings when the game first builds its video mode (hook on 0x43c530, `hooks.rs`
`video_mode`; the game saved its first settings with the board it found, so they are changed
too). Checked: first start with PowerVR chosen, and the start after it, both PowerVR. Checked:
  640x480 and 800x600, textures (the game's own preprocessed maps from disk: 16-bit, twiddled),
  HUD, skid marks, translucency, the transmission overlay, Escape + F1 back to the track screen
  and a second race. D3D (execute buffers) and ARC1 are not done.
- [ ] PowerVR: the board's global fog (context bFogOn, density 6 in this game) is not drawn,
  only the vertex fog (specular alpha). Its formula is in the chip (fog register + 128-entry
  table of 2^(-i/128)), not in the published SGL sources: the depth's scale is unknown. It
  matters little here: the game's fog colour is its dark blue sky colour and the vertex fog
  covers the opaque scene; the far translucent trees are not fogged.
- [x] speed (GUIDE 8a, 2026-12-09), training track, 1280x960, 8x MSAA: PowerVR ~190 fps ->
  ~660-720, 3dfx ~450 -> ~630-760 (`--sample`, no waits left). (1) The game runs under the x87
  control word 0xe3f all the time (53 bits, truncating): every operation went to
  `rt_fpu_round` (~10 million calls a second, 45 % of the game thread). Now inline
  (`chop53` in lift/x87.rs: the double nearest the result, one step toward zero by the sign
  of its error; stores to floats round by the rounding control alone), test `x87_chop53`.
  (2) Glide: the game switches between opaque and translucent ~200 times a picture; each
  switch ended the batch, and SwapBuffers then waited ~1.3 ms for the driver. A change of the
  blending alone now starts a part of the batch (`parts` in glide.rs: one upload, the rest of
  the state set once): swap ~40 us. Picture checked unchanged against the build before (same
  game folder: same bytes but for 6 off by one, as between two runs of one build). (3) LTO
  thin in the release profile; the sampler's CONTEXT 16-byte aligned (under LTO
  GetThreadContext failed with ERROR_NOACCESS).
  Left: the game's own code (by instruction flat; its Glide scene function 0x475bb0 ~20 %,
  PowerVR 0x478410 ~13 %). More only by rebuilding those functions in Rust (GUIDE 8a point 4).
- [ ] Glide shader (kit): `main` declares `float cover`, which hides the uniform `cover`; the
  coverage mask (`cover_mask`, for `fill_holes`) is written from the texture's coverage, not
  from the blending as `flush` meant it. Found 2026-12-09, not changed (this port does not call
  `fill_holes`: its picture does not depend on it).
- [ ] gamepad
- [x] release (tag `v*`): v0.1.0 (2026-12-09), built by CI (Windows zip, Linux tar.gz)

## Next session

1. The whole race (laps, finish, results screen, back to the menu).
2. Check the menus' look against the original (colours: 24-bit pictures converted by the
   game to 555).
3. The game's other Glide calls by GetProcAddress are all there now (checked against the
   EXE's strings); grHints, grTexDetailControl, grTexLodBiasValue do nothing.
4. Done 2026-12-07: the changes marked "kit" are in recomp_kit 850a1de (its own fix for held screenshots replaced ours).
5. Repository: github.com/RadiatorTwo/ultimate_race_rust (main).

## Learned

- kit: PowerVR SGL (`sgl.rs`): declarations from Imagination's MIT-licensed PowerVR-Series1
  sources (github.com/powervr-graphics/PowerVR-Series1, Source/sgl.h 1.33, txmops.c for the
  preprocessed texture format). The SGL functions call our Glide's own functions with their
  arguments on the guest stack (`glide::function`); textures go to Glide as ARGB_8888 (0x12,
  added to `glide.rs`). kit: `options::Row::launcher_only` (a row the F10 menu leaves out).
  Neither is in recomp_kit yet.

- kit: the 16-bit `pusha`/`popa` (0x66 prefix) were unsupported; added to `lift.rs` with a
  test.
- kit: missing imports added to the framework copy: RegCreateKeyA, RegDeleteKeyA,
  GetProfileStringA, GetPriorityClass, ReadProcessMemory, SearchPathA, CreateFileMappingA /
  MapViewOfFile / UnmapViewOfFile (from black_white_recomp), WinExec, CharToOemA,
  CreateAcceleratorTableA, DestroyAcceleratorTable, EnumWindows, LoadCursorFromFileA,
  SetClassLongA, CreateDialogParamA (no modeless dialogs: returns 0; the game's two callers
  go on without), GetUpdateRgn (always NULLREGION), InvalidateRgn, ValidateRgn,
  CreateRectRgn, GetRegionData, joyConfigChanged.
- kit: LoadLibraryA of a missing DLL now sets error 1157 (Windows 9x) instead of 126 (NT).
  The game tells "driver missing" from "driver broken" by it.
- kit: DirectDraw surfaces of 24 and 32 bits (as asked by DDSD_PIXELFORMAT) are kept as
  such, with their masks in the pixel format; Blt converts between 16, 24 and 32 bits. Before,
  every surface became 16 bits and the game failed with "Cannot Remap BMAP" (its 24-bit
  TGA picture in a surface it then found to be 16 bits).
- kit: Glide `grDrawPolygon`, `grDrawPlanarPolygon`, `grAADrawPolygon` (fans of indexed
  vertices), `guFogGenerateExp`, and the "snap" games add to screen coordinates
  (x + 3 * 2^18) taken off (`unsnap`): without it every polygon lay far off screen.
- kit: `--shot` missed the last picture of a screen that then stands still (shots at most
  every 0.5 s): the window's thread now takes an owed shot when pumping.
- Finding where a game error comes from: the game's handler 0x494040 gets the message text
  in ecx (hook logs it); the formats of its bitmaps are flags (2: 8 bits, 4: 555, 0x10: 565,
  0x20: 24 bits, 0x40: 32 bits, 0x80 ..., see 0x4d65d0).
