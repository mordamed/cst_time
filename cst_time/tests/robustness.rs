//! Robustness tests for `#[cst_time]`: does `PSTATE.DIT` hold inside the region
//! and come back to the caller's state on every exit path?
//!
//! Run on AArch64 (or under QEMU user mode, which emulates FEAT_DIT):
//!
//! ```bash
//! CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
//! CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER="qemu-aarch64 -cpu max -L /usr/aarch64-linux-gnu" \
//! cargo test --target aarch64-unknown-linux-gnu --test robustness -- --test-threads=1
//! ```
//!
//! Each test runs on its own thread, and DIT is per-thread state, so every test
//! starts with DIT = 0.
#![cfg(target_arch = "aarch64")]

use cst_time::cst_time;
use std::cell::Cell;
use std::panic::catch_unwind;

/// Current value of PSTATE.DIT (0 or 1).
#[inline(never)]
fn dit() -> u64 {
    let v: u64;
    unsafe { core::arch::asm!("mrs {}, S3_3_C4_C2_5", out(reg) v) };
    (v >> 24) & 1
}

fn quiet_panics() {
    std::panic::set_hook(Box::new(|_| {}));
}

// ---------------------------------------------------------------------------
// 1. Normal return
// ---------------------------------------------------------------------------

#[cst_time]
fn plain(x: u64) -> u64 {
    assert_eq!(dit(), 1, "DIT must be on inside the region");
    x.wrapping_mul(3)
}

#[test]
fn t1_normal_return_restores() {
    assert_eq!(dit(), 0);
    plain(7);
    assert_eq!(dit(), 0, "DIT must be restored after a normal return");
}

// ---------------------------------------------------------------------------
// 2. Panic + unwind
// ---------------------------------------------------------------------------

#[cst_time]
fn panics(x: u64) -> u64 {
    if x > 0 {
        panic!("boom");
    }
    x
}

#[test]
fn t2_panic_unwind_restores() {
    quiet_panics();
    assert_eq!(dit(), 0);
    let r = catch_unwind(|| panics(1));
    assert!(r.is_err());
    assert_eq!(dit(), 0, "DIT must be restored after unwinding");
}

// ---------------------------------------------------------------------------
// 3. Nesting: inner region must not switch DIT off for the outer one
// ---------------------------------------------------------------------------

#[cst_time]
fn inner(x: u64) -> u64 {
    x + 1
}

#[cst_time]
fn outer(x: u64) -> u64 {
    let y = inner(x);
    assert_eq!(dit(), 1, "DIT must still be on in the outer region after inner returns");
    y
}

#[test]
fn t3_nested_keeps_outer_on() {
    outer(1);
    assert_eq!(dit(), 0);
}

// 3b. Inner panics, outer catches it and keeps working.
#[cst_time]
fn outer_catches(x: u64) -> u64 {
    let r = catch_unwind(|| panics(x));
    assert!(r.is_err());
    assert_eq!(dit(), 1, "DIT must still be on in the outer region after inner unwinds");
    x
}

#[test]
fn t3b_nested_panic_keeps_outer_on() {
    quiet_panics();
    outer_catches(1);
    assert_eq!(dit(), 0);
}

// ---------------------------------------------------------------------------
// 4. Early return and `?`
// ---------------------------------------------------------------------------

#[cst_time]
fn early(x: u64) -> u64 {
    if x == 0 {
        return 0;
    }
    x * 2
}

#[cst_time]
fn question(x: Option<u64>) -> Option<u64> {
    let v = x?;
    Some(v + 1)
}

#[test]
fn t4_early_return_and_question_mark() {
    early(0);
    assert_eq!(dit(), 0);
    question(None);
    assert_eq!(dit(), 0);
    question(Some(1));
    assert_eq!(dit(), 0);
}

// ---------------------------------------------------------------------------
// 5. Drop: where do destructors run?
// ---------------------------------------------------------------------------

thread_local! { static DIT_AT_DROP: Cell<Option<u64>> = const { Cell::new(None) }; }

struct Probe;
impl Drop for Probe {
    fn drop(&mut self) {
        DIT_AT_DROP.with(|c| c.set(Some(dit())));
    }
}

#[cst_time]
fn local_drop() -> u64 {
    let _p = Probe; // dropped at the end of the body
    1
}

#[test]
fn t5a_local_destructor_runs_under_dit() {
    local_drop();
    assert_eq!(DIT_AT_DROP.with(|c| c.get()), Some(1),
        "a local's destructor should run inside the region");
}

#[cst_time]
fn arg_drop(_p: Probe) -> u64 {
    // the argument is moved into the body closure and dropped there
    1
}

#[test]
fn t5b_argument_destructor() {
    arg_drop(Probe);
    assert_eq!(DIT_AT_DROP.with(|c| c.get()), Some(1),
        "an argument's destructor should run inside the region");
}

#[cst_time]
fn returns_probe() -> Probe {
    Probe
}

#[test]
fn t5c_returned_value_dropped_outside() {
    // Known limitation (documented, not a bug): a returned value is dropped by
    // the caller, outside the region.
    drop(returns_probe());
    assert_eq!(DIT_AT_DROP.with(|c| c.get()), Some(0));
}

