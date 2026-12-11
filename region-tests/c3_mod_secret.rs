//! Case 3 -- `%` on a secret: lowered to `udiv` + `msub` on AArch64.
//! Crypto relevance: modular reduction. Status: to test.
use cst_time::cst_time;
use std::hint::black_box;

#[cst_time]
#[inline(never)]
fn reduce(secret: u64, modulus: u64) -> u64 {
    // `| 1`: non-zero modulus (branch-free, no division by zero).
    secret % (modulus | 1)
}

fn main() {
    println!("{}", reduce(black_box(0xdead_beef_cafe), black_box(65_521)));
}
