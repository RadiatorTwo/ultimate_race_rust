//! The gamepad in a race, whatever control mode is chosen in the game ("Choose command").
//!
//! Each frame of a race the game asks for its 13 tasks (accelerate, steer...) through
//! `TASK_VALUE` (0x4a1b00: ecx the task, edx where its strength goes, a double 0...1, the
//! stack's argument where "analog" goes, a dword). The task's control is in `TASKS` (0x8d52c0,
//! a dword each, copied from the chosen mode's table in GeneralParameters): a key (its virtual
//! key in the low byte) or, with 0xff there, a joystick's axis or button. An analog answer is
//! used as it is; a key's is brought up and down over time by the game.
//!
//! - The pad's controls answer for the tasks besides the mode's keys, as bound on the settings
//!   menu's Gamepad page (`BINDS`, saved in the registry). By default the left stick and the
//!   D-pad steer, RT accelerates, LT brakes (both analog), RB/LB change gear, A is the hand
//!   brake, Y the next view, X the lights, Back pauses. Start is Escape (the kit: the race's
//!   menu).
//! - The left stick always steers (the kit's binding rows take buttons): beyond the dead zone
//!   by the game's own curve (`CURVE`, from its joystick sensitivity), so that setting works
//!   for the pad too.
//! - The stick does not go through the game's steering of an analog control (0x459910): that
//!   takes a fourth of the way to its target each frame, whatever the frame's length (half a
//!   second at the frame rates of 1998, at once at today's: the car broke away at the
//!   smallest push), and its lock falls far more slowly with the speed than a key's. `steer`
//!   sets the wheels' angle itself: the stick's part of a key's lock at the car's speed,
//!   followed in time (`FOLLOW`). Full stick is what a key held down reaches.
//! - A joystick control in the mode's table (the game's "joystick" mode: stick up accelerates)
//!   gets no answer: the pad does only what its bindings say.

use recomp::rt::{Cpu, ECX, EDX, call_original};
use recomp::ver::Us;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use win32::platform::options::{self, Bound, Row};
use win32::platform::{advapi32, arg, dinput, mem};

/// The game's question for one task (see the module's head).
pub const TASK_VALUE: Us = Us(0x4a1b00);
/// The control of each task.
const TASKS: Us = Us(0x8d52c0);
/// The exponent the game puts on a joystick's axis (a double; 4 at sensitivity 0, 1.43 at the
/// game's own 70, 0.33 at 100; set by 0x4a1bf0).
const CURVE: Us = Us(0x537aa0);

/// A car's steering, once a frame (ecx the car): from the values of steer left (+ 0x458) and
/// steer right (+ 0x460, doubles) and whether each is analog (+ 0x478, + 0x479, bytes), by the
/// car's speed (+ 0x598, a double in m/s), to the wheels' angle (+ 0xebc).
pub const STEER: Us = Us(0x459910);
/// `STEER`'s numbers (doubles): the speed up to which a key's lock stays (30 km/h); the lock
/// up to there, and beyond it 1 / ((speed - `SLOW`) * `KEY_FALL` - `KEY_BASE`).
const SLOW: Us = Us(0x505380);
const KEY_LOCK: Us = Us(0x5053a8);
const KEY_FALL: Us = Us(0x5053b0);
const KEY_BASE: Us = Us(0x5053b8);
/// The length of the game's frame in seconds (a double).
const FRAME_TIME: Us = Us(0x839260);

/// The tasks (their index in `TASKS`). Task 8 is read and never used.
const ACCELERATE: u32 = 0;
const BRAKE: u32 = 1;
const STEER_LEFT: u32 = 2;
const STEER_RIGHT: u32 = 3;
const GEAR_UP: u32 = 4;
const GEAR_DOWN: u32 = 5;
const HAND_BRAKE: u32 = 6;
const VIEW: u32 = 7;
const LIGHTS: u32 = 9;
const MAP: u32 = 10;
const DISPLAY: u32 = 11;
const PAUSE: u32 = 12;
const COUNT: u32 = 13;

