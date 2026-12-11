//! Case 9 -- Why the macro needs barriers (negative control for test_region.sh).
//! Crypto relevance: general. Status: control.
//!
//! A naive region: `msr DIT` written as `asm!` with `options(nomem, nostack)`
//! and no `black_box` around the inputs or the result. Pure register
//! computations (here a `udiv`) may then be scheduled before the enable or
//! after the restore -- the "fences" question. `#[cst_time]` pins the body
//! with `black_box` on the inputs and the result; this file shows what
//! happens without that: once with `nomem` asm, once with the crate's own
//! `DitGuard` (default asm options) but no pins.
use std::hint::black_box;

#[inline(always)]
fn naive_enable() {
    unsafe { core::arch::asm!(".inst 0xd503415f" /* msr DIT, #1 */, options(nomem, nostack)) };
}

#[inline(always)]
fn naive_restore() {
    unsafe { core::arch::asm!(".inst 0xd503405f" /* msr DIT, #0 */, options(nomem, nostack)) };
}

#[inline(never)]
fn naive_div(secret: u32, public: u32) -> u32 {
    naive_enable();
    let r = public / (secret | 1);
    naive_restore();
    r
}

// Same, with the guard of the real crate (default `asm!` options, i.e. the
// asm may read/write memory) but without the macro's `black_box` pins.
#[inline(never)]
fn guard_without_pins(secret: u32, public: u32) -> u32 {
    let _g = cst_time::DitGuard::enable();
    public / (secret | 1)
}

fn main() {
    println!("{}", naive_div(black_box(7), black_box(42)));
    println!("{}", guard_without_pins(black_box(7), black_box(42)));
}
