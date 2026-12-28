//! The HUD in a wide race (`wide.rs`): every part at its own edge, or in the middle.
//!
//! The game lays the HUD out on a screen 640 wide and puts a part at x * scale (0x786460) +
//! the view's left edge (0x7af890). In a view wider than that everything keeps its distance to
//! the left edge: the lap time is right there, but the speed, the map, the messages, the names
//! above the cars and the choice of the transmission stand too far left. So x is moved here,
//! in the HUD's own units, before the game uses it: by nothing for the parts at the left, by
//! all of the view's extra width for those at the right, by half of it for the middle (the
//! 4:3 screen's own place, where the mouse is measured too).
//!
//! All of it is drawn by six functions (`QUAD` ... `POLY`). Where a part belongs is told by
//! its own x (`place`), except inside a function hooked as a whole (`within`): the parts of
//! the map, say, belong together wherever each of them is. The texts of the race come from a
//! table (`TABLE`) whose x says where a text belongs better than the text's left edge (some
//! are aligned to the right or centred), so the table's x is moved while the game draws it.

use recomp::rt::{Cpu, call_original};
use recomp::ver::Us;
use std::sync::Mutex;
use win32::platform::{arg, mem};

/// Where a part of the HUD belongs.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Left,
    Middle,
    Right,
}
use Side::*;

/// The HUD's width as the game lays it out.
const WIDTH: f32 = 640.0;
/// A part left of this belongs to the left edge, one right of `RIGHT_FROM` to the right edge
/// (the game's own places: 4 ... 104 and 481 ... 636, those of the middle 175 ... 425).
const LEFT_TO: f32 = 160.0;
const RIGHT_FROM: f32 = 480.0;

/// The view's extra width in the HUD's units (0: not wide).
static EXTRA: Mutex<f32> = Mutex::new(0.0);
/// The side of everything drawn now, while a function hooked as a whole runs.
static WITHIN: Mutex<Option<Side>> = Mutex::new(None);

/// The side a part at `x` belongs to.
fn place(x: f32) -> Side {
    if x < LEFT_TO {
        Left
    } else if x > RIGHT_FROM {
        Right
    } else {
        Middle
    }
}

/// How far a part of `side` moves in a view `extra` wider.
fn shift(side: Side, extra: f32) -> f32 {
    match side {
        Left => 0.0,
        Middle => extra / 2.0,
        Right => extra,
    }
}

/// The extra width, in the HUD's units, of a view `wide` pixels wide instead of the game's
/// `own`.
fn extra(own: u32, wide: u32) -> f32 {
    (wide as f32 / own.max(1) as f32 - 1.0) * WIDTH
}

/// The race's view for the frame that is made next: the game's own width and the real one.
pub fn set_view(own: u32, wide: u32) {
    *EXTRA.lock().unwrap() = extra(own, wide);
}

/// How far what is drawn now moves; `x`: its middle, or a text's start.
fn moved(x: f32) -> f32 {
    let side = WITHIN.lock().unwrap().unwrap_or_else(|| place(x));
    shift(side, *EXTRA.lock().unwrap())
}

// ---- the functions that draw ------------------------------------------------------------------

/// A rectangle: x, y, width, height (floats), its texture's corners, depth, texture, flags.
pub const QUAD: Us = Us(0x41a7d0);
/// A text from x, y on; `TEXT_ALPHA` the same with a translucency.
pub const TEXT: Us = Us(0x419330);
pub const TEXT_ALPHA: Us = Us(0x419bb0);
/// A triangle: 8 floats, then three corners as doubles x, y.
pub const TRIANGLE: Us = Us(0x41aba0);
/// Any four corners: floats x, y.
pub const CORNERS: Us = Us(0x41b6b0);
/// A polygon around x, y (the radar's).
pub const POLY: Us = Us(0x41af10);

fn float(c: &Cpu, n: u32) -> f32 {
    f32::from_bits(arg(c, n))
}

fn set_arg(c: &Cpu, n: u32, v: u32) {
    mem().wr32(c.r[recomp::rt::ESP] + 4 + 4 * n, v);
}

/// Moves the float arguments `at` by `by`.
fn move_floats(c: &Cpu, at: &[u32], by: f32) {
    for &n in at {
        set_arg(c, n, (float(c, n) + by).to_bits());
    }
}

pub fn quad(c: &mut Cpu) {
    let by = moved(float(c, 0) + float(c, 2) / 2.0);
    move_floats(c, &[0], by);
    call_original(c, QUAD.at());
}

/// A drawing function whose first argument is the only x.
fn from_x(c: &mut Cpu, f: Us) {
    let by = moved(float(c, 0));
    move_floats(c, &[0], by);
    call_original(c, f.at());
}

pub fn text(c: &mut Cpu) {
    from_x(c, TEXT);
}

pub fn text_alpha(c: &mut Cpu) {
    from_x(c, TEXT_ALPHA);
}

pub fn poly(c: &mut Cpu) {
    from_x(c, POLY);
}

pub fn corners(c: &mut Cpu) {
    const XS: [u32; 4] = [0, 2, 4, 6];
    let by = moved(XS.iter().map(|&n| float(c, n)).sum::<f32>() / 4.0);
    move_floats(c, &XS, by);
    call_original(c, CORNERS.at());
}

pub fn triangle(c: &mut Cpu) {
    const XS: [u32; 3] = [8, 12, 16];
    let xs = XS.map(|n| f64::from_bits(arg(c, n) as u64 | (arg(c, n + 1) as u64) << 32));
    let by = moved((xs.iter().sum::<f64>() / 3.0) as f32);
    for (n, x) in XS.into_iter().zip(xs) {
        let v = (x + by as f64).to_bits();
        set_arg(c, n, v as u32);
        set_arg(c, n + 1, (v >> 32) as u32);
    }
    call_original(c, TRIANGLE.at());
}

