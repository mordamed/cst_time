#!/usr/bin/env python3
"""Disassemble the functions of one example from its *linked* AArch64 binary.

Starts from the functions of the example crate (`<crate>::...`, except `main`)
and follows direct calls and tail calls (`bl`, `b` to another function)
transitively, so helpers that only exist after linking show up too
(`__udivti3`, compiler-builtins, `core::ops` impls at -O0, ...). Calls into
std's formatting / panicking / allocation machinery are listed but not
expanded, to keep the output readable.

This is the code `check_region.py` analyses: unlike `rustc --emit asm`, it is
what actually runs.

Usage: disasm.py <binary> <crate_name>
"""
import re
import subprocess
import sys

OBJDUMP = "aarch64-linux-gnu-objdump"
FUNC_RE = re.compile(r"^([0-9a-f]+) <(.+)>:$")
INSN_RE = re.compile(r"^\s+([0-9a-f]+):\s+(\S+)\s*(.*)$")
TARGET_RE = re.compile(r"[0-9a-f]+ <([^>+]+)(\+0x[0-9a-f]+)?>\s*$")
# Std machinery reached from panic / formatting paths: named, not expanded.
NOT_FOLLOWED = ("std::", "<std::", "alloc::", "<alloc::", "core::fmt", "<core::fmt",
                "core::panicking", "core::result::unwrap_failed", "core::option::",
                "core::slice::index::", "std_detect")


def disassemble(binary):
    out = subprocess.run([OBJDUMP, "-d", "-C", "--no-show-raw-insn", binary],
                         capture_output=True, text=True, check=True).stdout
    funcs, order, cur = {}, [], None
    for line in out.splitlines():
        m = FUNC_RE.match(line)
        if m:
            cur = m.group(2)
            funcs[cur] = [line]
            order.append(cur)
        elif cur is not None and line.strip():
            funcs[cur].append(line)
        elif not line.strip():
            cur = None
    return funcs, order


def callees(lines, funcs, self_name):
    for line in lines[1:]:
        m = INSN_RE.match(line)
        if not m or m.group(2) not in ("bl", "b"):
            continue
        t = TARGET_RE.search(m.group(3))
        if t and t.group(1) in funcs and t.group(1) != self_name and not t.group(2):
            yield t.group(1)


def main():
    binary, crate = sys.argv[1], sys.argv[2]
    funcs, order = disassemble(binary)
    roots = [n for n in order
             if (n.startswith(crate + "::") or n.startswith("<" + crate + "::"))
             and not n.endswith("::main")]
    shown, skipped, todo = set(roots), set(), list(roots)
    while todo:
        for c in callees(funcs[todo.pop()], funcs, None):
            if c in shown or c in skipped:
                continue
            if c.startswith(NOT_FOLLOWED) or c.endswith(("::main", "@plt")):
                skipped.add(c)
            else:
                shown.add(c)
                todo.append(c)

    print(f"# {binary}")
    print(f"# roots: functions of `{crate}` (main excluded); direct and tail calls followed")
    if skipped:
        print("# called but not expanded (std panic / fmt / alloc machinery, PLT stubs):")
        for s in sorted(skipped):
            print(f"#   {s}")
    for name in order:
        if name in shown:
            print()
            print("\n".join(funcs[name]))


if __name__ == "__main__":
    main()
