// A `mut` parameter must not trigger `unused_mut` after expansion: the macro
// moves `mut` from the signature to the rebinding through `black_box`.
#![deny(unused_mut)]
use cst_time::cst_time;

#[cst_time]
fn bump(mut x: u64) -> u64 {
    x += 1;
    x
}

fn main() {
    assert_eq!(bump(1), 2);
}
