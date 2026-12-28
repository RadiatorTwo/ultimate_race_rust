# PLAN — Ultim@te Race Pro

The way through: recomp_kit's docs/GUIDE.md. Tick off what is done, note what was learned.
Framework in `crates/`: recomp_kit 1b75d98 (2026-12-23), merged on 2026-12-24 with this port's own changes since 850a1de
(three-way, file by file). Ours and not in the kit: Glide beside the screen's columns and PowerVR's aspect (widescreen), the
registry written at every changed value (the kit writes when a changed key is closed).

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
- [x] sound (2026-12-13), checked with `--audio-out` (what is mixed, as a WAV): the intro's
  music (`INTRO/URACETOTALE.WAV` from DATA.BIN, 22 kHz stereo), the menu's music
  (`INTER/SONS/MENU1M.WAV`, a 4 s mono loop) and its clicks through DirectSound; in the race
  the CD's track 2 (taken at setup into `game_files/Music/track02.ogg`, played by MCI from the
  data track's end to track 2's end) with the engine and the other sounds. Fixed: the race
  was cut off at full scale up to 3 ms at a time (crackling): the CD track itself reaches
  full scale (80 009 samples), and the game's sounds came on top in one digital sum (a sound
  card added them after its converters). Now a limiter after the mix (`Limiter` in dsound.rs,
  2 ms lookahead, release 150 ms, test `limiter`): no sample at full scale left, peaks at 0.95;
  below that nothing changes (the menu's music the same). The intro's WAV is clipped in the
  original file already (6 749 samples). Not checked: the CD music's end (after 8 min the
  game gets MCI_NOTIFY and plays again?).
- [ ] videos
- [ ] saving and loading (highscores, options)
  - [x] best times lost after a restart (2026-12-15): the game keeps its settings and best
    times in the registry (HSZBuffer, written after each race by 0x4311f0, read at the start
    by 0x4310f0); our RegSetValueExA changed only memory, registry.txt was written at
    ExitProcess / TerminateProcess / RegFlushKey. A process that ended any other way (a fault,
    killed, closed by the system) lost what the game had saved since its start. Now (kit) every
    change goes to the disk at once, as on Windows (only a real change; written into
    registry.txt.new and renamed, so a kill while writing leaves the last file whole), test
    `registry_set_and_file`. Checked: value set by the game, process killed, value in the file.
    Loading checked: the saved best time (TRCK001, 1:48.77) is in the game's table after the
    start. Saving confirmed by the user in the game (2026-12-23).
- [x] a whole race: laps, finish, results screen, back to the menu (played by the user, 2026-12-23)
- [ ] the whole game played through

## 4. Port

- [ ] setup from the CD or a CD image (`required`, `video_marker`)
- [ ] high resolution, widescreen, settings
- [x] widescreen (Hor+, 2026-12-14, `src/wide.rs`, F10 Display "Widescreen", on by default):
  the race's view rectangle (0x4a05e0) 1 / k wider around the screen's middle (16:9: x -106
  to 746), focal length (0x48ac10) and HUD scale (0x786460) from the game's own width, so
  the height and sizes stay and the sides show more. kit: Glide `set_columns` (the game
  never calls grClipWindow) and the viewport reaching beside the screen's columns in `View::Hud` (GL cut everything outside
  it; `left` uniform), PowerVR (`pvr.rs`) takes the game's aspect too. Checked: 16:9 window,
  Glide, sides filled (seen by the user). Not checked yet: the other camera views, changing
  the window size or the setting in a race.
- [x] the HUD in widescreen (2026-12-28, `src/hud.rs`): the game places every part from the
  view's left edge, so all but the lap time stood too far left (speed, time left, map,
  position, messages, names above the cars, the choice of the transmission, whose buttons the
  mouse hit beside their picture). Each part now goes to its own edge or stays in
  the middle: the six functions that draw the HUD get their x moved, whole parts (map, radar,
  menus, names, results) by a side of their own, the table of texts by each entry's x.
  Checked by scripted runs: training and a race against the computer cars at 16:9 (Glide) and
  21:9 (PowerVR), 4:3 as before, the click on the manual transmission, WRONG WAY, TIME OVER,
  the demo, the finishing list. Not checked: a network game (its messages, the arena mode).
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
- [x] PowerVR renderer of its own (2026-12-09): `pvr.rs` draws SGL straight on OpenGL by the
  board's rules, no Glide in between (the first one went through `glide.rs` and lost the
  board's look: no global fog, no mipmap offset, wrong shading). The rules are from the
  published driver and the hardware simulator (`Source/simulat3`): per-pixel hidden surfaces,
  translucent passes (nearest surface of a pass only), smooth shading as one 5-bit hue times
  an interpolated intensity, translucency per triangle (16 steps, texel + triangle), global
  fog from the chip's depth (1/w * 0.01 * 2^31 >> density into 2^(-i/128)), vertex fog as a
  plane of 16 steps, the board's 16-bit texels, mipmaps only where the map has them, the
  level per pixel by area moved by n32MipmapOffset (this game -3: 1.5 levels sharper).
  Checked: training track start and driving (fog, trees, skid marks, shadow, HUD).
  Not the board's on purpose: the window's resolution, MSAA, 8-bit output (no 16-bit
  dithering).