/// Our pad controls (`dinput::CONTROLS`).
const RT: u32 = 0;
const LT: u32 = 1;
const A: u32 = 3;
const X: u32 = 4;
const Y: u32 = 5;
const LB: u32 = 6;
const RB: u32 = 7;
const BACK: u32 = 8;
const DPAD_LEFT: u32 = 13;
const DPAD_RIGHT: u32 = 14;
/// The controls a binding can have: the buttons (the triggers and the D-pad among them).
const CONTROLS: u32 = 15;

/// One binding of the Gamepad page: its row's name, the registry value, the task and its
/// controls by default (bit n: our control n).
struct Bind {
    name: &'static str,
    value: &'static str,
    task: u32,
    default: u32,
}

const fn bind(name: &'static str, value: &'static str, task: u32, default: u32) -> Bind {
    Bind {
        name,
        value,
        task,
        default,
    }
}

const BINDS: [Bind; 12] = [
    bind("Steer left", "PadSteerLeft", STEER_LEFT, 1 << DPAD_LEFT),
    bind("Steer right", "PadSteerRight", STEER_RIGHT, 1 << DPAD_RIGHT),
    bind("Accelerate", "PadAccelerate", ACCELERATE, 1 << RT),
    bind("Brake", "PadBrake", BRAKE, 1 << LT),
    bind("Gear up", "PadGearUp", GEAR_UP, 1 << RB),
    bind("Gear down", "PadGearDown", GEAR_DOWN, 1 << LB),
    bind("Hand brake", "PadHandBrake", HAND_BRAKE, 1 << A),
    bind("Next view", "PadView", VIEW, 1 << Y),
    bind("Lights", "PadLights", LIGHTS, 1 << X),
    bind("Track map", "PadMap", MAP, 0),
    bind("Display", "PadDisplay", DISPLAY, 0),
    bind("Pause", "PadPause", PAUSE, 1 << BACK),
];

/// Each binding's controls (`u32::MAX`: not read from the registry yet).
static BOUND: [AtomicU32; BINDS.len()] = [const { AtomicU32::new(u32::MAX) }; BINDS.len()];

/// A REG_DWORD of the port's own.
fn dword(name: &str) -> Option<u32> {
    advapi32::value("", name)
        .and_then(|(_, d)| Some(u32::from_le_bytes(d.get(..4)?.try_into().ok()?)))
}

/// Binding k's controls.
fn bound(k: usize) -> u32 {
    let v = BOUND[k].load(Ordering::Relaxed);
    if v != u32::MAX {
        return v;
    }
    let v = dword(BINDS[k].value).map_or(BINDS[k].default, |v| v & ((1 << CONTROLS) - 1));
    BOUND[k].store(v, Ordering::Relaxed);
    v
}

fn set_bound(k: usize, v: u32) {
    BOUND[k].store(v, Ordering::Relaxed);
    advapi32::set_value("", BINDS[k].value, 4, &v.to_le_bytes());
}

/// The stick's dead zones to choose from, in percent: inside it nothing, beyond it 0...1 (0
/// for hall-effect sticks).
const DEAD_ZONES: [u32; 9] = [0, 1, 2, 3, 5, 8, 10, 15, 20];
const DEAD_ZONE_DEFAULT: u32 = 10;
/// The dead zone chosen (REG_DWORD `PadDeadZone`, the kit's name; `u32::MAX`: not read yet).
static DEAD_ZONE: AtomicU32 = AtomicU32::new(u32::MAX);

fn dead_zone() -> u32 {
    let v = DEAD_ZONE.load(Ordering::Relaxed);
    if v != u32::MAX {
        return v;
    }
    let v = dword("PadDeadZone")
        .filter(|v| DEAD_ZONES.contains(v))
        .unwrap_or(DEAD_ZONE_DEFAULT);
    DEAD_ZONE.store(v, Ordering::Relaxed);
    v
}

/// The stick's sensitivity, 0...100 in steps of `SENSITIVITY_STEP` (REG_DWORD
/// `PadSensitivity`; `u32::MAX`: not read yet): how much a small push steers. Full stick is
/// a key's lock at every setting.
const SENSITIVITY_STEP: u32 = 5;
const SENSITIVITY_DEFAULT: u32 = 60;
static SENSITIVITY: AtomicU32 = AtomicU32::new(u32::MAX);

