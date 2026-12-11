#!/usr/bin/env python3
"""Check, on the linked AArch64 binary, which instructions run inside the DIT region.

For every function of the example crate (and every helper it calls), the script
computes the possible values of PSTATE.DIT at each instruction with a small
abstract interpretation over the control-flow graph:

  * `msr dit, #1`  pushes the current state and sets DIT = 1 (guard enable);
  * `msr dit, xN`  pops the saved state (guard restore);
  * `msr dit, #0`  sets DIT = 0;
  * a direct call (`bl f`) propagates the caller's state to f's entry;
  * a function nobody calls directly (main, vtable methods, escaping closures)
    may start with DIT = 0.

Each "watched" instruction (division, multiplication, floating point) is then
reported as IN (DIT = 1 on every path), OUT (DIT = 0 on every path) or MIXED.
It also says whether the instruction is on Arm's DIT list: an unlisted
instruction (udiv, sdiv, fdiv, ...) inside the region is still variable-time.

Usage: check_region.py <binary> <crate_name>
Exit status: 0 always (this is a report; the expectations live in test_region.sh).
"""
import re
import subprocess
import sys
from collections import defaultdict

OBJDUMP = "aarch64-linux-gnu-objdump"

# Instructions worth watching (prohibition C candidates).
WATCH = {
    "udiv", "sdiv",
    "mul", "madd", "msub", "mneg", "umulh", "smulh", "umull", "smull",
    "umaddl", "smaddl", "umsubl", "smsubl",
    "fdiv", "fsqrt", "fmul", "fadd", "fsub", "fmadd", "fmsub", "fnmul",
}
# Data-independent-timing instructions per the Arm ARM DIT list (integer
# subset relevant here). Division and FP arithmetic are NOT listed.
DIT_LISTED = {
    "mul", "madd", "msub", "mneg", "umulh", "smulh", "umull", "smull",
    "umaddl", "smaddl", "umsubl", "smsubl",
}

COND_BRANCH = re.compile(r"^(b\.\w+|cbz|cbnz|tbz|tbnz)$")
FUNC_RE = re.compile(r"^([0-9a-f]+) <(.+)>:$")
INSN_RE = re.compile(r"^\s+([0-9a-f]+):\s+(\S+)\s*(.*)$")
TARGET_RE = re.compile(r"([0-9a-f]+) <(.+)>\s*$")


def disassemble(binary):
    out = subprocess.run([OBJDUMP, "-d", "-C", "--no-show-raw-insn", binary],
                         capture_output=True, text=True, check=True).stdout
    funcs, cur = {}, None
    for line in out.splitlines():
        m = FUNC_RE.match(line)
        if m:
            cur = m.group(2)
            funcs[cur] = []
            continue
        m = INSN_RE.match(line)
        if m and cur is not None:
            ops = m.group(3).split("//")[0].strip()
            funcs[cur].append((int(m.group(1), 16), m.group(2), ops))
    return funcs


def branch_target(ops):
    m = TARGET_RE.search(ops)
    return (int(m.group(1), 16), m.group(2)) if m else (None, None)


# Abstract state: frozenset of (cur, stack) pairs, where stack is a tuple.
def transfer(state, mnem, ops):
    if mnem != "msr" or not ops.startswith("dit"):
        return state
    arg = ops.split(",", 1)[1].strip()
    new = set()
    for cur, stack in state:
        if arg == "#0x1":
            new.add((1, stack + (cur,)))
        elif arg == "#0x0":
            new.add((0, stack))
        elif stack:  # restore from a register: pop the saved value
            new.add((stack[-1], stack[:-1]))
        else:  # restore without a matching enable: unknown value
            new.add((0, stack))
            new.add((1, stack))
    return frozenset(new)


RESTORERS = set()  # functions whose net effect is a guard restore (pop)
ENABLERS = set()   # functions whose net effect is a guard enable (push)


