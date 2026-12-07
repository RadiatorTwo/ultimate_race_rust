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
- [x] the menu answers to the mouse: `--input="33000:click@160,144 42000:click@694,550"`
  leads from the main menu (time trial) through "Choose a track" (training track) into a race
- [ ] keys in the menus

## 3. Playing

- [x] the first race starts and is drawn (Glide): track, car, start gate, sky, the overlay
  "Choose your transmission and accelerate"
- [ ] choose the transmission and drive (Up alone did nothing: find the keys)
- [ ] sound (the menu's music plays as a WAV from DATA.BIN; CD audio track 2 is asked for
  in the race), videos
- [ ] saving and loading (highscores, options)
- [ ] the whole game played through

## 4. Port

- [ ] setup from the CD or a CD image (`required`, `video_marker`)
- [ ] high resolution, widescreen, settings
- [ ] launcher in the game's look (`launcher/src/look.rs`)
- [ ] gamepad
- [ ] release (tag `v*`)

## Next session

1. In the race: choose the transmission (the two pictures: click? Left/Right?), accelerate,
   check the picture while driving (textures, fog, depth, the HUD).
2. Check the menus' look against the original (colours: 24-bit pictures converted by the
   game to 555).
3. The game's other Glide calls by GetProcAddress are all there now (checked against the
   EXE's strings); grHints, grTexDetailControl, grTexLodBiasValue do nothing.
4. Done 2026-12-07: the changes marked "kit" are in recomp_kit 850a1de (its own fix for held screenshots replaced ours).
5. Repository: github.com/RadiatorTwo/ultimate_race_rust (main).

## Learned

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
