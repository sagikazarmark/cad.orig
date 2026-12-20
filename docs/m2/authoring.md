# Add a component: square foot

The Studio **Add component** buttons, generated fields, validation and
worker dispatch use the same [registry](../../crates/generators/src/assembly.rs).
Use this extension point for a single printable solid such as a spacer or
pad. For a fixed multi-part product use the
[top-level generator API](../m1/adding-a-generator.md) instead.

Try this in a disposable copy inside `devenv shell`. The extension is
deliberately absent from the shipped allowlist. You will need the browser
and engine variables from [testing](testing.md).

```bash
mkdir -p out
work=$(mktemp -d "$PWD/out/pad.XXXXXXXX")
git archive HEAD | tar -xf - -C "$work"
export OCCT_CACHE="$PWD/target/occt-cache"
cd "$work"
cp examples/pad.rs crates/generators/src/assembly/pad.rs
```

In `crates/generators/src/assembly.rs` declare the module alongside the
other imports and extend the component list:

```rust
mod pad;
static COMPONENTS: LazyLock<Vec<Component>> = LazyLock::new(|| {
    vec![component::<Plate>(), component::<Washer>(), component::<pad::Pad>()]
});
```

The [complete example](../../examples/pad.rs) has just two fields, `side`
and `height`. Serde rejects extra fields; Schemars supplies bounds, units
and help. `Default` seeds a new definition. Choose a unique stable
`Parameters::ID` and bump `VERSION` for incompatible changes. For coupled
dimensions add `Parameters::validate` with a stable diagnostic code and
JSON Pointer, as in `Plate`'s edge margin rule. The current headless
validator checks the [M1 subset](../m1/parameters.md); add tests for the
limits you depend on. Keep schemas inline and trusted.

`Build` is compiled only with `kernel`. The registry requires one local
part placed once at identity. The pad's base lies at Z = 0 and its centre
is on the Z axis. Use `Part::print` if it needs a separate print pose.
The host sets definition ID, name and reference flag, looks up the
[cached local geometry](cache.md) and places copies. All geometry inputs
must be in the design. Keep mutable external state out of the builder.

```sh
npm ci
cargo test --locked --release -p dioxus-parameters
sh scripts/ui.sh studio
sh scripts/worker.sh
scripts/verified.sh cargo build --locked --release -p cad-cli
node scripts/recipe2.mjs
target/release/cad validate out/tutorial/design.json --json
target/release/cad generate out/tutorial/design.json --out out/pad --format step
```

The test adds **Square foot**, checks the actual input style, rejects
4 mm, sets the side to 12 mm, checks the worker volume (12 × 12 × 3 =
432 mm³), then saves JSON. Inspect `out/tutorial/pad.png` and
`out/pad/manifest.json`. The CLI and UI must have the same allowlist.
The pad starts at the origin and can intersect the plate. Move it before
using this example for any design study.

## Extension check

I tried these changes in a copy of `65b9454`. The only application
source changes were the new `pad.rs` and the registry entry. Chromium
157 rendered the generated [fields](evidence/recipe/pad.png) and measured a
40 px input with a 4 px border radius. The [worker](evidence/recipe/result.json)
and [CLI](evidence/recipe/cli.json) both produced **432 mm³**. The saved
[extension document](evidence/recipe/design.json) requires this extra recipe.
The [standard example](../../examples/mount.json) works in the main checkout.