// ---------------------------------------------------------------------------
// 6. Move & forget: the body must not be able to reach the guard
// ---------------------------------------------------------------------------

// Enforced at compile time since the guard is created with
// `Span::mixed_site()`: the body cannot name `_guard`, so it can neither
// `mem::forget` it nor move it out of the region. A runtime test would not
// compile; see tests/ui/{forget_guard,move_guard}.rs (tests/compile.rs).

// ---------------------------------------------------------------------------
// 7. Caller already had DIT on: restore must keep it on
// ---------------------------------------------------------------------------

fn set_dit(on: bool) {
    unsafe {
        if on {
            core::arch::asm!(".inst 0xd503415f" /* msr DIT, #1 */);
        } else {
            core::arch::asm!(".inst 0xd503405f" /* msr DIT, #0 */);
        }
    }
}

#[test]
fn t7_restores_previous_state_when_already_on() {
    set_dit(true);
    plain(1);
    assert_eq!(dit(), 1, "caller had DIT on: it must stay on");
    let _ = { quiet_panics(); catch_unwind(|| panics(1)) };
    assert_eq!(dit(), 1, "same after an unwind");
    set_dit(false);
}

// ---------------------------------------------------------------------------
// 8. Unwinding through several regions
// ---------------------------------------------------------------------------

#[cst_time]
fn outer_propagates(x: u64) -> u64 {
    panics(x) + 1
}

#[test]
fn t8_unwind_through_two_regions() {
    quiet_panics();
    assert!(catch_unwind(|| outer_propagates(1)).is_err());
    assert_eq!(dit(), 0);
}

fn unmarked_panics() {
    panic!("helper");
}

#[cst_time]
fn catches_unmarked(x: u64) -> u64 {
    assert!(catch_unwind(unmarked_panics).is_err());
    assert_eq!(dit(), 1, "an unmarked callee unwinding must not touch DIT");
    x
}

#[test]
fn t8b_unmarked_callee_panics_inside_region() {
    quiet_panics();
    catches_unmarked(1);
    assert_eq!(dit(), 0);
}

// ---------------------------------------------------------------------------
// 9. Destructors run during unwinding are still inside the region
// ---------------------------------------------------------------------------

#[cst_time]
fn panics_with_local(x: u64) -> u64 {
    let _p = Probe;
    if x > 0 {
        panic!("boom");
    }
    x
}

#[test]
fn t9_destructor_during_unwind_runs_under_dit() {
    quiet_panics();
    assert!(catch_unwind(|| panics_with_local(1)).is_err());
    assert_eq!(DIT_AT_DROP.with(|c| c.get()), Some(1));
    assert_eq!(dit(), 0);
}

// ---------------------------------------------------------------------------
// 10. Language features the macro must accept
// ---------------------------------------------------------------------------

#[cst_time]
fn generic<T: core::ops::Mul<Output = T> + Copy>(a: T, b: T) -> T {
    assert_eq!(dit(), 1);
    a * b
}

struct Acc(u64);
impl Acc {
    #[cst_time]
    fn get(&self) -> u64 {
        assert_eq!(dit(), 1);
        self.0
    }
    #[cst_time]
    fn add(&mut self, mut x: u64) {
        assert_eq!(dit(), 1);
        x += 1;
        self.0 += x;
    }
}

#[cst_time]
fn recursive(n: u64) -> u64 {
    assert_eq!(dit(), 1);
    if n == 0 { 0 } else { n + recursive(n - 1) }
}

#[cst_time]
#[inline(always)]
fn always_inlined(x: u64) -> u64 {
    assert_eq!(dit(), 1);
    x ^ 0x5a
}

#[cst_time]
fn destructuring((a, b): (u64, u64)) -> u64 {
    assert_eq!(dit(), 1);
    a + b
}

#[test]
fn t10_language_features() {
    assert_eq!(generic(3u64, 4), 12);
    assert_eq!(generic(3u32, 4), 12);
    let mut acc = Acc(1);
    assert_eq!(acc.get(), 1);
    acc.add(1);
    assert_eq!(acc.0, 3);
    assert_eq!(recursive(50), 1275);
    assert_eq!(always_inlined(0), 0x5a);
    assert_eq!(destructuring((2, 3)), 5);
    assert_eq!(dit(), 0);
}

// ---------------------------------------------------------------------------
// 11. Documented limits: code that leaves the region
// ---------------------------------------------------------------------------

#[cst_time]
fn make_closure(secret: u64) -> impl Fn() -> u64 {
    move || {
        DIT_AT_DROP.with(|c| c.set(Some(dit())));
        secret
    }
}

#[test]
fn t11a_escaping_closure_runs_without_dit() {
    // LIMIT: a closure built inside the region and called later runs outside it.
    let f = make_closure(5);
    f();
    assert_eq!(DIT_AT_DROP.with(|c| c.get()), Some(0));
}

#[cst_time]
fn spawns() -> u64 {
    std::thread::spawn(dit).join().unwrap()
}

#[test]
fn t11b_spawned_thread_state() {
    // DIT is per-thread. Observed value recorded here is QEMU user-mode
    // behaviour; re-check on real hardware (Linux clone() may copy PSTATE).
    let child = spawns();
    println!("DIT in a thread spawned inside the region: {child}");
    assert_eq!(dit(), 0);
}
