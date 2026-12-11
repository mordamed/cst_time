# Pathological cases (prohibition C)

Small examples that exercise `#[cst_time]` and the places where the DIT region
can break (secret division, `u128`, generics, floats, leaks out of the region,
naive fences, unpinned inputs, transitivity).

```bash
./test_region.sh        # are the watched instructions inside the DIT region? (all opt-levels)
./asm.sh                # assembly of every case at every opt-level
```

`asm.sh` writes one folder per optimisation level (`0 1 2 3 s z 3+lto`):

| File | Content |
|---|---|
| `asm/O<level>/<case>.dis` | disassembly of the **linked** binary, built exactly as `test_region.sh` builds it: the case's functions and everything they call (e.g. `__udivti3`). What actually runs; what `check_region.py` analyses. |
| `asm/O<level>/<case>.s` | rustc's assembly for the case's own functions (one codegen unit, demangled, `.inst` kept: that is the raw-encoded `msr DIT`). Easier to read; inlining may differ slightly from the `.dis`. |
| `asm/O<level>/raw/<case>.s` | rustc's raw output (whole crate). |

```bash
./asm.sh c1_div_secret c9_naive_fence      # some cases only
LEVELS="0 3" ./asm.sh c4_u128_div          # some levels only
```
