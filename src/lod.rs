//! Cars with their full model at every distance.
//!
//! The game has four models of a car (~170, 74, 50 and 35 faces) and takes one by the distance
//! (0x47bb90): the second from 20 m on, the third from 25 m, from 30 m the last, a box without
//! round wheels. That was made for 640x480; in today's resolutions the cars ahead change their
//! shape in plain sight. Now they always get the first one.
//!
//! What a picture is made of goes into two lists of fixed size (0x48ad10): 4500 faces, of which
//! cars and objects may fill 3000; what comes after that is left out. Eight full cars at the
//! castle's start fill 2485, so the lists are made twice as long.

use recomp::rt::{Cpu, ESP, call_original};
use recomp::ver::Us;
use win32::platform::mem;

/// Draws a car: ecx its model; on the stack the square of its distance (a double), the car.
/// The distance is used for the model's level alone.
pub const CAR_DRAW: Us = Us(0x47bb90);
/// Makes the lists of faces and vertices: (`LIST_SIZE` + 150) * 10 faces, four times as many
/// vertices.
pub const MAKE_LISTS: Us = Us(0x48ad10);

/// The view's distance (300), from which the lists' size is made too.
const LIST_SIZE: Us = Us(0x53476c);

/// The `LIST_SIZE` that makes lists twice as long as `own` does.
fn doubled(own: u32) -> u32 {
    (own + 150) * 2 - 150
}

/// 0x47bb90: the car drawn as if it were at the camera.
pub fn car_draw(c: &mut Cpu) {
    let distance = c.r[ESP] + 4;
    let m = mem();
    m.wr32(distance, 0);
    m.wr32(distance + 4, 0);
    call_original(c, CAR_DRAW.at());
}

/// 0x48ad10: lists twice as long; the view's distance stays.
pub fn make_lists(c: &mut Cpu) {
    let m = mem();
    let own = m.rd32(LIST_SIZE.at());
    m.wr32(LIST_SIZE.at(), doubled(own));
    call_original(c, MAKE_LISTS.at());
    m.wr32(LIST_SIZE.at(), own);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_twice_as_long() {
        let faces = |size: u32| (size + 150) * 10;
        assert_eq!(faces(300), 4500);
        assert_eq!(faces(doubled(300)), 9000);
    }
}
