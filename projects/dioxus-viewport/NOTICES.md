# Notice inventory and permissions

The local manifests declare MIT OR Apache-2.0. Preserve both license texts.
The mesh, renderer, WGSL, Web host and wedge were adapted from the parent
project. The original source has no confirmed transfer or dual-license
grant in this checkout. Obtain written authorization from each rights
holder before distribution. The triangle, binary facets, grid and viewer
styles are local. There are no bundled customer models or custom fonts.

Run `just notices "$run/notices"` against locked sources in a fresh
directory. `inventory.json` maps package names and versions to declared
expressions and SHA-256 files containing available top-level notices.
This is a superset including development and experimental dependencies.
Review missing, nested and compound licenses against actual native and
wasm trees. Reconcile wasm-bindgen snippets, dx output, shaders and
third-party assets with the exact production bundle. Playwright and
pngjs are test tools. Do not serve the private inventory as the public
notice file. Distribution clearance and final attribution remain open.
