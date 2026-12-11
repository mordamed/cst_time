//! Case 10 -- Inputs the macro does not pin.
//! Crypto relevance: general (methods on field elements). Status: test.
//!
//! `#[cst_time]` passes plain `name: Type` arguments through `black_box`
//! after enabling DIT, so nothing computed from them can be hoisted above
//! the enable. `self` receivers and destructuring patterns are not pinned
//! (see the macro's doc comment): does LLVM move their uses out of the region?
use cst_time::cst_time;
use std::hint::black_box;

#[derive(Clone, Copy)]
struct Fe(u32);

impl Fe {
    // `self` by value: not pinned.
    #[cst_time]
    #[inline(never)]
    fn div_self(self, public: u32) -> u32 {
        public / (self.0 | 1)
    }

    // `&self`: not pinned.
    #[cst_time]
    #[inline(never)]
    fn div_ref(&self, public: u32) -> u32 {
        public / (self.0 | 1)
    }
}

// Destructuring pattern: not pinned.
#[cst_time]
#[inline(never)]
fn div_tuple((secret, public): (u32, u32)) -> u32 {
    public / (secret | 1)
}

fn main() {
    let fe = black_box(Fe(7));
    println!("{}", fe.div_self(black_box(42)));
    println!("{}", fe.div_ref(black_box(42)));
    println!("{}", div_tuple(black_box((7, 42))));
}
