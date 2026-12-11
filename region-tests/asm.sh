#!/usr/bin/env bash
# Builds every case for AArch64 and writes:
#   asm/full/<case>.s  -- the raw rustc output (whole crate: main, std glue, ...)
#   asm/<case>.s       -- only the functions of the case, demangled, without directives
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
CASES="c1_div_secret c2_div_by_constant c3_mod_secret c4_u128_div c5_generic_div c6_subnormal_float c7_not_in_dit_list c8_leak_outside_region"
mkdir -p asm/full
for ex in ${1:-$CASES}; do
    cargo rustc -q --release --example "$ex" --target aarch64-unknown-linux-gnu -- --emit asm="asm/full/$ex.s"
    awk '
        /^_R[^:]*:$/ { keep = ($0 !~ /lang_start|backtrace|4main:|_4core|_3std|_5alloc/) ; if (keep) print ""; }
        keep && /\.cfi_endproc/ { keep = 0; next }
        !keep { next }
        /^\t\./ || /^\t\/\/(APP|NO_APP)$/ || /^\.L(func_|tmp)/ { next }
        { print }
    ' "asm/full/$ex.s" | c++filt | sed -E 's/\[[0-9a-f]{16}\]//g' > "asm/$ex.s"
done
