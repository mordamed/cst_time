#!/usr/bin/env bash
# Full test suite for #[cst_time].
# Needs: rustup target aarch64-unknown-linux-gnu, qemu-user, gcc-aarch64-linux-gnu
#   (Ubuntu: apt install qemu-user gcc-aarch64-linux-gnu)
#
#   ./run_tests.sh          # known gaps skipped
#   ./run_tests.sh --gaps   # also run the known-gap tests (expected to fail)
set -uo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER="qemu-aarch64 -cpu max -L /usr/aarch64-linux-gnu"
GAPS=(); [[ ${1:-} == --gaps ]] && GAPS=(--include-ignored)
status=0

echo "== 1. Runtime: DIT state on every exit path (QEMU, -O0 and -O3)"
for p in "" --release; do
    cargo test -q $p --target aarch64-unknown-linux-gnu --test robustness -- --test-threads=1 "${GAPS[@]}" || status=1
done

echo "== 2. Compile time: what the macro accepts / rejects (host)"
cargo test -q -p cst_time --test compile -- "${GAPS[@]}" || status=1

echo "== 3. Cores without FEAT_DIT (expected: illegal instruction until runtime detection exists)"
B=$(ls -t target/aarch64-unknown-linux-gnu/release/deps/robustness-* | grep -v '\.d$' | head -1)
for cpu in neoverse-v1 neoverse-n1 cortex-a76; do
    if qemu-aarch64 -cpu "$cpu" -L /usr/aarch64-linux-gnu "$B" t1_normal_return_restores >/dev/null 2>&1; then
        echo "  $cpu: runs"
    else
        echo "  $cpu: CRASH (no FEAT_DIT)"
    fi
done

echo "== 4. Binary: are the watched instructions inside the region? (all opt-levels)"
../../PathologicalExamples/test_region.sh || status=1

exit $status
