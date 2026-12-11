//! Compile-time tests for `#[cst_time]` (host target is enough: they only
//! check what the macro accepts or rejects).

#[test]
fn rejected_constructs() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/async_rejected.rs");
}

#[test]
fn guard_is_unreachable_from_body() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/forget_guard.rs");
    t.compile_fail("tests/ui/move_guard.rs");
}

#[test]
fn mut_argument_raises_no_warning() {
    let t = trybuild::TestCases::new();
    t.pass("tests/ui/mut_arg_no_warning.rs");
}
