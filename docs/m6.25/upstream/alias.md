Is it supported to use the very same borrowed `Solid` twice in an intersection? I see different outcomes for `&a * &a` and `&a * &b` where `b` is constructed separately with identical dimensions.

Linux x86_64, Rust 1.100.1, release profile, `cadrum = { version = "=0.9.3", default-features = false }`, prebuilt OCCT 8.0.2 rev0. Run `cargo run --release` with:

```rust
use cadrum::{DVec3, Solid};

fn main() {
    let a = Solid::cube(DVec3::ZERO, DVec3::splat(10.));
    let b = Solid::cube(DVec3::ZERO, DVec3::splat(10.));
    println!("alias: {:?}", (&a * &a).build().map(|s| s.volume()));
    println!("distinct: {:?}", (&a * &b).build().map(|s| s.volume()));
}
```

```text
alias: Err(Boolean("BOPAlgo_CellsBuilder reported errors"))
distinct: Ok(999.9999999999998)
```

Mathematically I would expect one cube of volume 1000 in both cases. `build()` is fallible and I couldn't find a guarantee about repeated operands. For a caller constructing expressions from shared inputs it would help to know whether to reject this case up front, or whether the difference is unintended. Separately constructing the second cube works in this example. I haven't established a regression range or isolated the cause.
