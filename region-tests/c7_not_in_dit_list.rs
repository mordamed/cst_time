//! Case 7 -- Instruction absent from the DIT list.
//! Crypto relevance: general. Status: check asm.
//!
//! FEAT_DIT only guarantees timing for an explicit list of instructions. Any
//! secret-dependent instruction outside it is not covered. Candidates below
//! (check each emitted instruction against the Arm ARM DIT list):
//! int->float conversion (`ucvtf`), `fsqrt`, float->int conversion (`fcvtzu`).
use cst_time::cst_time;
use std::hint::black_box;

#[cst_time]
#[inline(never)]
fn int_sqrt(secret: u64) -> u64 {
    // ucvtf -> fsqrt -> fcvtzu
    (secret as f64).sqrt() as u64
}

fn main() {
    println!("{}", int_sqrt(black_box(1u64 << 52)));
}
