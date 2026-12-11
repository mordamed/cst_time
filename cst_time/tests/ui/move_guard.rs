// Same as forget_guard.rs, but moving the guard out of the region.
use cst_time::cst_time;

#[cst_time]
fn f(x: u64) -> u64 {
    let stolen = _guard;
    std::thread_local! { static KEEP: std::cell::RefCell<Vec<Box<dyn std::any::Any>>> = Default::default(); }
    KEEP.with(|k| k.borrow_mut().push(Box::new(stolen)));
    x
}

fn main() {}
