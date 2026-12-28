//! The player's car pulls as hard at every frame rate.
//!
//! The game moves the car in steps of the frame's time, 10 ms at the most (0x47f710: a frame of
//! 33 ms is 10 + 10 + 10 + 3). In a step the engine makes the wheels a little faster than the
//! road under them (0x458fb0: torque times the step's length; brakes and grass likewise
//! slower), and a tyre pushes the car by that difference (`TYRES`). A tyre that grips is then
//! set back to the road's speed, so the difference never holds more than one step: the push
//! went by the step's length. With steps of 1.6 ms (600 pictures a second) the car had a sixth
//! of its engine, 94 km/h after 12 s of full throttle instead of 190. A sliding tyre is not set
//! back: its difference adds up, and the car pulled again as soon as it was steered (issue #2).
//! For a second after each slide the tyre goes over to gripping: set back by a growing part
//! each step, however short.
//!
//! Now a tyre is given the difference it would have in the game's full step (`STEP`), and is
//! set back by the time gone by, whatever the step's length. Steps of 10 ms are the game's own.

use recomp::rt::{Cpu, ECX, ESP, call_original};
use recomp::ver::Us;
use std::sync::Mutex;
use win32::platform::{arg, guest_call, mem};

/// The tyres' forces for one step (ecx the car's body, car + 0x5a0; 9 arguments, the eighth
/// the car, the sixth and seventh the slide's clock, a double).
pub const TYRES: Us = Us(0x454810);
const TYRES_ARGS: u32 = 9;
const SLIDE_ARG: u32 = 5;
/// The wheels' speeds (ecx the car) as the vectors `TYRES` takes (car + 0xc10), by the wheels'
/// angle.
const WHEEL_VECTORS: Us = Us(0x459c70);
/// The step's length in seconds (a double).
const STEP_TIME: Us = Us(0x839260);

/// The game's longest step in seconds, for which its numbers are made.
const STEP: f64 = 0.01;

/// The part of the car that `TYRES` changes.
const CAR_SIZE: usize = 0xf00;
/// In the car: the four wheels' speeds (doubles, m/s).
const WHEELS: u32 = 0xb90;
/// The slide's clock counts down (doubles): above `SLIDE_LONGEST` the tyres grip, from there to
/// 0 they slide, from 0 to - `SLIDE_BACK` they go over to gripping, then they grip.
const SLIDE_BACK: u32 = 0xcf0;
const SLIDE_LONGEST: u32 = 0xcf8;
/// The gear now and in the step before (0: neutral).
const GEAR: u32 = 0x4b0;
const GEAR_BEFORE: u32 = 0x4b4;
/// The brakes (bytes): with either the engine does not drive the wheels.
const BRAKES: [u32; 2] = [0x44b, 0x44f];
/// The car is on grass (dwords, either not 0).
const GRASS: [u32; 2] = [0x5cc, 0x5d0];

/// What the last step left: the car, which of its wheels were set back (bits), the wheels'
/// speeds, and its length in seconds.
#[derive(Clone, Copy)]
struct Last {
    car: u32,
    set_back: u32,
    wheels: [f64; 4],
    dt: f64,
}

const NO_STEP: Last = Last {
    car: 0,
    set_back: 0,
    wheels: [0.0; 4],
    dt: STEP,
};
static LAST: Mutex<Last> = Mutex::new(NO_STEP);

fn double(a: u32) -> f64 {
    let m = mem();
    f64::from_bits(m.rd32(a) as u64 | (m.rd32(a + 4) as u64) << 32)
}

fn set_double(a: u32, v: f64) {
    let (m, v) = (mem(), v.to_bits());
    m.wr32(a, v as u32);
    m.wr32(a + 4, (v >> 32) as u32);
}

fn wheels(car: u32) -> [f64; 4] {
    std::array::from_fn(|n| double(car + WHEELS + 8 * n as u32))
}

fn set_wheels(car: u32, v: [f64; 4]) {
    for (n, v) in v.into_iter().enumerate() {
        set_double(car + WHEELS + 8 * n as u32, v);
    }
}