fn sensitivity() -> u32 {
    let v = SENSITIVITY.load(Ordering::Relaxed);
    if v != u32::MAX {
        return v;
    }
    let v = dword("PadSensitivity")
        .filter(|&v| v <= 100 && v % SENSITIVITY_STEP == 0)
        // the three choices this was before (`PadSteering`: Direct, Medium, Fine)
        .or_else(|| [80, 60, 40].get(dword("PadSteering")? as usize).copied())
        .unwrap_or(SENSITIVITY_DEFAULT);
    SENSITIVITY.store(v, Ordering::Relaxed);
    v
}

/// The exponent a sensitivity puts on top of the game's own curve: 3 at 0 (a small push
/// steers hardly at all), 1.5 at 60, 1 at 80 (the game's curve alone), 0.5 at 100.
fn exponent(sensitivity: u32) -> f64 {
    3.0 - 2.5 * sensitivity.min(100) as f64 / 100.0
}

/// The settings menu's Gamepad page: a row per binding (Enter or A, then the pad's button:
/// added; X or Delete: none), then the stick's sensitivity and dead zone.
pub fn page() -> options::Page {
    let binds = (0..BINDS.len()).map(|k| {
        let note = match BINDS[k].task {
            STEER_LEFT | STEER_RIGHT => {
                "The left stick always steers. Enter, then a button to add it. X or Delete clears"
            }
            _ => "Enter, then a button or trigger to add it. X or Delete clears",
        };
        Row::bind(
            BINDS[k].name,
            note,
            move || options::pad_names(bound(k)),
            move |b| {
                // keys stay the game's own (its "Choose command")
                if let Bound::Pad(c) = b {
                    if c < CONTROLS {
                        set_bound(k, bound(k) | 1 << c);
                    }
                }
            },
            move || set_bound(k, 0),
        )
    });
    let dead = Row::choice(
        "Stick dead zone",
        "Stick travel ignored around the middle. 0 for hall-effect sticks",
        || {
            let cur = DEAD_ZONES.iter().position(|&v| v == dead_zone());
            (
                DEAD_ZONES.iter().map(|v| format!("{v}%")).collect(),
                cur.unwrap_or(0),
            )
        },
        |k| {
            DEAD_ZONE.store(DEAD_ZONES[k], Ordering::Relaxed);
            advapi32::set_value("", "PadDeadZone", 4, &DEAD_ZONES[k].to_le_bytes());
        },
    );
    let fine = Row::choice(
        "Steering sensitivity",
        "How much a small push of the stick steers. Full stick steers the same at any setting",
        || {
            let steps = (0..=100 / SENSITIVITY_STEP).map(|k| format!("{}%", k * SENSITIVITY_STEP));
            (steps.collect(), (sensitivity() / SENSITIVITY_STEP) as usize)
        },
        |k| {
            let v = k as u32 * SENSITIVITY_STEP;
            SENSITIVITY.store(v, Ordering::Relaxed);
            advapi32::set_value("", "PadSensitivity", 4, &v.to_le_bytes());
        },
    );
    options::Page {
        title: "Gamepad",
        rows: binds.chain([fine, dead]).collect(),
    }
}

/// How strongly the controls in `mask` are held (0...1), and whether the strongest is analog
/// (a trigger).
fn held(mask: u32, p: &dinput::Pad) -> (f32, bool) {
    (0..CONTROLS)
        .filter(|&c| mask >> c & 1 != 0)
        .map(|c| {
            let button = (p.buttons() >> c & 1) as f32;
            match c {
                // a trigger as far as it is pulled (one that is only a button: fully)
                RT | LT if p.triggers[c as usize] > 0.0 => (p.triggers[c as usize], true),
                _ => (button, false),
            }
        })
        .fold((0.0, false), |a, b| if b.0 > a.0 { b } else { a })
}

/// How far the left stick steers towards `task`'s side (0...1): beyond the dead zone `dead`
/// (0...1) by the exponent `curve`.
fn steered(task: u32, x: f32, dead: f32, curve: f64) -> f32 {
    let x = if task == STEER_LEFT { -x } else { x };
    let v = ((x - dead) / (1.0 - dead)).clamp(0.0, 1.0);
    (v as f64).powf(curve.clamp(0.25, 8.0)) as f32
}