- [ ] PowerVR: smooth highlights (SGLTT_HIGHLIGHT with Gouraud: the driver's FakeHighlight
  plane) are drawn as the first corner's flat highlight. This game does not use highlights.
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
- [x] speed of `pvr.rs` (2026-12-09), same measurement (1280x960, 4x MSAA): ~150-190 fps ->
  ~750-830, no waits left (game thread 1.3 ms a frame, the game's own code). (1) `target()`
  asked GL_MAX_SAMPLES every frame: a glGet waits for the driver's thread (~75 % of the game
  thread); now asked once. (2) 250-430 translucent passes a frame, each a depth/stencil blit,
  a depth pass and a colour pass: the present thread then waited on the GPU. All of them are
  one triangle or a quad as two: triangles that do not overlap on the screen (`disjoint` in
  sgl.rs, separating axes, test `disjoint_triangles`) are their pass's nearest surface
  wherever they are, so drawn straight against the opaque depth, and passes alike in a row
  as one draw (~15 a frame; GL blends in order). Other passes as before. (3) A look set only
  when it changes. Picture: the standing start against the build before differs in 214 dark
  pixels by 1 (car and shadow edges); the new path with a depth blit before each draw gives the
  old bytes: the driver's depth compression decides ties of coplanar surfaces (shadow on the
  road) a sample differently, not a change of the rules.
- [ ] Glide shader (kit): `main` declares `float cover`, which hides the uniform `cover`; the
  coverage mask (`cover_mask`, for `fill_holes`) is written from the texture's coverage, not
  from the blending as `flush` meant it. Found 2026-12-09, not changed (this port does not call
  `fill_holes`: its picture does not depend on it).
- [x] gamepad (2026-12-24). Race (`src/pad.rs`): the game asks for its 13 tasks each frame
  through 0x4a1b00 (control per task in 0x8d52c0, from the chosen mode's table in
  GeneralParameters + 0x116 / 0x14a / 0x17e); the hook adds the pad's answer as bound on the
  F10 menu's Gamepad page (registry `Pad...`): left stick and D-pad steer, RT/LT gas and brake
  (analog), RB/LB gears, A hand brake, Y view, X lights, Back pause; Track map and Display
  unbound; the stick by the game's own joystick curve (0x537aa0), dead zone `PadDeadZone`.
  A joystick control of the game's "joystick" mode gets no answer. Menus (`src/menu.rs`): the
  screen's controls (list at screen + 0x360, read at 0x433ff0) are `Game::menu`, so the
  kit's `menupad` moves the mouse from item to item and A clicks. kit: the focus frame was
  drawn as if the game's screen were 640x480 (`menupad::in_overlay`, `step` gets the screen's
  size; test). Checked by scripted pad: transmission choice, start, 116 km/h, steering,
  manual 1-2-1, hand brake, view, pause, binding B to Accelerate in F10 and driving with it,
  main menu to "Choose a track". Not checked: a real pad in the user's hands, Lights (nothing
  seen by day), the other menu screens (sliders, name entry: a pad cannot type).
  Stick far too sensitive (user, 2026-12-24; a first fix that only scaled the value did not
  help): measured (wheel angle car + 0xebc per call of 0x459910, 480 calls a second) a key
  held reaches its lock (0.10 at 29 m/s) in half a second, an analog value is there at once:
  the game takes a fourth of the way each call, whatever its length. And while car + 0xedc is
  set (0x459540; a state at steady speed) the lock is 0.45 at any speed, for keys too. Now
  `pad::steer` sets the angle itself after the game's function: the stick's part of a key's
  lock by the speed (never the 0.45), followed in time (two thirds in 60 ms). F10 "Steering
  sensitivity" (0...100% in steps of 5, `PadSensitivity`: an exponent on the game's curve, 3
  at 0, 1 at 80, 0.5 at 100; 60 by default). Measured: full stick 0.106 at 28 m/s, 0.35 of
  the stick 0.0355 at 29 m/s with + 0xedc set. Not yet felt by the user.
- [x] framework as recomp_kit 1b75d98 (2026-12-24). `Identity::version` is new. The Gamepad
  page's dead zone is the kit's now (`options::pad_dead_zone`, `dinput::pad_dead_zone`: one
  setting for the race, the menus and the game's own joystick; its choices are 0, 3, 5, 8, 10,
  12, 16, 20, a saved 1, 2 or 15 becomes 10), and `Pad::stick` is raw (gilrs took about 10%
  off by itself before, under ours). Checked: build, launcher, all tests, a scripted run into
  a race (widescreen, ~450 fps). Not felt with a pad by the user yet.
