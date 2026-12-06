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

/// Every hook: (address in the version that runs, function).
pub fn all() -> Vec<(u32, Hook)> {
    let table: &[(Us, Hook)] = &[(ERROR_HANDLER, error_handler)];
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
