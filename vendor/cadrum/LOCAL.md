# Local Cadrum binding

Source: `cadrum-0.9.3.crate` from crates.io, SHA-256
`8d25d0d8f2fcd2f86064379c799ba260c82cf873a248b916282ea952282acc9e`,
under the supplied [MIT license](LICENSE). Keep `src/`, `patches/`,
`build.rs`, `LICENSE`, `README.md` and `Cargo.toml.orig` as `Cargo.toml`.
Upstream examples, development files and tests are outside the build.

The local change adds `Solid::validate_single_shell` in `src/occt/solid.rs`
and its bridge in `src/ffi.{rs,h,cpp}`. It checks the original solid with
OCCT's geometric analyzer and requires exactly one closed shell. This
query deliberately excludes enclosed cavities. It cannot count solids
that a constructor already discarded. Use typed primitive constructors
and check the complete Boolean result count independently.

Keep using the repository's verified native and worker wrappers. OCCT,
the supplier's build script and its OCCT source patches are unchanged.
