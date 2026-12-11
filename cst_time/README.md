# cst_time

`#[cst_time]` runs a function with **ARM FEAT_DIT** (Data Independent Timing)
enabled, and restores the caller's DIT state on every exit path.

> **⚠️ 0.1.x crashes on cores without FEAT_DIT.**
> `msr DIT` is executed unconditionally: on a core that does not implement
> FEAT_DIT (anything before ARMv8.4-A, e.g. Cortex-A76 / Raspberry Pi 5,
> Neoverse-N1 / AWS Graviton2) the process is killed with `SIGILL`.
> Runtime detection (`HWCAP_DIT`, no-op fallback) is planned for 0.2.
> FEAT_DIT is present on e.g. Apple M1 and later, and Neoverse-V1 / AWS Graviton3.

> **Experimental.** This crate is a research prototype (master's thesis on
> constant-time Rust). It enables a hardware mode; it does **not** prove that
> your code is constant-time. Read [What it does not do](#what-it-does-not-do).

## Usage

```toml
[dependencies]
cst_time = "0.1"
```

```rust
use cst_time::cst_time;

#[cst_time]
fn ct_select(mask: u64, a: u64, b: u64) -> u64 {
    // runs with PSTATE.DIT = 1
    (a & mask) | (b & !mask)
}
```

On non-`aarch64` targets the attribute compiles to a no-op guard, so the same
code builds everywhere.

## What it does

FEAT_DIT is a per-thread `PSTATE` bit, settable from user space (EL0). While it
is set, the instructions Arm lists as *data-independent-time* (integer
add/sub/logic, shifts, `MUL`/`MADD`/`UMULH`, `CSEL`, loads and stores, …) take a
time that does not depend on their operand values.

The attribute rewrites the function so that:

- **DIT is on for the whole body**: `mrs` saves the current DIT bit, then
  `msr DIT, #1`; an RAII guard restores the saved value with `msr DIT, xN`.
- **Every exit restores it**: normal return, early `return`, `?`, and
  **panic/unwind** (the guard's `Drop` runs during unwinding, including through
  several nested regions).
- **Nesting is safe**: an inner region restores the *previous* state, so it
  never switches DIT off for an enclosing region (or for a caller that already
  had DIT on).
- **Callees are covered**: DIT is thread state, so everything the body calls,
  directly or not, runs with DIT on.
- **Secret computations stay inside the region**: arguments are pinned with
  `core::hint::black_box` after DIT is enabled, and the result is pinned before
  it is restored, so LLVM cannot hoist a computation above `msr DIT, #1` or sink
  it below the restore.
- **The guard cannot be leaked**: it is created with `Span::mixed_site()`
  hygiene, so the body cannot name it to `mem::forget` it or move it out of the
  region (this is a compile error).
- **Destructors of locals and arguments** run inside the region, including
  during unwinding.

## What it does not do

- **No verification.** The crate does not check that your code is
  constant-time. Secret-dependent **branches** and secret-dependent **memory
  addresses** (table lookups, e.g. an AES S-box) still leak, with or without
  DIT. Use constant-time idioms (e.g. [`subtle`](https://crates.io/crates/subtle))
  and inspect the generated assembly.
- **DIT does not cover every instruction.** `UDIV`/`SDIV` (so `/` and `%` on
  integers, including `u128` and generic division) and floating-point
  arithmetic are **not** on Arm's DIT list: they may still have
  operand-dependent timing with DIT on. Enabling DIT is necessary, not
  sufficient.
- **Code that leaves the region runs without the guarantee**:
  - a returned value is dropped by the caller, outside the region;
  - a closure created inside and called later runs outside;
  - a thread spawned inside the region does not inherit the region.
- **`black_box` is best-effort.** It is an optimisation barrier, not a language
  guarantee. Also, `self` and destructuring argument patterns
  (`(a, b): (u64, u64)`) are not pinned, so their uses may still be scheduled
  outside the region. Only the emitted machine code is authoritative.
- **`async fn` is rejected** (a region cannot span `.await` points).
- **Only AArch64.** x86 DOITM requires a privileged MSR and cannot be enabled
  from user code; RISC-V Zkt has no switch. Neither is handled.
- **Out of scope**: speculative execution (Spectre), power/EM side channels.

## Testing

The repository's test suite runs under QEMU user mode (`-cpu max`, at `-O0` and
`-O3`) and checks the DIT bit at every exit path above. It also checks on the
compiled binary, at several optimisation levels, that the watched instructions
stay between the two `msr` instructions.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
