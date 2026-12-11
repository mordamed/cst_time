use cst_time::cst_time;

/// Division by a SECRET divisor -- prohibition C (operand-dependent latency),
/// the one constant-time leak that software masking cannot fix. `#[cst_time]`
/// sets ARM FEAT_DIT (`PSTATE.DIT`) around the body, so the `udiv` runs in
/// data-independent time on a DIT-capable core. Inspect the emitted asm with:
///
///   cargo rustc --release --example demo --target aarch64-unknown-linux-gnu -- --emit asm
///
/// and look for `msr DIT, #1` in the prologue and `msr DIT, x<n>` restoring it
/// around the division -- mirrors ct-assay target t4_div.
#[cst_time]
#[inline(never)]
fn div_secret(secret_divisor: u32, public: u32) -> u32 {
    // `| 1` forces an odd, non-zero divisor (branch-free, avoids UB) while
    // preserving the variable-latency division.
    public / (secret_divisor | 1)
}

fn main() {
    println!("{}", div_secret(7, 42));
}
