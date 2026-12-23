# Naming and conventions · 2026-12-21

> **Archived naming survey.** See the [published packages](../viewport.md) for current names and versions.

Use **Dioxus Viewport**, future repository and facade `dioxus-viewport`,
`dioxus-viewport-core` and `dioxus-viewport-wgpu`. The shared prefix
identifies the package family. The lower layers have no Dioxus dependency.

The original naming survey used shorter names. The three
[facade](https://crates.io/api/v1/crates/dioxus-viewport),
[core](https://crates.io/api/v1/crates/viewport-core) and
[renderer](https://crates.io/api/v1/crates/viewport-wgpu) records and
`dioxus_viewport`, `viewport_core`, `viewport_wgpu` said “does not exist”.
Initial anonymous API requests got 403; repeating with an identifying
research user agent worked. Both spellings returned 404 in the
[sparse index](https://index.crates.io/vi/ew/viewport-core) and on
[docs.rs](https://docs.rs/dioxus-viewport). No hits in the
[GitHub Rust repository search](https://github.com/search?q=%22dioxus-viewport%22+OR+%22viewport-wgpu%22+OR+%22viewport-core%22+language%3Arust&type=repositories).
This is point-in-time negative evidence only. Recheck ownership, aliases,
reserved names and confusion before publication. The chosen stem
`dioxus-viewport-{core,wgpu}` also absent from index and docs.

Never use [viewport](https://crates.io/crates/viewport) (0.0.0, terminal).
[viewport-lib](https://github.com/grimandgreedy/viewport-lib) 0.24.1 is an
existing GPL scientific and engineering renderer with its own family of
packages. Avoid implying affiliation. [FerroCAD](https://crates.io/crates/ferrocad_viewport)
0.1.6 presents Inventor scenes in GPUI. [three-d](https://github.com/asny/three-d)
0.19 offers general cross-platform drawing (the older lab compares GL).
Here the common input is indexed triangles with revision-local face picks
and controlled rigid transforms. Use **3D mesh** prominently:
[dioxus-virtual-window](https://github.com/RobinSrimal/dioxus-window) is for
scrolling and [dioxus-use-mounted](https://github.com/dioxus-community/dioxus-use-mounted)
is a lifecycle hook. Neither owns an engineering scene or target.

## Discovery

Read-only `gh api --paginate 'users/sagikazarmark/repos?type=owner&per_page=100&sort=created'`
filtered `.fork==false and .archived==false`: 235 public entries.
Compared sorted `pushed_at` and the `sort=pushed` API leaders. Also searched
`user:sagikazarmark filename:Cargo.toml` (814 files, sampled first 100;
includes mixed-language repositories, older archives and forks; search indexing
lags creation). Checked recursive default-branch trees, including TypeScript
deploy-meme-studio (no Cargo root). Excluding this project, creation leaders
were typkit, meme-studio, deploy-meme-studio and typed-cedar. Push leaders
included typed-cedar, typkit, dioxus-registry-preview, dioform, typst-pack
and the component kit. Sampled up to 18 main commits and recent tags per
shortlisted repo. A push can be a bot branch: typed-cedar main still ended
on Dec 6; registry-preview's Dec 7 release also predates the new workspace.
This is a public sample, without access to every repository's history.

|Verified main snapshot (commit date UTC)|Files / influence|
|---|---|
|[typkit](https://github.com/sagikazarmark/typkit/tree/06f6d356e08cd2741b1944085dd5259b62d713e0) Dec 21 `06f6d356e08cd2741b1944085dd5259b62d713e0`|Newest relevant library, six-crate workspace and Web demo. `Cargo.toml`, `crates/diotypst/{Cargo.toml,README.md}`, `crates/typst-session/Cargo.toml`, root licenses, `.editorconfig`, `.gitignore`, `.cargo/audit.toml` (present), `README.md`, `CONTRIBUTING.md`, `AGENTS.md`, `devenv.nix`, `justfile`, `.github/dependabot.yaml`, `.github/workflows/{ci,demo}.yaml`, `demo/{Cargo.toml,Dioxus.toml,wrangler.toml}`. Dec 20 `bbf0711efc010d75310410dffc80303efbc12012` aligned docs/CI, Dec 21 `566514d07dac6b9c560cf5439b14870467715d92` added deployments. Release v0.10.0 Dec 21.|
|[typed-cedar](https://github.com/sagikazarmark/typed-cedar/tree/54d11cc1e2c1724106cc6b94ffd0cd3eb1062017) Dec 6 `54d11cc1e2c1724106cc6b94ffd0cd3eb1062017`|`Cargo.toml`, `crates/typed-cedar/Cargo.toml`, `justfile`: versioned sibling paths, edition 2024, resolver 3. Initial implementation `b3d369613c897921a14e26964b1eb43a3d5e5cc5`. Its 1.89 floor is specific to its dependencies.|
|[meme-studio](https://github.com/sagikazarmark/meme-studio/tree/9d94d844f1a990315c9160da2673591f040ca9dd) Dec 17 `9d94d844f1a990315c9160da2673591f040ca9dd`|Tree `apps/web/wrangler.toml`, `Cargo.toml`: application organization. Prefer the newer library demo layout.|
|[diotypst](https://github.com/sagikazarmark/diotypst/tree/46a3b0cffaa9051c4438d9c3dffe3b6ccc024a49) Dec 20 `46a3b0cffaa9051c4438d9c3dffe3b6ccc024a49`|`demo/Cargo.toml`, `README.md`, documentation commit Dec 19 `712ca80591963ee2d4f217ba415e9b0a510a942c`: self-contained crate guides.|
|[dioform](https://github.com/sagikazarmark/dioform/tree/6cd1a7dde97c735bb0d6a567db782138cacb657a) Dec 21 `6cd1a7dde97c735bb0d6a567db782138cacb657a`|`demo/Cargo.toml`, `demo/wrangler.toml`, `justfile`: separate SPA target, worker APIs specific to forms. [Other integration pins](upstream/issues.md).|
|[dioxus-field](https://github.com/sagikazarmark/dioxus-field/tree/26e74aadadf89f92f06369b9c5f0b28126ce9f28) Dec 7 `26e74aadadf89f92f06369b9c5f0b28126ce9f28`|Single-library comparison. `Cargo.toml`, `README.md`, license texts and `justfile`: explicit MSRV (1.92 there), minimal Dioxus features, dual terms. [Dec 7 CI transition](https://github.com/sagikazarmark/dioxus-field/commit/7c5ec60a71dfccad17f38a46341b56ae04022afa) predates the newer workspace.|

## Application

Follow Typkit's edition, shared path/version metadata, `mod_module_files`,
dual terms, per-crate licenses, explicit feature forwarding, quick start,
grouped daily updates with cooldown, SHA-pinned actions and recipe names.
Use explicit package allowlists, wasm docs target for the facade, `check`
as required, stable 1.100.1 for development and 1.97 floor for the worker
(full matrix outstanding). Omit repository URL until it exists. Pin tools
directly instead of depending on external shell modules. Keep `devenv`
optional; no inherited account, fullstack, package proxy, fonts or theme
assets. Demo styling uses local CSS and system fonts. Template release
dispatch, shared tags and preview deployment are intentionally absent.
Typkit also runs advisory, deny and Windows jobs. Those release checks
are outstanding here; the current gate verifies Linux and wasm32,
dependency boundaries, package contents and a real browser.

Typkit runs `dx bundle --locked --release --platform web --fullstack false
--debug-symbols false --out-dir dist`, serves `dist/public` using **Workers
static assets** with SPA fallback, and uses `cf-contrib/cloudflare-sts`
with OIDC `ci.deploy` before `wrangler deploy`. Keep that directory and
authentication model. Disable Workers.dev and preview URLs. Manual job
has literal false plus protected branch/variable checks; future federation,
environment and route require explicit decisions after extraction. PR CI
only reads contents. No Pages, hosting account or DNS assumptions.