// ---- the parts that belong together -----------------------------------------------------------

/// Runs the game's function `f`, everything it draws at `side`.
fn within(c: &mut Cpu, f: Us, side: Side) {
    let before = WITHIN.lock().unwrap().replace(side);
    call_original(c, f.at());
    *WITHIN.lock().unwrap() = before;
}

/// The engine's speed (the coloured arc).
pub const REVS: Us = Us(0x41dbb0);
pub fn revs(c: &mut Cpu) {
    within(c, REVS, Middle);
}

/// The speedometer with needles that some versions have in the arc's place.
pub const NEEDLES: Us = Us(0x41e010);
pub fn needles(c: &mut Cpu) {
    within(c, NEEDLES, Middle);
}

/// The track's map (it turns with the car) and the cars on it.
pub const MAP: Us = Us(0x41bcf0);
pub fn map(c: &mut Cpu) {
    within(c, MAP, Right);
}

/// The radar with the nearest cars.
pub const RADAR: Us = Us(0x41c850);
pub fn radar(c: &mut Cpu) {
    within(c, RADAR, Left);
}

/// Three pictures that circle around the screen's middle.
pub const CIRCLING: Us = Us(0x418400);
pub fn circling(c: &mut Cpu) {
    within(c, CIRCLING, Middle);
}

/// The names above the cars: made from the car's place in the picture around x = 320.
pub const NAMES: Us = Us(0x420650);
pub fn names(c: &mut Cpu) {
    within(c, NAMES, Middle);
}

/// A menu in the race (the transmission, questions) with its mouse cursor.
pub const MENU: Us = Us(0x41f4d0);
pub fn menu(c: &mut Cpu) {
    within(c, MENU, Middle);
}

/// The messages of a network game and the line to type one.
pub const CHAT: Us = Us(0x449ad0);
pub fn chat(c: &mut Cpu) {
    within(c, CHAT, Middle);
}

/// The table of results.
pub const RESULTS: Us = Us(0x44e360);
pub fn results(c: &mut Cpu) {
    within(c, RESULTS, Middle);
}

/// A text centred on the screen; `CENTRED_ALPHA` the same with a translucency.
pub const CENTRED: Us = Us(0x41a2b0);
pub const CENTRED_ALPHA: Us = Us(0x41a3b0);
pub fn centred(c: &mut Cpu) {
    within(c, CENTRED, Middle);
}
pub fn centred_alpha(c: &mut Cpu) {
    within(c, CENTRED_ALPHA, Middle);
}

// ---- the table of texts -----------------------------------------------------------------------

/// Draws the race's texts (lap time, position, laps, gear, speed, time left, WRONG WAY ...)
/// from `TABLE`.
pub const TEXTS: Us = Us(0x420bf0);
/// 31 entries of 0x80 bytes, filled from InGame.txt: + 1 the text, + 0x5c x, + 0x60 y (floats),
/// + 0x64 size, + 0x6c the function that makes the text, + 0x7c flags (1 blinks, 2 centred on
/// x, 4 shown, 0x10 ends at x).
const TABLE: Us = Us(0x5212f0);
const TABLE_LEN: u32 = 31;
const ENTRY: u32 = 0x80;
const ENTRY_X: u32 = 0x5c;

pub fn texts(c: &mut Cpu) {
    let m = mem();
    let wider = *EXTRA.lock().unwrap();
    let xs: Vec<(u32, u32)> = (0..TABLE_LEN)
        .map(|k| TABLE.at() + k * ENTRY + ENTRY_X)
        .map(|at| (at, m.rd32(at)))
        .collect();
    for &(at, x) in &xs {
        let x = f32::from_bits(x);
        m.wr32(at, (x + shift(place(x), wider)).to_bits());
    }
    // the entries are where they belong now: nothing moves again
    within(c, TEXTS, Left);
    for (at, x) in xs {
        m.wr32(at, x);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 16:9 view: 852 pixels instead of 640.
    const WIDE: (u32, u32) = (640, 852);

    #[test]
    fn a_view_of_the_games_own_width_moves_nothing() {
        for side in [Left, Middle, Right] {
            assert_eq!(shift(side, extra(640, 640)), 0.0);
        }
    }

    #[test]
    fn parts_keep_their_distance_to_their_own_edge() {
        let e = extra(WIDE.0, WIDE.1);
        assert_eq!(6.0 + shift(place(6.0), e), 6.0);
        assert_eq!(320.0 + shift(place(320.0), e), 426.0);
        // the time left ends 21 before the right edge, there and here
        assert_eq!(619.0 + shift(place(619.0), e), 852.0 - 21.0);
    }

    #[test]
    fn a_smaller_view_moves_in_the_huds_units() {
        // half the size: half the pixels, the same places
        assert_eq!(extra(320, 426), extra(640, 852));
    }

    #[test]
    fn the_games_texts_are_at_the_sides_they_were_made_for() {
        // x of the table's entries as InGame.txt has them
        for x in [4.0, 6.0, 48.0, 53.0] {
            assert_eq!(place(x), Left, "{x}");
        }
        for x in [175.0, 320.0, 335.0, 380.0, 385.0, 405.0, 425.0] {
            assert_eq!(place(x), Middle, "{x}");
        }
        for x in [578.0, 595.0, 619.0, 636.0] {
            assert_eq!(place(x), Right, "{x}");
        }
    }
}
