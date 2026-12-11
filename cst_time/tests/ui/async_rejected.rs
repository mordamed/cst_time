// `#[cst_time]` must reject `async fn`: the body would run across several
// `poll` calls, interleaved with other tasks, outside the DIT region.
use cst_time::cst_time;

#[cst_time]
async fn f(x: u64) -> u64 {
    x
}

fn main() {}