def summarise(funcs):
    for name, insns in funcs.items():
        msrs = [ops.split(",", 1)[1].strip() for _, m, ops in insns
                if m == "msr" and ops.startswith("dit")]
        if msrs and all(a.startswith("x") for a in msrs):
            RESTORERS.add(name)
        elif msrs and all(a == "#0x1" for a in msrs):
            ENABLERS.add(name)


def apply_call(state, callee):
    if callee in RESTORERS:
        return transfer(state, "msr", "dit, x0")
    if callee in ENABLERS:
        return transfer(state, "msr", "dit, #0x1")
    return state


def analyse_function(insns, entry):
    """Return {addr: state} and {callee_name: state at call site}."""
    if not insns:
        return {}, {}
    addrs = [a for a, _, _ in insns]
    index = {a: i for i, a in enumerate(addrs)}
    succ = defaultdict(list)
    for i, (a, mnem, ops) in enumerate(insns):
        nxt = addrs[i + 1] if i + 1 < len(addrs) else None
        if mnem in ("ret", "br") or (mnem == "b" and branch_target(ops)[0] not in index):
            continue  # return / tail call / indirect jump
        if mnem == "b":
            succ[a].append(branch_target(ops)[0])
            continue
        if COND_BRANCH.match(mnem):
            t = branch_target(ops)[0]
            if t in index:
                succ[a].append(t)
        if nxt is not None:
            succ[a].append(nxt)

    state_in = {addrs[0]: entry}
    work = [addrs[0]]
    calls = defaultdict(frozenset)
    while work:
        a = work.pop()
        _, mnem, ops = insns[index[a]]
        out = transfer(state_in[a], mnem, ops)
        if mnem == "bl" or (mnem == "b" and branch_target(ops)[0] not in index):
            name = branch_target(ops)[1]
            if name:
                calls[name] = calls[name] | state_in[a]
                if mnem == "bl":
                    out = apply_call(out, name)
        for s in succ[a]:
            old = state_in.get(s, frozenset())
            merged = old | out
            if merged != old:
                state_in[s] = merged
                work.append(s)
    return state_in, calls


def main():
    binary, crate = sys.argv[1], sys.argv[2]
    funcs = disassemble(binary)
    summarise(funcs)
    entry = defaultdict(frozenset)
    for name in funcs:
        entry[name] = frozenset({(0, ())})  # anyone may be called with DIT off...
    called = set()
    results = {}
    # ...until we know its direct callers: iterate to a fixpoint.
    for _ in range(20):
        new_entry = defaultdict(frozenset)
        all_calls = defaultdict(frozenset)
        for name, insns in funcs.items():
            state, calls = analyse_function(insns, entry[name])
            results[name] = state
            for callee, st in calls.items():
                base = callee.split("+")[0]
                all_calls[base] |= frozenset((c, ()) for c, _ in st)
        called = set(all_calls)
        for name in funcs:
            new_entry[name] = all_calls[name] if name in called else frozenset({(0, ())})
        if new_entry == entry:
            break
        entry = new_entry

    def interesting(name):
        if name.startswith(crate + "::") or name.startswith("<" + crate + "::"):
            return True
        # anything reached from inside a region (core::ops impls at -O0,
        # compiler-rt helpers such as __udivti3, ...)
        return any(c == 1 for c, _ in entry[name])

    for name in sorted(funcs, key=lambda n: funcs[n][0][0] if funcs[n] else 0):
        if not interesting(name):
            continue
        rows = []
        for a, mnem, ops in funcs[name]:
            if mnem not in WATCH:
                continue
            vals = {c for c, _ in results[name].get(a, frozenset())}
            where = "IN" if vals == {1} else "OUT" if vals == {0} else "MIXED" if vals else "DEAD"
            listed = "listed" if mnem in DIT_LISTED else "NOT-LISTED"
            rows.append(f"    {a:#x}  {mnem:<6} {ops:<28} {where:<5} {listed}")
        if rows:
            print(name)
            print("\n".join(rows))


if __name__ == "__main__":
    main()
