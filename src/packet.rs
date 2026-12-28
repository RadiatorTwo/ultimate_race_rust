//! The cars keep their speed from picture to picture.
//!
//! In every picture the game sends each car's state as a packet and builds its table of cars
//! anew from the packets (0x47ea20), its own computer cars too, also without a network. A
//! packet holds less than the table (`PACK`): the place in whole millimetres, the turn as three
//! 16-bit angles, the speed as 16-bit numbers cut off after 10 binary digits. From 32 m/s on
//! such a number goes in steps of 0.03 m/s: at 250 pictures a second a computer car gains less
//! than that in a picture, all of it was cut off, and the car stayed at 115 km/h where it
//! reaches 290 at 30 pictures a second.
//!
//! Now a packet this computer has packed itself is unpacked to the values it was packed from.
//! The packets stay as they are, and so do the cars of other players.

use recomp::rt::{Cpu, ECX, EDX, call_original};
use recomp::ver::Us;
use std::sync::Mutex;
use win32::platform::mem;

/// Packs a car's state (edx) into a packet (ecx).
pub const PACK: Us = Us(0x47f370);
/// Unpacks a packet (edx) into a car's state (ecx).
pub const UNPACK: Us = Us(0x47f1c0);

/// Place, turn, speed and turning speed: in the packet, and in the state (13 floats).
const PACKED: std::ops::Range<u32> = 0x02..0x1d;
const STATE: std::ops::Range<u32> = 0x02..0x36;
/// From a car's state to its object's number (state: entry + 0x3d, number: entry + 4).
const NUMBER_BEFORE: u32 = 0x3d - 4;
/// More objects than a race has: the oldest is dropped.
const MOST: usize = 256;

/// The last packet of each object and what it was packed from.
struct Sent {
    number: u32,
    packed: Vec<u8>,
    state: Vec<u8>,
}

static SENT: Mutex<Vec<Sent>> = Mutex::new(Vec::new());

fn keep(sent: &mut Vec<Sent>, new: Sent) {
    match sent.iter_mut().find(|s| s.number == new.number) {
        Some(s) => *s = new,
        None => {
            if sent.len() >= MOST {
                sent.remove(0);
            }
            sent.push(new);
        }
    }
}

/// What a packet was packed from, if it is one of ours.
fn state_of<'a>(sent: &'a [Sent], packed: &[u8]) -> Option<&'a [u8]> {
    sent.iter()
        .find(|s| s.packed == packed)
        .map(|s| s.state.as_slice())
}

fn bytes(at: u32, part: std::ops::Range<u32>) -> &'static mut [u8] {
    mem().slice(at + part.start, part.len())
}

pub fn pack(c: &mut Cpu) {
    let (packet, car) = (c.r[ECX], c.r[EDX]);
    let state = bytes(car, STATE).to_vec();
    let number = mem().rd32(car - NUMBER_BEFORE);
    call_original(c, PACK.at());
    let packed = bytes(packet, PACKED).to_vec();
    keep(
        &mut SENT.lock().unwrap(),
        Sent {
            number,
            packed,
            state,
        },
    );
}

pub fn unpack(c: &mut Cpu) {
    let (car, packet) = (c.r[ECX], c.r[EDX]);
    call_original(c, UNPACK.at());
    if let Some(state) = state_of(&SENT.lock().unwrap(), bytes(packet, PACKED)) {
        bytes(car, STATE).copy_from_slice(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(number: u32, packed: u8, state: u8) -> Sent {
        Sent {
            number,
            packed: vec![packed; PACKED.len()],
            state: vec![state; STATE.len()],
        }
    }

    #[test]
    fn only_our_own_last_packet_gives_its_values_back() {
        let mut s = Vec::new();
        keep(&mut s, sent(7, 1, 10));
        keep(&mut s, sent(8, 2, 20));
        assert_eq!(state_of(&s, &[1; 27]), Some(&[10; 52][..]));
        assert_eq!(state_of(&s, &[2; 27]), Some(&[20; 52][..]));
        // another player's
        assert_eq!(state_of(&s, &[3; 27]), None);
        // the next packet of the same car takes the place of the one before
        keep(&mut s, sent(7, 4, 40));
        assert_eq!((s.len(), state_of(&s, &[1; 27])), (2, None));
        assert_eq!(state_of(&s, &[4; 27]), Some(&[40; 52][..]));
    }

    #[test]
    fn the_oldest_goes_first() {
        let mut s = Vec::new();
        for n in 0..MOST as u32 + 1 {
            keep(&mut s, sent(n, 0, 0));
        }
        assert_eq!((s.len(), s[0].number), (MOST, 1));
    }
}
