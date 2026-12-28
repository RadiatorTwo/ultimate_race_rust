//! Game functions replaced by Rust functions. A hook gets the guest's registers (`Cpu`); its
//! arguments are on the guest stack above the return address (`win32::platform::arg(c, k)`).
//! `call_original(c, address)` runs the game's own function (it pops the return address
//! itself); a hook that does not call it must pop the return address (and, for stdcall, the
//! arguments) and set eax itself.
//!
//! Addresses are the reference version's (`Us(0x...)`), `.at()` gives their place in the
//! version that runs. Write what you learn about each function into data/symbols.txt.

use recomp::rt::call_original;
use recomp::rt::{Cpu, ECX, EDX, Hook};
use recomp::ver::Us;

/// The game's error handler (registered at 0x494023): ecx the message, edx its code.
const ERROR_HANDLER: Us = Us(0x494040);

/// Builds the race's VIDEOMODE command from the game's settings (ecx; + 0xe6 the 3D
/// accelerator).
const VIDEO_MODE: Us = Us(0x43c530);

/// Every hook: (address in the version that runs, function).
pub fn all() -> Vec<(u32, Hook)> {
    use crate::{drive, hud, lod, menu, packet, pad, shadow, wide};
    let table: &[(Us, Hook)] = &[
        (ERROR_HANDLER, error_handler),
        (VIDEO_MODE, video_mode),
        (wide::VIEW_SIZE, wide::view_size),
        (wide::FOCAL, wide::focal),
        (wide::RACE_FRAME, wide::race_frame),
        (hud::QUAD, hud::quad),
        (hud::TEXT, hud::text),
        (hud::TEXT_ALPHA, hud::text_alpha),
        (hud::TRIANGLE, hud::triangle),
        (hud::CORNERS, hud::corners),
        (hud::POLY, hud::poly),
        (hud::REVS, hud::revs),
        (hud::NEEDLES, hud::needles),
        (hud::MAP, hud::map),
        (hud::RADAR, hud::radar),
        (hud::CIRCLING, hud::circling),
        (hud::NAMES, hud::names),
        (hud::MENU, hud::menu),
        (hud::CHAT, hud::chat),
        (hud::RESULTS, hud::results),
        (hud::CENTRED, hud::centred),
        (hud::CENTRED_ALPHA, hud::centred_alpha),
        (hud::TEXTS, hud::texts),
        (pad::TASK_VALUE, pad::task_value),
        (pad::STEER, pad::steer),
        (drive::TYRES, drive::tyres),
        (packet::PACK, packet::pack),
        (packet::UNPACK, packet::unpack),
        (lod::CAR_DRAW, lod::car_draw),
        (lod::MAKE_LISTS, lod::make_lists),
        (shadow::ADD, shadow::add),
        (menu::MENU_MOUSE, menu::menu_mouse),
    ];
    table.iter().map(|&(a, h)| (a.at(), h)).collect()
}

/// The game's own error text into the log, then its handler (a message box).
fn error_handler(c: &mut Cpu) {
    eprintln!(
        "game error {}: {:?}",
        c.r[EDX],
        win32::platform::cstr(c.r[ECX])
    );
    call_original(c, ERROR_HANDLER.at());
}

/// The accelerator the launcher chose before the game had settings of its own: into the
/// settings in memory, and into the saved ones (the game saved its first ones at its start,
/// with the board it found), then the game's own function.
fn video_mode(c: &mut Cpu) {
    if let Some(v) = crate::accelerator_chosen() {
        win32::platform::mem().wr32(c.r[ECX] + crate::ACCELERATOR_AT, v);
        crate::choose_accelerator(v);
        eprintln!("3D accelerator {v} from the launcher");
    }
    call_original(c, VIDEO_MODE.at());
}
