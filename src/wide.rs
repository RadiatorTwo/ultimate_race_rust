//! Widescreen (Hor+, recomp_kit GUIDE 8c): a race takes the window's aspect and shows more at
//! the left and right; the menus stay 4:3.
//!
//! The game draws a race into a view (0x4a03c0 makes one): its rectangle on the screen
//! (+0x24 x, +0x28 y, +0x2c width, +0x30 height) is centred on the screen (+0x10, +0x14:
//! 640x480) by 0x4a05e0 (ecx the view, edx the width, the height on the stack), which also
//! sets the projection's centre (0x7af89c, 0x7af8a0: the screen's middle) and the HUD's scale
//! (0x786460: the width / 640), and through 0x48ac10 the focal length (0x7b7938 and its
//! copies: the width * 384 / 640, x and y alike). Everything else is made from the rectangle
//! when it is used: the view's frustum (0x48c200: half the width over the focal length), the
//! clip planes (0x48dc40), the renderers' cut to the rectangle, and the HUD's places (from its
//! edges, 0x7af890 ...).
//!
//! In a wide race the rectangle is 1 / k times wider (k = (4/3) / aspect), centred as before:
//! x from -106 to 746 at 16:9. The focal length and the HUD's scale stay those of the game's
//! own width, so the picture keeps its height and size and reaches further to the sides; the
//! HUD's parts go to the frame's edges or stay in the middle (`hud.rs`). The renderers
//! draw the screen's 640 columns in the frame's 4:3 middle and what lies beside them at the
//! sides (Glide: `View::Hud(0.5)`; PowerVR: `pvr.rs`).
//!
//! The lists the game draws are a frame old (it draws the last frame's and makes the next):
//! the rectangle is made for the aspect the next frame will have, so a list and the frame it
//! is drawn in match.
//!
//! On by default; the settings menu (F10, page Display) switches it.

use recomp::rt::{Cpu, ECX, EDX, call_original};
use recomp::ver::Us;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use win32::platform::setting::Setting;
use win32::platform::{arg, guest_call, mem};

static WIDE: Setting = Setting::new("Widescreen", "", true);

/// The settings menu's row.
pub fn option() -> win32::platform::options::Row {
    win32::platform::options::Row::on_off(
        "Widescreen",
        "Races as wide as the window (the HUD's corners at its edges)",
        || WIDE.get(),
        |on| WIDE.set(on),
    )
}

/// Sets a view's size and with it the projection (ecx the view, edx the width, the height on
/// the stack).
pub const VIEW_SIZE: Us = Us(0x4a05e0);
/// Makes the focal length from the view's width (ecx the view, edx 384).
pub const FOCAL: Us = Us(0x48ac10);
/// The race's frame (ecx the view): draws the last frame's list, makes the next.
pub const RACE_FRAME: Us = Us(0x48ece0);

/// A view's rectangle's left edge and width, its flags.
const VIEW_X: u32 = 0x24;
const VIEW_W: u32 = 0x2c;
const VIEW_FLAGS: u32 = 0x0c;
/// The flag that takes 2 pixels off the view's width and height (a border).
const BORDER: u32 = 0x200;
/// The HUD's scale: the view's width / 640.
const HUD_SCALE: Us = Us(0x786460);

/// How long after the last race frame the picture stays wide.
const LINGER: Duration = Duration::from_millis(250);

/// When the last race frame was made.
static LAST_RACE: Mutex<Option<Instant>> = Mutex::new(None);

/// The size each view was given by the game (edx and the stack's height, as it passed them).
static OWN: Mutex<Option<HashMap<u32, (u32, u32)>>> = Mutex::new(None);

/// The aspect a race is drawn with in a window of aspect `window`.
fn race_aspect(window: f32) -> f32 {
    if WIDE.get() { window.max(4.0 / 3.0) } else { 4.0 / 3.0 }
}

