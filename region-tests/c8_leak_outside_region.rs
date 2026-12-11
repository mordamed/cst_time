//! Case 8 -- Leak outside the DIT region.
//! Crypto relevance: general. Status: to test.
//!
//! `#[cst_time]` only covers the body of the annotated function while its
//! guard is alive. Three ways for a secret-dependent instruction to escape:
//!   (a) an unmarked callee executed outside any marked function,
//!   (b) a closure built inside the region but executed after it,
//!   (c) a `dyn Trait` call: the target is unknown statically, so it cannot
//!       be verified even though DIT is still on.
use cst_time::cst_time;
use std::hint::black_box;

// (a) Unmarked callee.
#[inline(never)]
fn unmarked_div(secret: u32, public: u32) -> u32 {
    public / (secret | 1)
}

// (b) Closure escaping the region: the division runs after the guard dropped.
#[cst_time]
#[inline(never)]
fn make_divider(secret: u32) -> impl Fn(u32) -> u32 {
    move |public| public / (secret | 1)
}

// (c) Dynamic dispatch from a marked function.
trait Reducer {
    fn reduce(&self, secret: u32) -> u32;
}

struct DivReducer(u32);

impl Reducer for DivReducer {
    #[inline(never)]
    fn reduce(&self, secret: u32) -> u32 {
        self.0 / (secret | 1)
    }
}

#[cst_time]
#[inline(never)]
fn dyn_reduce(r: &dyn Reducer, secret: u32) -> u32 {
    r.reduce(secret)
}

fn main() {
    let s = black_box(7u32);
    let p = black_box(42u32);

    println!("(a) {}", unmarked_div(s, p));

    let f = make_divider(s);
    println!("(b) {}", f(p));

    let r: Box<dyn Reducer> = Box::new(DivReducer(p));
    println!("(c) {}", dyn_reduce(black_box(r.as_ref()), s));
}
