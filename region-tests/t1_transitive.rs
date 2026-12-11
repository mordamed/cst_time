//! Transitivity 1 -- what the `cst-time` LLVM pass must reach.
//! Status: test case for CstTimePass/ (run ./test_pass.sh there).
//!
//! Only `entry` is annotated. Everything it calls, directly or not, runs with
//! DIT on and must be marked and checked by the pass:
//!   (a) a direct call chain       entry -> level1 -> level2 (udiv in level2)
//!   (b) a function pointer        entry -> *op            (udiv in div_op)
//!   (c) a shared helper           also called by main, outside the region:
//!       still marked (it runs under DIT when called from `entry`)
//!   (d) a panic path              entry -> slice index -> panic_bounds_check
//! and NOT reach:
//!   (e) `outside`, only called by main after the region.
use cst_time::cst_time;
use std::hint::black_box;

#[inline(never)]
fn level2(secret: u64, public: u64) -> u64 {
    public / (secret | 1) // (a) non-DIT, two calls below the annotation
}

#[inline(never)]
fn level1(secret: u64, public: u64) -> u64 {
    level2(secret ^ 0x5a, public) + 1
}

#[inline(never)]
fn div_op(a: u64, b: u64) -> u64 {
    a / (b | 1) // (b) reached only through a function pointer
}

#[inline(never)]
fn add_op(a: u64, b: u64) -> u64 {
    a.wrapping_add(b)
}

#[inline(never)]
fn shared(x: u64) -> u64 {
    x.rotate_left(7) ^ 0x1234 // (c) fine: no non-DIT instruction
}

#[cst_time]
#[inline(never)]
fn entry(secret: u64, public: u64, op: fn(u64, u64) -> u64, table: &[u64; 4]) -> u64 {
    let a = level1(secret, public);
    let b = op(secret, public);
    let c = shared(secret);
    let d = table[(public as usize) % 8]; // (d) bounds check -> panic path
    a ^ b ^ c ^ d
}

#[inline(never)]
fn outside(secret: u64) -> u64 {
    secret / 3 + secret % black_box(5) // (e) must NOT be reported
}

fn main() {
    let ops: [fn(u64, u64) -> u64; 2] = [div_op, add_op];
    let op = ops[black_box(0usize) % 2];
    let t = [1, 2, 3, 4];
    let r = entry(black_box(7), black_box(2), op, &t);
    println!("{} {}", r, outside(black_box(r)) + shared(r));
}
