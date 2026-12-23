//! The game's menus for the gamepad. They know only the mouse; the kit's `menupad` moves it
//! from item to item (D-pad or left stick) and clicks with A, once it knows where the items
//! are (`Game::menu`).
//!
//! Every screen of the menus is a list of controls (buttons, radio buttons, input zones,
//! labels...). Each frame `MENU_MOUSE` (0x433ff0, ecx the screen) reads the mouse and looks
//! for the control under it: from the screen's first control (+ 0x360) along each one's next
//! (+ 4), those that are not hidden or disabled (+ 0x70, + 0x74, + 0x7c all 0) and no label
//! (kind at + 0x394 not 0xc), by their rectangle (+ 0x58: x, y, width, height in the 800x600
//! screen's pixels). The mouse is in the screen's parent (+ 8: x at + 0x44, y at + 0x48).

use recomp::rt::{Cpu, ECX, call_original};
use recomp::ver::Us;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use win32::Menu;
use win32::platform::mem;

/// The menus' mouse handling, once a frame while a menu screen is up (see the module's head).
pub const MENU_MOUSE: Us = Us(0x433ff0);

/// A control's kind that the mouse does not take (a label).
const LABEL: u32 = 0xc;
/// More controls than any screen has (a broken list ends there).
const MOST: usize = 256;
/// The menu's size.
const SCREEN: (i32, i32) = (800, 600);
/// A menu not asked for this long is gone (a race, a loading screen).
const GONE_AFTER: Duration = Duration::from_millis(300);

/// The menu as it was at `MENU_MOUSE`'s last call, and when.
static SHOWN: Mutex<Option<(Instant, Vec<(i32, i32, i32, i32)>, (i32, i32))>> = Mutex::new(None);

/// Whether a control with these flags, kind and rectangle is one the mouse can click.
fn clickable(flags: [u32; 3], kind: u32, r: (i32, i32, i32, i32)) -> bool {
    flags == [0; 3]
        && kind != LABEL
        && r.2 > 0
        && r.3 > 0
        && r.0 < SCREEN.0
        && r.1 < SCREEN.1
        && r.0 + r.2 > 0
        && r.1 + r.3 > 0
}

/// The game's `MENU_MOUSE`: the screen's controls are kept for the pad, then the game's own.
pub fn menu_mouse(c: &mut Cpu) {
    let m = mem();
    let screen = c.r[ECX];
    let mut items = Vec::new();
    let mut control = m.rd32(screen + 0x360);
    while control != 0 && items.len() < MOST {
        let at = |o: u32| m.rd32(control + o);
        let r = (
            at(0x58) as i32,
            at(0x5c) as i32,
            at(0x60) as i32,
            at(0x64) as i32,
        );
        if clickable([at(0x70), at(0x74), at(0x7c)], at(0x394), r) && !items.contains(&r) {
            items.push(r);
        }
        control = at(4);
    }
    let parent = m.rd32(screen + 8);
    let mouse = (m.rd32(parent + 0x44) as i32, m.rd32(parent + 0x48) as i32);
    *SHOWN.lock().unwrap() = Some((Instant::now(), items, mouse));
    call_original(c, MENU_MOUSE.at());
}

/// The menu shown now (`Game::menu`): None in a race and while the game loads.
pub fn shown() -> Option<Menu> {
    let shown = SHOWN.lock().unwrap();
    let (at, items, mouse) = shown.as_ref()?;
    (at.elapsed() < GONE_AFTER).then(|| Menu {
        items: items.clone(),
        mouse: *mouse,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_mouse_can_click() {
        let r = (100, 100, 50, 20);
        assert!(clickable([0; 3], 1, r));
        // hidden or disabled, a label, empty, off the screen
        assert!(!clickable([1, 0, 0], 1, r));
        assert!(!clickable([0, 0, 1], 1, r));
        assert!(!clickable([0; 3], LABEL, r));
        assert!(!clickable([0; 3], 1, (100, 100, 0, 20)));
        assert!(!clickable([0; 3], 1, (800, 100, 50, 20)));
        assert!(!clickable([0; 3], 1, (-60, 100, 50, 20)));
    }
}
