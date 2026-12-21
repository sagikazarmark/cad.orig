# Contributing

Start with `rustup show` in the workspace and install just 1.59.0.
`just setup-ci` installs the pinned Rust CLIs, browser harness and Playwright
Chromium on Ubuntu. Locally you can instead install each CLI with
`cargo install --locked <name> --version <version>` (see the justfile)
and export `CHROME` pointing to Chromium. The tested host also has
Binaryen 133. Use a disposable browser profile for the software renderer.
Check both lockfiles into source control. Include target, versions,
backend, smallest shareable input, expected and actual output in bug reports.

- `just check` runs `fmt`, `clippy`, `test`, `doc`, `build`, `build-wasm`,
  `test-features`, `independence`, `browser` (including `demo-build`) and
  `package`. Each runs separately too. Start with a clean checkout for
  Cargo packaging. Cargo stages workspace dependencies together.
- `just test-platform` additionally requires a Vulkan loader and adapter.
  `cargo run --locked --release -p viewport-core --example picking` writes
  indexed vs exhaustive ray results as CSV.
- Production builds use `dx bundle` in `demo/`. No external model, font,
  stylesheet or service is required. The demo has no upload endpoint.

## Before release

Confirm ownership and dual-license permission for all inherited Rust and
WGSL, verify dependency and generated bundle notices, review package
contents and test the declared Rust floor. The wedge, triangle, grid and
binary facet are generated in source. No external model or font is shipped.
Check package names again and set verified repository metadata before
publishing, in order: `viewport-core`, `viewport-wgpu`, `dioxus-viewport`.
No automated publishing. For future hosting, separately review the disabled
workflow, configure a protected environment, an approved Worker route and
Cloudflare STS federation. Keep the literal disable guard until authorized.