/// How strongly the pad asks for `task` now (0: not at all), and whether that is analog.
fn strength(task: u32, p: &dinput::Pad, curve: f64) -> (f32, bool) {
    let mask = (0..BINDS.len())
        .filter(|&k| BINDS[k].task == task)
        .fold(0, |m, k| m | bound(k));
    let buttons = held(mask, p);
    if !matches!(task, STEER_LEFT | STEER_RIGHT) {
        return buttons;
    }
    let curve = curve * exponent(sensitivity());
    let stick = steered(task, p.stick[0], dead_zone() as f32 / 100.0, curve);
    if stick > buttons.0 {
        (stick, true)
    } else {
        buttons
    }
}

/// The game's `TASK_VALUE`, with the pad's answer.
pub fn task_value(c: &mut Cpu) {
    let (task, out, analog) = (c.r[ECX], c.r[EDX], arg(c, 0));
    call_original(c, TASK_VALUE.at());
    if task >= COUNT {
        return;
    }
    let m = mem();
    let double = |a: u32| f64::from_bits(m.rd32(a) as u64 | (m.rd32(a + 4) as u64) << 32);
    let set = |v: f64, is_analog: bool| {
        m.wr32(out, v.to_bits() as u32);
        m.wr32(out + 4, (v.to_bits() >> 32) as u32);
        m.wr32(analog, is_analog as u32);
    };
    // a joystick control of the mode's table: only the Gamepad page's bindings count
    if m.rd32(TASKS.at() + 4 * task) & 0xff == 0xff {
        set(0.0, false);
    }
    let (v, is_analog) = strength(task, &dinput::current_pad(0), double(CURVE.at()));
    // the stronger of the mode's own and the pad's
    let pad = v > 0.0 && v as f64 > double(out);
    if pad {
        set(v as f64, is_analog);
    }
    // the stick's steering is known again at `steer` by its value
    if let Some(side) = [STEER_LEFT, STEER_RIGHT].iter().position(|&t| t == task) {
        let stick = if pad && is_analog { (v as f64).to_bits() } else { 0 };
        STICK[side].store(stick, Ordering::Relaxed);
    }
}

/// The value the stick gave steer left and steer right at the last question (its bits; 0:
/// the stick does not steer that way).
static STICK: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// A key's lock by the speed, from `STEER`'s numbers.
struct Lock {
    slow: f64,
    lock: f64,
    fall: f64,
    base: f64,
}

impl Lock {
    /// The wheels' angle for a key held down at `speed` (m/s).
    fn at(&self, speed: f64) -> f64 {
        if speed <= self.slow {
            self.lock
        } else {
            1.0 / ((speed - self.slow) * self.fall - self.base)
        }
    }
}

/// How fast the wheels follow the stick: the time in which two thirds of the way are done.
const FOLLOW: f64 = 0.06;

/// The wheels' angle after `dt` seconds on the way from `angle` to `target`.
fn followed(angle: f64, target: f64, dt: f64) -> f64 {
    angle + (target - angle) * (1.0 - (-dt.max(0.0) / FOLLOW).exp())
}

