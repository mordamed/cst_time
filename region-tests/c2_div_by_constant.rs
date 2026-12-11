//! Case 2 -- Secret divided by a public constant (KyberSlash pattern).
//! Crypto relevance: ML-KEM / Kyber compression. Status: to test.
//!
//! LLVM usually rewrites `x / Q` into multiply-and-shift, but may keep a real
//! `udiv` depending on the optimisation level. Compare the asm at
//! opt-level 0 and 3.
use cst_time::cst_time;
use std::hint::black_box;

const Q: u32 = 3329; // ML-KEM modulus

#[cst_time]
#[inline(never)]
fn compress(secret_coeff: u32) -> u32 {
    // Kyber reference: t = (coeff << 1) + Q/2; t = t / Q;
    let t = (secret_coeff << 1) + Q / 2;
    t / Q
}

fn main() {
    println!("{}", compress(black_box(1234)));
}