/// The window's aspect.
fn window_aspect() -> f32 {
    let (w, h) = win32::platform::display::render_size();
    w as f32 / h.max(1) as f32
}

/// The aspect the next picture is drawn with (Glide's and PowerVR's), for a window of aspect
/// `window` (None: the renderer closes).
pub fn aspect(window: Option<f32>) -> f32 {
    let race = LAST_RACE
        .lock()
        .unwrap()
        .is_some_and(|t| t.elapsed() < LINGER);
    match window {
        Some(a) if race => race_aspect(a),
        _ => 4.0 / 3.0,
    }
}

/// The width a view is given for the game's `own` (both even, as 0x4a05e0 makes them, the
/// border taken off) at aspect `a`: 1 / k times wider, even.
fn widened(own: u32, a: f32) -> u32 {
    let k = (4.0 / 3.0) / a;
    ((own as f32 / k).round() as u32) & !1
}

/// The game's width for the view as 0x4a05e0 keeps it (the border off, even).
fn kept(view: u32, w: u32) -> u32 {
    let border = mem().rd32(view + VIEW_FLAGS) & BORDER != 0;
    (w - if border { 2 } else { 0 }) & !1
}

/// 0x4a05e0: the view as wide as the race's aspect makes it; the HUD's scale from the game's
/// own width.
pub fn view_size(c: &mut Cpu) {
    let (view, w, h) = (c.r[ECX], c.r[EDX], arg(c, 0));
    OWN.lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(view, (w, h));
    let a = race_aspect(window_aspect());
    let own = kept(view, w);
    let wide = widened(own, a);
    c.r[EDX] = w + wide - own;
    call_original(c, VIEW_SIZE.at());
    let m = mem();
    m.wr32(HUD_SCALE.at(), (own as f32 * 0.0015625).to_bits());
}

/// 0x48ac10: the focal length from the game's own width.
pub fn focal(c: &mut Cpu) {
    let view = c.r[ECX];
    let own = OWN
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|o| o.get(&view).copied());
    let m = mem();
    let at = view + VIEW_W;
    let wide = m.rd32(at);
    if let Some((w, _)) = own {
        m.wr32(at, kept(view, w));
    }
    call_original(c, FOCAL.at());
    m.wr32(at, wide);
}

/// The race's frame: noted (the picture is wide while races are drawn), the view made again
/// when the aspect changed (the window, the setting), all of it drawn around the frame's 4:3
/// middle.
pub fn race_frame(c: &mut Cpu) {
    *LAST_RACE.lock().unwrap() = Some(Instant::now());
    let view = c.r[ECX];
    let own = OWN
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|o| o.get(&view).copied());
    if let Some((w, h)) = own {
        let want = widened(kept(view, w), race_aspect(window_aspect()));
        if mem().rd32(view + VIEW_W) != want {
            let regs = c.r;
            c.r[ECX] = view;
            c.r[EDX] = w;
            guest_call(c, VIEW_SIZE.at(), &[h]);
            c.r = regs;
        }
    }
    // Glide: the screen's columns in the frame's 4:3 middle, the clip window (the game never
    // sets one: grSstWinOpen's whole screen) over the view's columns as well
    let m = mem();
    let (x0, w) = (m.rd32(view + VIEW_X) as i32, m.rd32(view + VIEW_W) as i32);
    crate::hud::set_view(own.map_or(w as u32, |(own, _)| kept(view, own)), w as u32);
    use win32::platform::glide;
    glide::set_view(glide::View::Hud(0.5));
    glide::set_columns(Some((x0, x0 + w)));
    call_original(c, RACE_FRAME.at());
}

/// Glide's (and PowerVR's) extras: the aspect.
pub struct Ext;

impl win32::game::GlideExt for Ext {
    fn aspect(&self, window: Option<f32>) -> f32 {
        aspect(window)
    }
}

pub static EXT: Ext = Ext;
