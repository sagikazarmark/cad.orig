# Add a generator

The working [washer](../../crates/generators/src/washer.rs) is the smallest
example. Commit `4232559` added **one 50-line file and two lines of
registration**. The previously extracted ring feature also serves the rack
spacers. No changes were needed to JS, the worker, scheduler, CLI, viewport,
forms or application. New compiled recipes require rebuilding the UI,
worker and CLI.

## 1. Define the inputs

In `crates/generators/src/`, copy `washer.rs` to a new module. For example,
to make a sleeve, rename `Washer` to `Sleeve`, give it a unique ID `sleeve`,
and replace the displayed name and description. Keep the three derives,
`deny_unknown_fields` and an explicit `Default`. The default is both a
valid starting document and the form's reset value.

Set numeric limits with `#[schemars(range(min=...,max=...))]`, use a doc
comment for help and `extend("x-unit"="mm", "x-step"=0.1)` for display.
Put cross-field rules in `Parameters::validate` using a JSON Pointer,
stable error code and actionable message. Return `Diagnostic::warning` for
valid but questionable geometry. A named preset needs only this optional
method in the `Parameters` impl:

```rust
fn presets() -> Vec<(&'static str, Self)> {
    vec![("Tall", Self { thickness: 10., ..Self::default() })]
}
```

## 2. Produce an assembly

Keep kernel imports inside `#[cfg(feature="kernel")]`. The method receives
validated typed values. Propagate fallible operations with `?`.

```rust
#[cfg(feature="kernel")]
impl cad_kit::Build for Sleeve {
    fn build(&self) -> anyhow::Result<cad_kit::Assembly> {
        use cad_kit::{Assembly, Part, features};
        let body = features::ring(self.outside_diameter, self.bore, self.thickness)?;
        Ok(Assembly::single(Part::new("sleeve", "Sleeve", body, [0.2, 0.6, 0.6])))
    }
}
```

You can use `cadrum::Solid` directly. Give each printable part a stable
lowercase slug. For two copies, add one part and call `place` twice.
See [assemblies](assemblies.md) for units, rotations and print placement.

## 3. Register once

In [`crates/generators/src/lib.rs`](../../crates/generators/src/lib.rs),
declare `mod sleeve;` and add `entry::<sleeve::Sleeve>(),` to `entries()`.
Leave the shared form and protocol alone. `Spec` supplies the schema, preset
documents and validator; `entry` connects the build callback when the kernel
is present. Use [custom controls](forms.md) only if a standard field cannot
describe the interaction.

## 4. Prove it works

The following commands exercise the existing washer. Replace `washer` with
your new ID for a new recipe. Run from the repository root in `devenv shell`.

```sh
cargo test --locked -p generators
scripts/verified.sh cargo test --release --locked -p generators --features kernel
scripts/verified.sh cargo build --release --locked -p cad-cli --bin cad
mkdir -p out
target/release/cad describe washer --json
target/release/cad defaults washer >out/ring.json
target/release/cad validate out/ring.json --json
target/release/cad generate out/ring.json --out out/ring
target/release/cad inspect out/ring/assembly.step --json
sh scripts/ui.sh studio
sh scripts/worker.sh
python3 -m http.server 8785 --bind 127.0.0.1 --directory dist
```

Open [the washer](http://127.0.0.1:8785/studio/?model=washer). Set **Bore**
to 11 with outside diameter 12: the 0.5 mm wall fails. Change it back to
5.4 and download the ZIP. Add a test for this boundary, analytic volume,
part count and an invalid configuration in your module. `scripts/cli1.sh`
also iterates the catalog. Compare the [actual form](evidence/washer.png)
and [independent round trip](evidence/verification-washer.json).

The remaining ceremony is the separate `Default`, the kernel feature gate
and explicit registration. A derive macro would still need author-supplied
defaults, dimensions and semantic checks. This example did not justify one.
