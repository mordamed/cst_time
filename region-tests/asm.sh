#!/usr/bin/env bash
# Assembly of every example at every optimisation level, one folder per level:
#
#   asm/O<level>/<case>.dis     disassembly of the LINKED binary built exactly as
#                               test_region.sh builds it (same flags, same
#                               target/region-<level> dir): the case's functions
#                               + everything they call, compiler-builtins such as
#                               __udivti3 included. This is what runs and what
#                               check_region.py analyses -- the authoritative view.
#   asm/O<level>/<case>.s       rustc's assembly for the case's own functions
#                               (demangled, directives stripped except `.inst`).
#                               Built with -C codegen-units=1 so that every
#                               function lands in one file: easier to read, but
#                               inlining may differ slightly from the .dis.
#   asm/O<level>/raw/<case>.s   rustc's raw output for that build (whole crate)
#
# Levels are those of test_region.sh: 0 1 2 3 s z 3+lto (fat LTO at -O3).
# Cases are all the [[example]] entries of Cargo.toml.
#
#   ./asm.sh                          # every case, every level
#   ./asm.sh c1_div_secret c9_naive_fence
#   LEVELS="0 3" ./asm.sh c4_u128_div
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
TARGET=aarch64-unknown-linux-gnu
LEVELS="${LEVELS:-0 1 2 3 s z 3+lto}"
if [[ $# -gt 0 ]]; then
    CASES="$*"
else
    CASES=$(awk -F'"' '/^\[\[example\]\]/{e=1} e && /^name *=/{print $2; e=0}' Cargo.toml)
fi

for lvl in $LEVELS; do
    opt=${lvl%+lto}
    lto=false; [[ $lvl == *+lto ]] && lto=fat
    export CARGO_PROFILE_RELEASE_OPT_LEVEL=$opt CARGO_PROFILE_RELEASE_LTO=$lto
    out="asm/O$lvl"
    mkdir -p "$out/raw"
    bin_dir="target/region-$lvl"   # shared with test_region.sh (same build, same cache)
    asm_dir="target/asm-$lvl"      # separate: different rustc flags
    for c in $CASES; do
        # 1. The tested binary -> .dis
        if ! cargo build -q --release --example "$c" --target $TARGET --target-dir "$bin_dir" 2>/dev/null; then
            echo "O$lvl $c: build failed" >&2
            continue
        fi
        python3 disasm.py "$bin_dir/$TARGET/release/examples/$c" "$c" > "$out/$c.dis"

        # 2. rustc's own assembly -> .s. rustc writes <case>-<hash>.s next to the
        #    binary and cargo caches it with the build, so an up-to-date
        #    (skipped) build still leaves it there.
        if ! cargo rustc -q --release --example "$c" --target $TARGET --target-dir "$asm_dir" \
             -- -C codegen-units=1 --emit asm,link 2>/dev/null; then
            echo "O$lvl $c: asm build failed" >&2
            continue
        fi
        s=$(ls -t "$asm_dir/$TARGET/release/examples/$c"-*.s 2>/dev/null | head -1)
        [[ -n $s ]] || { echo "O$lvl $c: no .s produced" >&2; continue; }
        cp "$s" "$out/raw/$c.s"
        # Demangle first, then keep only the case's own functions (selected by
        # name, so it also works with fat LTO, where std lands in the module).
        # `.inst` lines are kept: they are the raw-encoded `msr DIT` instructions.
        c++filt < "$out/raw/$c.s" | sed -E 's/\[[0-9a-f]+\]//g' | awk -v crate="$c" '
            /^[^\t .][^\t]*:$/ {
                name = substr($0, 1, length($0) - 1)
                keep = (index(name, crate "::") == 1 || index(name, "<" crate "::") == 1) \
                       && name !~ /::main$/
                if (keep) print ""
            }
            keep && /\.cfi_endproc/ { keep = 0; next }
            !keep { next }
            /^\t\.inst/ { print; next }
            /^\t\./ || /^\t\/\/(APP|NO_APP)$/ || /^\.L(func_|tmp)/ { next }
            { print }
        ' > "$out/$c.s"
        [[ -s $out/$c.s ]] || echo "O$lvl $c: warning: no function of the case in rustc's .s" >&2
    done
    echo "O$lvl: $(ls "$out"/*.dis 2>/dev/null | wc -l) case(s) -> $out/"
done