/// The game's `STEER`, then for the player's car steered by the stick the wheels' angle of
/// our own: the stick's part of a key's lock at the car's speed (see the module's head).
pub fn steer(c: &mut Cpu) {
    let m = mem();
    let car = c.r[ECX];
    let double = |a: u32| f64::from_bits(m.rd32(a) as u64 | (m.rd32(a + 4) as u64) << 32);
    // the stick's value, to the left negative (other cars and controls: the game's own)
    let stick = [(0x458, 0x478, -1.0), (0x460, 0x479, 1.0)]
        .into_iter()
        .enumerate()
        .find_map(|(side, (value, analog, sign))| {
            let v = double(car + value);
            let ours = v > 0.0 && v.to_bits() == STICK[side].load(Ordering::Relaxed);
            (m.rd8(car + analog) != 0 && ours).then_some(sign * v)
        });
    let before = double(car + 0xebc);
    call_original(c, STEER.at());
    let Some(stick) = stick else { return };
    let lock = Lock {
        slow: double(SLOW.at()),
        lock: double(KEY_LOCK.at()),
        fall: double(KEY_FALL.at()),
        base: double(KEY_BASE.at()),
    };
    let target = stick * lock.at(double(car + 0x598).abs());
    let angle = followed(before, target, double(FRAME_TIME.at())).to_bits();
    // the angle and the game's copy of it
    for at in [0xebc, 0xec4] {
        m.wr32(car + at, angle as u32);
        m.wr32(car + at + 4, (angle >> 32) as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_steers_beyond_the_dead_zone() {
        // inside the dead zone and on the other side: nothing
        assert_eq!(steered(STEER_RIGHT, 0.05, 0.1, 1.0), 0.0);
        assert_eq!(steered(STEER_RIGHT, -1.0, 0.1, 1.0), 0.0);
        assert_eq!(steered(STEER_LEFT, 1.0, 0.1, 1.0), 0.0);
        // the rest of the travel is the whole range
        assert_eq!(steered(STEER_RIGHT, 1.0, 0.1, 1.0), 1.0);
        assert_eq!(steered(STEER_LEFT, -1.0, 0.1, 1.0), 1.0);
        assert!((steered(STEER_RIGHT, 0.55, 0.1, 1.0) - 0.5).abs() < 1e-6);
        // the game's curve: finer near the middle with an exponent above 1
        assert!((steered(STEER_RIGHT, 0.55, 0.1, 2.0) - 0.25).abs() < 1e-6);
        // an exponent the game never sets stays within bounds
        assert_eq!(steered(STEER_RIGHT, 0.55, 0.1, 0.0), steered(STEER_RIGHT, 0.55, 0.1, 0.25));
    }

    #[test]
    fn a_keys_lock_by_the_speed() {
        // the game's numbers
        let l = Lock {
            slow: 25.0 / 3.0,
            lock: 2.0 / 3.0,
            fall: 0.4,
            base: -1.6,
        };
        assert_eq!(l.at(0.0), 2.0 / 3.0);
        assert_eq!(l.at(25.0 / 3.0), 2.0 / 3.0);
        // measured in the game with Left held at 29 m/s: 0.100
        assert!((l.at(29.0) - 0.101).abs() < 1e-3);
        assert!((l.at(130.0 / 3.6) - 0.0789).abs() < 1e-3);
    }

    #[test]
    fn wheels_follow_the_stick_in_time() {
        // no step: little after a frame, two thirds after `FOLLOW`, there after half a second
        assert!(followed(0.0, 0.1, 0.002) < 0.004);
        assert!((followed(0.0, 0.1, FOLLOW) - 0.0632).abs() < 1e-4);
        assert!((followed(0.0, 0.1, 0.5) - 0.1).abs() < 1e-4);
        // the same in many small frames as in a few large ones
        let run = |n: usize| (0..n).fold(0.0, |a, _| followed(a, 0.1, 0.12 / n as f64));
        assert!((run(4) - run(240)).abs() < 1e-9);
        // back to the middle too
        assert!(followed(-0.1, 0.0, FOLLOW).abs() < 0.04);
    }

    #[test]
    fn sensitivity_from_fine_to_direct() {
        assert_eq!(exponent(0), 3.0);
        assert_eq!(exponent(60), 1.5);
        assert_eq!(exponent(80), 1.0);
        assert_eq!(exponent(100), 0.5);
        // more sensitive: a small push steers more, full stick the same
        let pushed = |s| steered(STEER_RIGHT, 0.3, 0.0, exponent(s));
        assert!(pushed(20) < pushed(60) && pushed(60) < pushed(100));
        assert_eq!(steered(STEER_RIGHT, 1.0, 0.0, exponent(20)), 1.0);
    }

    #[test]
    fn every_task_has_one_row() {
        for (k, b) in BINDS.iter().enumerate() {
            assert!(b.task < COUNT);
            assert!(b.default < 1 << CONTROLS);
            assert!(BINDS[..k].iter().all(|o| o.task != b.task && o.value != b.value));
        }
    }
}
