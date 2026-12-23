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
//! - The game steers an analog control further than a key at speed: its wheel angle is the
//!   control's value times a factor that falls slowly with the speed (0x459910; a third of it
//!   at 130 km/h still two thirds), a key's full lock one that falls fast (an eighth there),
//!   and only a control pushed beyond half is held to the key's lock. A stick pushed a little
//!   so steered more than a key held down, and the car broke away at once. `steer` makes the
//!   stick's value a part of the key's lock at the car's speed: full stick is what a key does
//!   (below 55 km/h a little less: the game gives an analog control no more).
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
/// `STEER`'s numbers (doubles): the speed up to which the lock stays (30 km/h); a key's lock
/// up to there, and beyond it 1 / ((speed - `SLOW`) * `KEY_FALL` - `KEY_BASE`); an analog
/// control's factor up to there, and beyond it divided by (speed * `ANALOG_FALL` + 1).
const SLOW: Us = Us(0x505380);
const KEY_LOCK: Us = Us(0x5053a8);
const KEY_FALL: Us = Us(0x5053b0);
const KEY_BASE: Us = Us(0x5053b8);
const ANALOG_LOCK: Us = Us(0x5053c0);
const ANALOG_FALL: Us = Us(0x5053c8);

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

/// How finely the stick steers near its middle: an exponent on top of the game's own curve
/// (REG_DWORD `PadSteering`, an index; `u32::MAX`: not read yet).
const STEERING: [(&str, f64); 3] = [("Direct", 1.0), ("Medium", 1.5), ("Fine", 2.0)];
const STEERING_DEFAULT: u32 = 1;
static STEERING_CHOSEN: AtomicU32 = AtomicU32::new(u32::MAX);

fn steering() -> usize {
    let v = STEERING_CHOSEN.load(Ordering::Relaxed);
    if v != u32::MAX {
        return v as usize;
    }
    let v = dword("PadSteering")
        .filter(|&v| (v as usize) < STEERING.len())
        .unwrap_or(STEERING_DEFAULT);
    STEERING_CHOSEN.store(v, Ordering::Relaxed);
    v as usize
}

/// The settings menu's Gamepad page: a row per binding (Enter or A, then the pad's button:
/// added; X or Delete: none), then the stick's steering and dead zone.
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
        "Stick steering",
        "How finely the stick steers near its middle",
        || (STEERING.iter().map(|s| s.0.into()).collect(), steering()),
        |k| {
            STEERING_CHOSEN.store(k as u32, Ordering::Relaxed);
            advapi32::set_value("", "PadSteering", 4, &(k as u32).to_le_bytes());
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
    let curve = curve * STEERING[steering()].1;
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

/// `STEER`'s numbers, read from the game.
struct Locks {
    slow: f64,
    key_lock: f64,
    key_fall: f64,
    key_base: f64,
    analog_lock: f64,
    analog_fall: f64,
}

impl Locks {
    /// The wheels' angle for a key held down at `speed`.
    fn key(&self, speed: f64) -> f64 {
        if speed <= self.slow {
            self.key_lock
        } else {
            1.0 / ((speed - self.slow) * self.key_fall - self.key_base)
        }
    }

    /// The factor on an analog control's value at `speed`.
    fn analog(&self, speed: f64) -> f64 {
        if speed <= self.slow {
            self.analog_lock
        } else {
            self.analog_lock / (speed * self.analog_fall + 1.0)
        }
    }

    /// The value for the game that steers the part `v` (0...1) of a key's lock at `speed`.
    fn value(&self, v: f64, speed: f64) -> f64 {
        (v * self.key(speed) / self.analog(speed)).clamp(0.0, 1.0)
    }
}

/// The game's `STEER`: the stick's value as a part of a key's lock at the car's speed (see
/// the module's head), then the game's own.
pub fn steer(c: &mut Cpu) {
    let m = mem();
    let car = c.r[ECX];
    let double = |a: u32| f64::from_bits(m.rd32(a) as u64 | (m.rd32(a + 4) as u64) << 32);
    for (side, (value, analog)) in [(0x458, 0x478), (0x460, 0x479)].into_iter().enumerate() {
        let v = double(car + value);
        // the player's car, steered by the stick (other cars and controls: as they are)
        if m.rd8(car + analog) == 0 || v <= 0.0 || v.to_bits() != STICK[side].load(Ordering::Relaxed) {
            continue;
        }
        let locks = Locks {
            slow: double(SLOW.at()),
            key_lock: double(KEY_LOCK.at()),
            key_fall: double(KEY_FALL.at()),
            key_base: double(KEY_BASE.at()),
            analog_lock: double(ANALOG_LOCK.at()),
            analog_fall: double(ANALOG_FALL.at()),
        };
        let v = locks.value(v, double(car + 0x598).abs()).to_bits();
        m.wr32(car + value, v as u32);
        m.wr32(car + value + 4, (v >> 32) as u32);
    }
    call_original(c, STEER.at());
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
    fn full_stick_is_a_keys_lock() {
        // the game's numbers
        let l = Locks {
            slow: 25.0 / 3.0,
            key_lock: 2.0 / 3.0,
            key_fall: 0.4,
            key_base: -1.6,
            analog_lock: 1.0 / 3.0,
            analog_fall: 1.0 / 69.0,
        };
        // the wheels' angle the game makes of a value: its factor, held to the key's lock
        // only beyond half
        let angle = |v: f64, s: f64| {
            let a = v * l.analog(s);
            if v > 0.5 { a.min(l.key(s)) } else { a }
        };
        // at 130 km/h a key's lock is small, and half a stick as the game has it far beyond
        let s = 130.0 / 3.6;
        assert!((l.key(s) - 0.0789).abs() < 1e-3);
        assert!(angle(0.5, s) > 1.3 * l.key(s));
        // ours: the stick's part of the key's lock at every speed (never more than the game
        // gives an analog control at all, which below 55 km/h is less than a key's lock)
        for s in [10.0, 20.0, s, 60.0] {
            for v in [0.1, 0.5, 1.0] {
                let want = (v * l.key(s)).min(l.analog(s));
                assert!((angle(l.value(v, s), s) - want).abs() < 1e-9, "{v} at {s}");
            }
        }
        assert!((angle(l.value(1.0, s), s) - l.key(s)).abs() < 1e-9);
        // slower than 30 km/h the game's analog lock is half a key's: all of it at half stick
        assert_eq!(l.value(0.5, 5.0), 1.0);
        assert_eq!(l.value(0.25, 5.0), 0.5);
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
