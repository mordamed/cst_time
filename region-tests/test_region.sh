#!/usr/bin/env bash
# Region test ("fences"): for every case and every optimisation level, check
# on the linked binary that the watched instructions of the case run inside
# the DIT region. Uses check_region.py.
#
# Output: one line per (case, opt-level) with counts
#   IN / OUT / MIXED  -- where the watched instructions run
#   unlisted-IN       -- variable-time instructions inside the region
#                        (DIT on, but DIT does not cover them)
# and PASS/FAIL against the expectation below.
#
#   ./test_region.sh            # all cases, all levels
#   ./test_region.sh c1_div_secret
set -uo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
TARGET=aarch64-unknown-linux-gnu
CASES="${1:-demo c1_div_secret c2_div_by_constant c3_mod_secret c4_u128_div c5_generic_div c6_subnormal_float c7_not_in_dit_list c8_leak_outside_region c9_naive_fence c10_unpinned_inputs}"
LEVELS="0 1 2 3 s z 3+lto"

# Cases that are expected to leave the region (documented limits): the
# checker must report the leak.
EXPECT_OUT="c8_leak_outside_region"
# Negative controls (code written WITHOUT the macro's barriers): a leak is
# reported for information, it does not fail the run.
CONTROL="c9_naive_fence"

mkdir -p region-reports
fail=0
printf "%-24s %-6s %4s %4s %6s %12s  %s\n" case opt IN OUT MIXED unlisted-IN result
for lvl in $LEVELS; do
    opt=${lvl%+lto}
    lto=false; [[ $lvl == *+lto ]] && lto=fat
    tdir="target/region-$lvl"
    for c in $CASES; do
        if ! CARGO_PROFILE_RELEASE_OPT_LEVEL=$opt CARGO_PROFILE_RELEASE_LTO=$lto \
             cargo build -q --release --example "$c" --target $TARGET --target-dir "$tdir" 2>/dev/null; then
            printf "%-24s %-6s build failed\n" "$c" "$lvl"; fail=1; continue
        fi
        rep="region-reports/$c.O$lvl.txt"
        python3 check_region.py "$tdir/$TARGET/release/examples/$c" "$c" > "$rep"
        # main() only prints: ignore watched instructions that belong to it.
        body=$(awk '/^[^ ]/{f=($0 !~ /::main$/)} f && /^ /' "$rep")
        in=$(grep -c ' IN ' <<<"$body"); out=$(grep -c ' OUT ' <<<"$body")
        mixed=$(grep -c ' MIXED ' <<<"$body"); unl=$(grep -c ' IN .*NOT-LISTED' <<<"$body")
        if [[ " $CONTROL " == *" $c "* ]]; then
            res=$([[ $out -gt 0 ]] && echo "INFO (control: udiv moved out of the region)" || echo "INFO (control: no move at this level)")
        elif [[ " $EXPECT_OUT " == *" $c "* ]]; then
            res=$([[ $out -gt 0 ]] && echo "PASS (leak detected, expected)" || echo "FAIL (leak not detected)")
        else
            res=$([[ $out -eq 0 && $mixed -eq 0 ]] && echo PASS || echo FAIL)
        fi
        [[ $res == FAIL* ]] && fail=1
        printf "%-24s %-6s %4s %4s %6s %12s  %s\n" "$c" "$lvl" "$in" "$out" "$mixed" "$unl" "$res"
    done
done
exit $fail
