# M9.0 · Isolated CAD studies

These are synthetic feasibility fixtures. Open [the drawings](fixtures.md)
before running. Keep all output private; the repository's distribution
hold applies. No application or stored project is opened by these commands.

Run serially from the repository root in `devenv shell`, after the usual
locked Node, verified OCCT, worker SDK, Chromium and Python OCP setup.
Use [the solver runner](solver/README.md) and [the reference tests](references/README.md)
first. Both use `rustc` directly. The kernel probe has its own Cargo
workspace and uses the existing Cadrum pin. Set `PYTHON` to an interpreter
with OCP, `CHROME` to the Chromium executable and `ENGINE` to the container
engine. Use a preloaded offline worker image and populated
`target/worker/cargo/registry`.

```sh
set -eu
mkdir -p out
dir=$(mktemp -d "$PWD/out/m9-kernel.XXXXXXXX")
src=experiments/m9/kernel
mkdir "$dir/build"
scripts/verified.sh cargo build --locked --release --manifest-path "$src/Cargo.toml" \
  --bin m9-kernel --target-dir "$dir/native"
sh "$src/worker.sh" "$dir/build"
"$PYTHON" -B "$src/run.py" "$dir/native/release/m9-kernel" "$dir/build/web" "$dir/check"
```

`run.py` invokes the same `probe::run` through fresh native processes
and a Chromium module worker. The worker serves only the generated test
site on an ephemeral loopback port. A busy sequence triggers a forced
termination after 5 ms, followed by a fresh worker. Each normal operation
has a 15 s deadline. The browser driver has a 180 s outer timeout.
Each negative input is followed by a valid bore replay. Distinguish:

- `kernel.*`: the binding returned an error, including unexpected Boolean
  body counts.
- `check.no-op`: the kernel returned a body with no effective removal.
- `control.accepted`: a deliberately invalid input returned a body. This
  is evidence that callers need their own checks. The test refuses to
  serialize it. Treat unguarded use of that operation as unsupported.

The independent reader requires exactly one valid positive-volume solid,
millimetres, expected planes and cylinders, signed material probes and the
specified volume and bounds on every successful export. Compare measured
results rounded to six decimal places across targets and repeated edits.
Do not compare STEP headers or infer that the binding validates arbitrary
topology. Timing includes STEP generation; native timing also includes
process startup and file output. The browser records linear-memory capacity
after each successful operation. Neither measurement includes a UI frame.
