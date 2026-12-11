# cst_time_macro

Procedural macro behind [`cst_time`](https://crates.io/crates/cst_time).

**Do not depend on this crate directly.** Add `cst_time` instead, which
re-exports the attribute together with the runtime guard it expands to:

```toml
[dependencies]
cst_time = "0.1"
```

See the [`cst_time` README](https://crates.io/crates/cst_time) for usage,
guarantees and limitations (including the `SIGILL` warning for cores without
FEAT_DIT in 0.1.x).

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at your option.
