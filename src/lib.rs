//! Ultim@te Race Pro recompiled to native code with recomp_kit: who the game is and where it goes beyond
//! plain Windows. The program (main.rs) runs it; the launcher (launcher/) shows its settings.

pub mod drive;
pub mod hooks;
pub mod hud;
pub mod lod;
pub mod menu;
pub mod packet;
pub mod pad;
pub mod shadow;
pub mod wide;

use recomp::smc::SmcSpec;
use recomp::ver::Version;
use win32::{Game, Identity};

/// The versions of the game's EXE this port knows; the first is the reference version: every
/// address in this crate (hooks, symbols.txt) is one of its addresses (`Us(0x...)`).
static VERSIONS: [Version; 1] = [Version {
    sha256: "1c56b4fff0fe9ec227b9215b73f2219c49e5e9a46b6d6b1e1bcba8bb100d0037",
    name: "US",
    map: None,
}];

static ID: Identity = Identity {
    title: "Ultim@te Race Pro",
    version: env!("CARGO_PKG_VERSION"),
    exe: "Ultim@te Race Pro.exe",
    versions: &VERSIONS,
    // where the original installer put the game (GetModuleFileName answers with it)
    install_dir: r"C:\Microprose\Ultim@te Race Pro",
    // the game folder's name in game_files and on the CD
    folder: "ULTIM@TE RACE PRO",
    cd_folder: Some("ULTIM@TE RACE PRO"),
    // the CD's volume label (the serial is made up)
    cd: Some(("UR Pro - US", 0x1998_0302)),
    computer_name: "PC",
    // the key is plain text in the EXE (0x541e38 in the file)
    registry_key: r"HKEY_LOCAL_MACHINE\Software\Microprose\Ultim@te Race Pro",
    registry_seed: &[],
    // files and folders next to the EXE without which the game cannot start: the CD's game
    // folder (all but its uninstaller), copied from the image
    required: &[
        "BIN",
        "BNK",
        "Bmps",
        "CSIPS.TBS",
        "DEC",
        "EReg",
        "LOBBYSETUP.DLL",
        "MPLAYER",
        "REPLAY",
        "TSD32.DLL",
        "inter",
    ],
    // other files kept in the game folder (saves, the game's own settings)
    game_files: &[],
    // a file in the CD's video folder, if the game has videos there
    video_marker: None,
    // the game is on its CD only inside InstallShield cabinets (data1.cab): the file groups
    // not installed from them, e.g. Some(&["Uninstal Files", "AVI Files"]); None: the files
    // lie on the CD as they are
    cab_left_out: None,
    // network discovery (DirectPlay over UDP): 8 bytes of the game's own, question and answer
    net_magic: (b"GAMENET?", b"GAMENET!"),
    log_file: "ultimate_race_rust.log",
};

pub struct MyGame;

impl Game for MyGame {
    fn identity(&self) -> &'static Identity {
        &ID
    }

    fn functions(&self, img: &recomp::image::Image) -> Vec<(u32, u32, String)> {
        // a Ghidra export, when there is one (only function boundaries: fine to commit):
        // recomp::image::load_functions(include_str!("../data/functions.json"))
        let mut code = recomp::discover::Code::new(img);
        recomp::discover::find_functions(&mut code, &[(img.entry, "entry".into())])
    }

    fn smc(&self) -> SmcSpec {
        // self-modifying code beyond `mov [code], x` (see `rtools smc`)
        SmcSpec::default()
    }

    fn hooks(&self) -> Vec<(u32, recomp::rt::Hook)> {
        hooks::all()
    }

    fn options(&self) -> Vec<win32::platform::options::Page> {
        use win32::platform::options;
        // the port's settings menu (F10) and the launcher's tabs
        let display = options::Page {
            title: "Display",
            rows: vec![
                options::fullscreen(),
                options::window_size(),
                wide::option(),
                options::anti_aliasing(),
                options::textures(),
                renderer(),
                options::frame_rate_display(),
            ],
        };
        vec![display, pad::page()]
    }

    fn menu(&self) -> Option<win32::Menu> {
        menu::shown()
    }

    fn glide(&self) -> Option<&'static dyn win32::GlideExt> {
        Some(&wide::EXT)
    }

    fn on_start(&self) {
        recomp::image::set_symbols(include_str!("../data/symbols.txt"));
    }
}

