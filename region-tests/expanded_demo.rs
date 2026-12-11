#![feature(prelude_import)]
extern crate std;
#[prelude_import]
use std::prelude::rust_2021::*;
use cst_time::cst_time;
fn add(a: u64, b: u64) -> u64 {
    let _guard = ::cst_time::DitGuard::enable();
    a + b
}
fn main() {
    {
        ::std::io::_print(format_args!("{0}\n", add(2, 3)));
    };
}