/// How far the tyres grip by the slide's clock, 0 (slide) to 1: the part of the way to the
/// road's speed the game sets a wheel back in a step (`TYRES`' own tests).
fn grip(slide: f64, back: f64, longest: f64) -> f64 {
    if slide > longest || slide <= -back {
        1.0
    } else {
        (-slide / back).clamp(0.0, 1.0)
    }
}

/// The part of the way to the road's speed for a step of `dt` seconds, so that steps of `STEP`
/// together make `grip`.
fn set_back(grip: f64, dt: f64) -> f64 {
    1.0 - (1.0 - grip).powf(dt / STEP)
}

/// The speed a tyre is given, for a wheel that is at `wheel` over a road of `road` in a step of
/// `dt` seconds: with the difference that steps of `STEP` would hold. What changed since the
/// last step left the wheel at `last.0` (engine, brakes) is of this step's length; the rest
/// (grass, the car's own change of speed) is of the last one's, `last.1` seconds. A wheel
/// slowed down stops at a standstill, as in the game's own steps.
fn given(road: f64, wheel: f64, last: (f64, f64), grip: f64, dt: f64) -> f64 {
    if grip <= 0.0 {
        return wheel;
    }
    let full = |by: f64, dt: f64| by * set_back(grip, dt) / grip * STEP / dt;
    let v = road + full(wheel - last.0, dt) + full(last.0 - road, last.1);
    if v * road < 0.0 && wheel * road >= 0.0 {
        0.0
    } else {
        v
    }
}

/// The road's speed under each wheel in this step (None: not on the ground): the game's own
/// `TYRES` with gripping tyres sets the wheels to it. Everything it changed is put back.
fn road(c: &mut Cpu, car: u32) -> [Option<f64>; 4] {
    // no wheel's speed: a wheel left at it was not set
    const NONE: f64 = 1e300;
    let m = mem();
    let kept = m.slice(car, CAR_SIZE).to_vec();
    let (regs, stack) = (c.r, 4 * (1 + TYRES_ARGS as usize));
    let args = m.slice(regs[ESP], stack).to_vec();
    set_double(regs[ESP] + 4 + 4 * SLIDE_ARG, -double(car + SLIDE_BACK));
    for g in GRASS {
        m.wr32(car + g, 0);
    }
    set_wheels(car, [NONE; 4]);
    call_original(c, TYRES.at());
    let road = wheels(car).map(|v| (v != NONE).then_some(v));
    c.r = regs;
    m.slice(regs[ESP], stack).copy_from_slice(&args);
    m.slice(car, CAR_SIZE).copy_from_slice(&kept);
    road
}

/// The game's `TYRES`, by the time gone by (see the module's head).
pub fn tyres(c: &mut Cpu) {
    let car = arg(c, 7);
    let dt = double(STEP_TIME.at());
    let grip = grip(
        double(c.r[ESP] + 4 + 4 * SLIDE_ARG),
        double(car + SLIDE_BACK),
        double(car + SLIDE_LONGEST),
    );
    let last = std::mem::replace(&mut *LAST.lock().unwrap(), NO_STEP);
    if grip <= 0.0 || dt <= 0.0 {
        return call_original(c, TYRES.at());
    }
    let road = road(c, car);
    let set_back = (0..4)
        .filter(|&n| road[n].is_some())
        .fold(0, |b, n| b | 1 << n);
    if dt >= STEP {
        call_original(c, TYRES.at());
    } else {
        short_step(c, car, last, road, grip, dt);
    }
    *LAST.lock().unwrap() = Last {
        car,
        set_back,
        wheels: wheels(car),
        dt,
    };
}

