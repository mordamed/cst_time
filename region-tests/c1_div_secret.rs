//! Case 1 -- Division by a secret divisor 
//! (prohibition C)
//! Crypto relevance: modular reduction. 
//! Status: demo done.
//! `udiv` latency may depend on its operands; `#[cst_time]` turns FEAT_DIT on
//! around the body so the division runs in data-independent time.
use cst_time::cst_time;
use std::hint::black_box;

#[cst_time]
#[inline(never)]
fn div_secret(secret_divisor: u32, public: u32) -> u32 {
    // `| 1`: odd, non-zero divisor (branch-free, no division by zero).
    public / (secret_divisor | 1)
}

fn main() {
    println!("{}", div_secret(black_box(7), black_box(42)));
}
