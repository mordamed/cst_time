//! Case 4 -- 128-bit division: lowered to a call to `__udivti3`.
//! Crypto relevance: field arithmetic on limbs (Curve25519). Status: check asm.
//!
//! AArch64 has no 128-bit divide, so the division becomes a call into
//! compiler-builtins: library code with its own loops and branches.
//! DIT does not fix a branch.
use cst_time::cst_time;
use std::hint::black_box;

#[cst_time]
#[inline(never)]
fn div_u128(secret: u128, divisor: u128) -> u128 {
    secret / (divisor | 1)
}

#[cst_time]
#[inline(never)]
fn rem_u128(secret: u128, modulus: u128) -> u128 {
    secret % (modulus | 1)
}

fn main() {
    let s = black_box(0x0123_4567_89ab_cdef_fedc_ba98_7654_3210u128);
    let p = black_box((1u128 << 127) - 1);
    println!("{} {}", div_u128(s, black_box(0xffff_ffff_ffff)), rem_u128(s, p));
}