- [x] speed by the frame rate (issue #2, 2026-12-28): no full speed on a straight, a jump when
  steering. Two causes, both worse the more pictures a second:
  1. The player's car: a gripping tyre is set back to the road's speed every step, so the
     engine's push went by the step's length (10 ms at most; 1.6 ms at 600 fps). A sliding
     tyre is not set back: the jump. `drive.rs` (hook on 0x454810) gives the tyres the
     difference of a 10 ms step. Full throttle from a standstill, km/h after 12 s at 30 / 60 /
     120 / 250 / ~500 fps: before 190 / 185 / 179 / 132 / 94, now 191 / 191 / 191 / 192 / 192.
     Braking, starting again and grass alike too.
  2. The computer cars: the table of cars is built anew from network packets every frame, the
     speed in them cut off after 10 binary digits, so they stayed at 115 km/h from 250 fps on.
     `packet.rs` (hooks on 0x47f370, 0x47f1c0) gives our own packets' exact values back; the
     packets themselves are as before. Way of the seven cars after 100 s: before 4.31 ... 5.26
     km at 30 fps, 0.90 ... 3.77 at 250; now 4.48 ... 5.33 and 4.52 ... 5.35. They are 1 to 4%
     faster than the original at 30 fps, which cut off speed as well.
  Checked with scripted runs at five frame rates (Glide). Not checked: a network game, PowerVR
  (the same driving code), a drive by the user.
- [x] the cars' level of detail (2026-12-28, `src/lod.rs`): cars a few metres ahead became boxes.
  The game's own rule (0x47bb90): four models of ~170, 74, 50 and 35 faces, changed at 20, 25
  and 30 m, made for 640x480. Now the full model at every distance. A picture's lists held 4500
  faces, 3000 of them for cars and objects, the rest left out: with full cars 2485 at the castle's
  start, 2991 with PowerVR later on, so they are made twice as long (hook on 0x48ad10). Checked by
  scripted races against seven cars: canyon, desert, castle in both
  directions, city (Glide), castle (PowerVR), a second race in one run,
  one race with the night forced. Not checked: a network game.
- [x] the shadows of the other cars: only the nearest two had one with SHADOW LOW, and it appeared
  in plain sight. LOW now has the 8 of HIGH, all the game's table holds (shadow.rs, hook on
  0x4815c0); NONE as before. Checked by screenshots on several tracks (Glide) and one with
  PowerVR. In a network game with more than 8 cars the 8 nearest have one.
  By night (0x555f84 = 0) the same table holds the cars whose headlights light the road (1, 2 or
  4). Tried with all eight: the cars behind light everything around the player's car, the night
  looks like day; so left as the game has it.
  A "Night Race" (the track's WEATHERNIGHTTYPE 2) begins by day and gets dark after 120 s: the
  game's own way (0x406070), not a fault.
- [ ] from the kit, not used yet: wheels (`wheel.rs`: the steering axis learned, linear), the
  game's own DirectInput force feedback on the pad's motors (`force_feedback.rs`; this game
  makes effects: 0x4a0db0, 0x4a0fe0; not checked whether it reaches them now),
  `pads_as_one`, the `dist` profile of the template (CI builds with fat LTO already).
- [x] releases (tag `v*`): v0.1.0 (2026-12-09), v0.2.0 (2026-12-28), built by CI (Windows zip, Linux tar.gz)

## Next session

1. Done 2026-12-23: the whole race (laps, finish, results screen, back to the menu).
2. Check the menus' look against the original (colours: 24-bit pictures converted by the
   game to 555).
3. The game's other Glide calls by GetProcAddress are all there now (checked against the
   EXE's strings); grHints, grTexDetailControl, grTexLodBiasValue do nothing.
4. Done 2026-12-07: the changes marked "kit" are in recomp_kit 850a1de (its own fix for held screenshots replaced ours).
5. Repository: github.com/RadiatorTwo/ultimate_race_rust (main).

## Learned

- kit: `--audio-out=file.wav` writes what the mixer gives out (16-bit stereo at the device's
  rate; the header is brought up to date every second, so a killed run leaves a whole file),
  and the mixer's `Limiter` (CD music and DirectSound in one sum went over full scale). In
  recomp_kit 9f9aeb5.
- kit: PowerVR SGL (`sgl.rs`, the DLL) and its renderer (`pvr.rs`, OpenGL): declarations and
  rules from Imagination's MIT-licensed PowerVR-Series1 sources
  (github.com/powervr-graphics/PowerVR-Series1: Source/sgl.h 1.33, txmops.c for the texture
  format, dshade.c/dprocess.h/dtex.c for shading, translucency and vertex fog, pkisp.c and
  win32/dispml.asm for the depth, simulat3/hwsabren.c and texas.c for what the chip does with
  them: fog, texel expansion, blending). kit: `options::Row::launcher_only` (a row the F10
  menu leaves out). Neither is in recomp_kit yet.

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