/// `TYRES` for a step shorter than the game's full one.
fn short_step(c: &mut Cpu, car: u32, last: Last, road: [Option<f64>; 4], grip: f64, dt: f64) {
    let m = mem();

    // a difference that is not of this step's length stays as it is: a gear just engaged sets
    // the wheels to the engine's speed, a wheel that comes down from the air turns by itself
    let (gear, gear_before) = (m.rd32(car + GEAR) as i32, m.rd32(car + GEAR_BEFORE) as i32);
    let braked = BRAKES.iter().any(|&b| m.rd8(car + b) != 0);
    let engaged = gear != 0 && gear.wrapping_mul(gear_before) <= 0 && !braked;
    let ours = if last.car == car && !engaged {
        last.set_back
    } else {
        0
    };
    let own = wheels(car);
    set_wheels(
        car,
        std::array::from_fn(|n| match road[n] {
            Some(road) if ours >> n & 1 != 0 => {
                given(road, own[n], (last.wheels[n], last.dt), grip, dt)
            }
            _ => own[n],
        }),
    );
    let regs = c.r;
    c.r[ECX] = car;
    guest_call(c, WHEEL_VECTORS.at(), &[]);
    c.r = regs;
    set_wheels(car, own);

    call_original(c, TYRES.at());
    // set back by the step's part of the way, not by a whole step's
    let mut set = wheels(car);
    for n in 0..4 {
        if let Some(road) = road[n] {
            set[n] += (own[n] - road) * (grip - set_back(grip, dt));
        }
    }
    set_wheels(car, set);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_push_does_not_go_by_the_steps_length() {
        // an engine that makes the wheels faster by 6 m/s²
        for dt in [0.001, 0.002, 0.004, 0.0083, 0.01] {
            assert!((given(30.0, 30.0 + 6.0 * dt, (30.0, dt), 1.0, dt) - 30.06).abs() < 1e-9);
            assert!((given(-5.0, -5.0 - 6.0 * dt, (-5.0, dt), 1.0, dt) + 5.06).abs() < 1e-9);
        }
        // a sliding tyre holds its difference by itself
        assert_eq!(given(30.0, 42.0, (30.0, 0.001), 0.0, 0.001), 42.0);
    }

    #[test]
    fn steps_of_changing_length_push_alike() {
        // the grass took 8 m/s² from the wheel in the last step, the engine gave 6 in this one
        for (last, dt) in [
            (0.003, 0.001),
            (0.001, 0.003),
            (0.002, 0.002),
            (0.01, 0.001),
        ] {
            let left = 30.0 - 8.0 * last;
            let v = given(30.0, left + 6.0 * dt, (left, last), 1.0, dt);
            assert!((v - 29.98).abs() < 1e-9, "{last} {dt}");
        }
    }

    #[test]
    fn going_over_to_gripping_in_steps_of_any_length() {
        // the difference a tyre is given once it no longer changes, the engine making the
        // wheels faster by 6 m/s²: the same as in the game's steps
        for grip in [0.02, 0.3, 0.9, 1.0] {
            let held = |dt: f64| {
                let (mut e, mut push) = (0.0, 0.0);
                for _ in 0..20_000 {
                    let left = 30.0 + e;
                    e += 6.0 * dt;
                    push = given(30.0, 30.0 + e, (left, dt), grip, dt) - 30.0;
                    e *= 1.0 - set_back(grip, dt);
                }
                push
            };
            assert!((held(STEP) - 0.06 / grip).abs() < 1e-6);
            for dt in [0.001, 0.002, 0.007] {
                assert!((held(dt) - held(STEP)).abs() < 1e-6, "{grip} {dt}");
            }
        }
    }

    #[test]
    fn grip_by_the_slides_clock() {
        // just set, sliding, back, gripping (the game's numbers)
        let g = |t| grip(t, 1.0, 2.0 / 3.0);
        assert_eq!((g(0.9), g(0.5), g(0.0)), (1.0, 0.0, 0.0));
        assert!((g(-0.25) - 0.25).abs() < 1e-12);
        assert_eq!((g(-1.0), g(-3.0)), (1.0, 1.0));
    }

    #[test]
    fn a_braked_wheel_stops_at_a_standstill() {
        assert_eq!(
            given(0.1, 0.1 - 45.0 * 0.001, (0.1, 0.001), 1.0, 0.001),
            0.0
        );
        assert_eq!(
            given(-0.1, -0.1 + 45.0 * 0.001, (-0.1, 0.001), 1.0, 0.001),
            0.0
        );
        // one that turned round in the step itself goes on
        assert!(given(0.001, -0.005, (0.001, 0.001), 1.0, 0.001) < 0.0);
        // from a standstill
        assert!(given(0.0, 0.006, (0.0, 0.001), 1.0, 0.001) > 0.0);
    }
}
