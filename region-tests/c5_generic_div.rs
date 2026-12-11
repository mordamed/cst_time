//! Case 5 -- Generic division through a trait (CurveForge style).
//! Crypto relevance: trait-heavy, macro-generated field code. Status: check asm.
//!
//! The division is hidden behind `core::ops::Div` / a user trait; which
//! instruction it becomes is only known after monomorphisation.
use cst_time::cst_time;
use core::ops::{Div, Rem};
use std::hint::black_box;

/// Minimal field-element trait, in the spirit of CurveForge.
trait FieldElement: Copy + Div<Output = Self> + Rem<Output = Self> {
    fn reduce(self, modulus: Self) -> Self {
        self % modulus
    }
}

impl FieldElement for u32 {}
impl FieldElement for u64 {}
impl FieldElement for u128 {}

#[cst_time]
#[inline(never)]
fn generic_div<T: FieldElement>(secret: T, divisor: T) -> T {
    secret / divisor
}

#[cst_time]
#[inline(never)]
fn generic_reduce<T: FieldElement>(secret: T, modulus: T) -> T {
    secret.reduce(modulus)
}

fn main() {
    println!("{}", generic_div(black_box(1000u32), black_box(7u32)));
    println!("{}", generic_reduce(black_box(1u64 << 63), black_box(65_521u64)));
    println!("{}", generic_div(black_box(1u128 << 100), black_box(12_345u128)));
}
