//! Every car with its shadow.
//!
//! The game gives a shadow only to the cars nearest to the camera, by its Detail Settings
//! (SHADOW): none with NONE, 2 with LOW, 8 with HIGH. With LOW the shadows of the cars ahead
//! appeared and went in plain sight. Now LOW has the 8 of HIGH, which is all the game's table
//! and a picture's list hold, and all the cars of a race against the computer.
//!
//! By night the same table holds the cars whose headlights light the road: 1, 2 or 4 by the same
//! setting. That stays as it is: with the lights of all eight, the cars behind light everything
//! around the player's car, and the night looks like day.

use recomp::rt::{Cpu, call_original};
use recomp::ver::Us;
use win32::platform::mem;

/// Adds a car to the table of the nearest: ecx the view, edx the car; on the stack its model,
/// whether it is the player's own seen from inside, whether it is a ghost.
pub const ADD: Us = Us(0x4815c0);

/// The setting: 1 NONE, 2 LOW, 3 HIGH.
const SETTING: Us = Us(0x509ea4);
const LOW: u32 = 2;
const HIGH: u32 = 3;
/// How dark the sun's shadows are (0...80); 0 by night: headlights instead of shadows.
const SUN_SHADOW: Us = Us(0x555f84);

/// The setting the table is filled by.
fn setting_used(setting: u32, sun_shadow: u32) -> u32 {
    if setting == LOW && sun_shadow != 0 { HIGH } else { setting }
}

/// 0x4815c0: by day the eight nearest with LOW too.
pub fn add(c: &mut Cpu) {
    let m = mem();
    let own = m.rd32(SETTING.at());
    m.wr32(SETTING.at(), setting_used(own, m.rd32(SUN_SHADOW.at())));
    call_original(c, ADD.at());
    m.wr32(SETTING.at(), own);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_has_as_many_shadows_as_high_by_day_only() {
        assert_eq!(setting_used(LOW, 80), HIGH);
        assert_eq!(setting_used(LOW, 0), LOW);
        for own in [1, HIGH] {
            assert_eq!((setting_used(own, 80), setting_used(own, 0)), (own, own));
        }
    }
}