/// The game's settings in the registry (its own form; written when it leaves its menus).
const GENERAL_PARAMETERS: &str = "GeneralParameters";
/// Where the 3D accelerator is in them (a dword): 0 PC (software), 1 D3D, 2 3DFX, 3 PVR, 4 ARC1
/// (0x43c530 reads it, the Detail Settings screen writes it).
pub const ACCELERATOR_AT: u32 = 0xe6;
/// The accelerators offered: the game's number and its name. D3D (execute buffers) and ARC1
/// are not done by the port.
const ACCELERATORS: [(u32, &str); 3] = [(2, "3dfx Voodoo"), (3, "PowerVR"), (0, "Software")];

/// The launcher's choice before the game has its own settings (the game's first start): a
/// REG_DWORD of the game's number, given to the game when it first reads its accelerator
/// (`hooks::video_mode`); then 0xffffffff.
pub const ACCELERATOR_CHOSEN: &str = "Accelerator";
pub const NONE_CHOSEN: u32 = 0xffff_ffff;

/// The accelerator chosen in the launcher and not yet given to the game.
pub fn accelerator_chosen() -> Option<u32> {
    win32::platform::advapi32::value("", ACCELERATOR_CHOSEN)
        .and_then(|(_, d)| Some(u32::from_le_bytes(d.get(..4)?.try_into().ok()?)))
        .filter(|v| ACCELERATORS.iter().any(|a| a.0 == *v))
}

/// The accelerator given to the game (`hooks::video_mode`).
pub fn accelerator_given() {
    win32::platform::advapi32::set_value("", ACCELERATOR_CHOSEN, 4, &NONE_CHOSEN.to_le_bytes());
}

/// Accelerator `v` into the game's settings in the registry; without them yet (before the
/// game's first start) it waits in `ACCELERATOR_CHOSEN`.
pub fn choose_accelerator(v: u32) {
    use win32::platform::advapi32;
    let at = ACCELERATOR_AT as usize;
    match advapi32::value("", GENERAL_PARAMETERS) {
        Some((ty, mut d)) if d.len() >= at + 4 => {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
            advapi32::set_value("", GENERAL_PARAMETERS, ty, &d);
            accelerator_given();
        }
        _ => advapi32::set_value("", ACCELERATOR_CHOSEN, 4, &v.to_le_bytes()),
    }
}

/// The 3D accelerator the races are drawn with, in the launcher: the game's own setting (its
/// Detail Settings screen, "3D Accelerator", changes it in the game, and keeps it in memory: so
/// not in the port's menu, where the game would save its value over ours). Before the game's
/// first start it has no settings yet: the choice waits in `ACCELERATOR_CHOSEN`.
fn renderer() -> win32::platform::options::Row {
    use win32::platform::advapi32;
    win32::platform::options::Row::choice(
        "3D accelerator",
        "What the races are drawn with (the game's Detail Settings too)",
        || {
            let game = advapi32::value("", GENERAL_PARAMETERS)
                .and_then(|(_, d)| d.get(ACCELERATOR_AT as usize..ACCELERATOR_AT as usize + 4).map(|b| b[0] as u32));
            let cur = game
                .or_else(accelerator_chosen)
                .and_then(|v| ACCELERATORS.iter().position(|a| a.0 == v))
                .unwrap_or(0);
            (ACCELERATORS.iter().map(|a| a.1.to_string()).collect(), cur)
        },
        |k| choose_accelerator(ACCELERATORS[k].0),
    )
    .launcher_only()
}

/// The game, for the program (main.rs) and the launcher (launcher/).
pub static GAME: MyGame = MyGame;
