#![no_std]

// Re-export the attribute so users write `use cst_time::cst_time;`
pub use cst_time_macro::cst_time;

/// RAII guard that enables ARM FEAT_DIT (`PSTATE.DIT`) for the lifetime of the
/// annotated function and restores the caller's previous DIT state on drop --
/// including on panic / unwind, since `Drop` runs on every exit path. On
/// non-aarch64 targets it only emits the region markers.
///
/// Region markers: the inline-asm templates carry the comments
/// [`MARK_ENTER`] / [`MARK_EXIT`]. They survive into LLVM IR (and LTO) as part
/// of the `asm sideeffect` string, which is how the `cst-time` LLVM pass
/// (`CstTimePass/`) finds the functions annotated with `#[cst_time]` and the
/// exact span of their DIT region, wherever the optimiser inlined them.
pub struct DitGuard {
    #[allow(dead_code)]
    prev: u64,
}

/// Marker comment at the start of the DIT region (keep in sync with the pass).
pub const MARK_ENTER: &str = "/* cst_time.enter */";
/// Marker comment at the end of the DIT region (keep in sync with the pass).
pub const MARK_EXIT: &str = "/* cst_time.exit */";

impl DitGuard {
    #[inline(always)]
    pub fn enable() -> Self {
        let prev: u64;

        #[cfg(target_arch = "aarch64")]
        unsafe {
            // NOTE (pre-send limitation): this assumes the CPU implements
            // FEAT_DIT. On a core without it, `msr DIT, #1` is UNDEFINED and
            // traps (illegal instruction). Phase-1 hardening: gate this on
            // runtime detection (HWCAP_DIT / ID_AA64PFR0_EL1.DIT) and fall back
            // to a no-op when the feature is absent.
            // Encoded without the `DIT` mnemonic, so that any LLVM assembler
            // accepts it whatever the target features: the base target
            // (ARMv8.0-A) does not enable FEAT_DIT, and `.arch_extension dit`
            // is only understood from LLVM 21 on (rustc >= 1.91), while the
            // `cst-time` pass plugin pins rustc 1.90 / LLVM 20.
            //   S3_3_C4_C2_5     = the DIT system register (bit 24)
            //   .inst 0xd503415f = `msr DIT, #1` (MSR immediate, PSTATE.DIT)
            // The disassembly is unchanged: `mrs xN, dit` / `msr dit, #0x1`.
            // Read the current DIT bit into `prev`, then turn DIT on.
            core::arch::asm!(
                "/* cst_time.enter */",
                "mrs {prev}, S3_3_C4_C2_5",
                ".inst 0xd503415f",
                prev = out(reg) prev,
            );
        }

        #[cfg(not(target_arch = "aarch64"))]
        {
            // No DIT switch off ARM: only the region marker. No `nomem`, so it
            // is a compiler barrier like the AArch64 version.
            unsafe { core::arch::asm!("/* cst_time.enter */", options(nostack, preserves_flags)) };
            prev = 0;
        }

        DitGuard { prev }
    }
}

impl Drop for DitGuard {
    #[inline(always)]
    fn drop(&mut self) {
        #[cfg(target_arch = "aarch64")]
        unsafe{
            // Restore the previous DIT bit (`msr dit, xN`; encoding: see `enable`).
            core::arch::asm!("/* cst_time.exit */", "msr S3_3_C4_C2_5, {}", in(reg) self.prev);
        }
        #[cfg(not(target_arch = "aarch64"))]
        unsafe {
            core::arch::asm!("/* cst_time.exit */", options(nostack, preserves_flags));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_builds_and_drops(){
        let _g = DitGuard::enable();
        // _g is dropped at the end of this scope
    }
}