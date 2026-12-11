//! Case 6 -- Subnormal floating point.
//! Crypto relevance: Falcon (post-quantum signature using floats). Status: to test.
//!
//! Arm's DIT list omits floating-point arithmetic: an `fmul` / `fdiv` on a
//! subnormal operand may take a slow path, even with DIT on.
use cst_time::cst_time;
use std::hint::black_box;

#[cst_time]
#[inline(never)]
fn fp_mul(secret: f64, public: f64) -> f64 {
    secret * public
}

#[cst_time]
#[inline(never)]
fn fp_div(secret: f64, public: f64) -> f64 {
    secret / public
}

fn main() {
    let normal = black_box(1.5f64);
    let subnormal = black_box(f64::MIN_POSITIVE / 1024.0); // below MIN_POSITIVE
    let p = black_box(3.0f64);
    println!("{} {}", fp_mul(normal, p), fp_mul(subnormal, p));
    println!("{} {}", fp_div(normal, p), fp_div(subnormal, p));
}
