# Local evidence selection

Only synthetic screenshots, numeric samples, aggregate reader results
and selected test outcomes belong here. The browser driver writes
additional private files under `out/`. Never copy the whole directory.
The [replay](../testing.md) produces the following files:

* `compare.png`, `narrow.png`: synthetic light desktop and dark 360 px
  states before any reference import.
* `geometry.json`: independent native/worker results, no source text.
* `timings.json`, `baseline.json`: per-action timings in ms, sizes in
  bytes, environment. `db` is CDP IndexedDB usage for that origin.
  `quiet/` uses the same filenames for the isolated timing repeat.
* `soak.json`, `restart.json`: 100-action checkpoints and usage after
  reopening. `live` and `blocks` come from the Rust allocator.
* `tests.txt`: selected lines from local commands. Path-bearing logs,
  Chromium profiles, downloaded files and console dumps stay outside
  source control.

## Reproduction map

The archive uses the [configured environment](../testing.md). The host
wrapper `sh out/m45` selected local binaries and shared reader libraries
inside `devenv shell`. It set `SLICER_INFO_ONLY=1`. For the table below,
`$native` is the absolute path to `target/m45native`. Each `RESULTS`
directory was new. Keep those names free or use fresh directories.

| Log | Command |
|---|---|
| `baseline45.log` | `sh scripts/check4.sh smoke` on the starting distribution |
| `native45last.log` | `CARGO_TARGET_DIR="$native" just project-native` |
| `lint45last.log` | `CARGO_TARGET_DIR="$native" just project-lint` |
| `restore45full.log` | `CARGO_TARGET_DIR="$native" BASE_DIST=out/base45-dist PROFILE_DIST=out/profile45restore RESULTS=out/restore45full sh scripts/check45.sh full` |
| `ff45.log` | `just project-firefox` |
| `webkit45.log` | `just project-webkit` (second run, same Studio and worker hashes) |
| `legacy45restore.log` | `just legacy-release` inside a tracked archive of `54134fc` |
| `config45restore.log` | `CARGO_TARGET_DIR="$native" PROFILE_DIST="$PWD/out/profile45restore" RESULTS="$PWD/out/config45restore" just configurator` |
| `quiet45.log` | After both gates: fixture, `node scripts/projects45.mjs baseline out/base45-dist` then `node scripts/projects45.mjs bench dist` in a fresh results directory |

Studio used `CARGO_TARGET_DIR="$PWD/target/m45"` with `sh scripts/ui.sh
studio`, then `sh scripts/profile35.sh out/profile45restore dist`. Worker
build and lint used `sh scripts/worker.sh` and `ACTION=clippy sh
scripts/worker.sh`. The individual stages of `just project-full` ran
separately so each target could reuse its matching compiled dependencies.
`just summary` and `just project-summary` are separate offline checks.

## Local history

The starting revision was `2da8921a6ff5b8712d46e7e296e455ff8b549001`.
The table covers commits through the Firefox recipe. Use
`git log --reverse 2da8921..HEAD` for the complete local history,
including the decision and WebKit results.

| Commit | Change |
|---|---|
| `32450de03ff50819a5f232aa6a03f75df45ca898` | Plan |
| `41e907ef38087d637daaefc7d8efbd5e820970d5` | Model and comparison |
| `a60d440f79e6e743ff4ef33b9f898b0fdac4efbf` | CLI, example, native recipe |
| `ff75466f1cc605968a7487dae8ee82715bbf2266` | Studio and storage |
| `af68a70394ee9e1f33c27c9b1b540b5a0effd46b` | Rollback, numbers, layout, shortcut |
| `70808164221b94001b4cefd68cf214d45d36446d` | Decode diagnostics |
| `de56cbbf6410c1d2a31564142e77241f28cb39ed` | Profiles, fault injection, readers and CI |
| `10c0254b7839cdf61074b275334282d3b0709d5a` | Recovery, restart and privacy coverage |
| `645b622e258e9b8777d30f93287115654f06c111` | Process termination, Apply comparison, just |
| `e3f9cab29afae78acd39e9e0dcdeaf32b7ebaa0b` | Delayed preview and Schemaform |
| `39ca8693de6ba6c3689c55b5b410a1faaf37ebc9` | Held drag and release |
| `f20a6aa1344a8b811fff44ccebf320866bfa775c` | CLI and offline checks |
| `fa57e343bbcdb7e7b4633f3400251bc280622dd5` | Startup restore race |
| `54134fca34d6ace2a6c70f4562d56b35b3e84436` | Firefox, fresh results and lint |
