# Portable native template experiment (M3)

## Feasibility decision

Proceed with a **review-only declarative template prototype** under
[D5](roadmap/decisions.md) and [M10.0/3](roadmap/m10.md). M2 established
that a native sketch plate can regenerate on both hosts: changing width
80 → 100 mm moves the bore from 68 → 88 mm while retaining its 12 mm
offset and adding 6,000 mm³. That is the acceptance target for a template
with no installed plate generator. A compiled washer configuration, layout,
STEP reference or restricted rack cannot supply this construction.

**Hold exact solid snapshots.** This experiment has no exact base reader,
detachment or generator conversion. It grants no new manufacturing rights.
Keep the prototype outside both normal app entry points, project storage
and user-facing file writers until the format and version rules are reviewed.

## Run the experiment

Run `ENGINE=podman just model-forms-m3` with the [M2 prerequisites](model-forms-m2.md).
This also runs M2. Serve `python3 -m http.server 8080 --bind 127.0.0.1 --directory dist`
and open <http://127.0.0.1:8080/model-forms-m2/?template>. Choose **Wide**,
then **Compact**. Expand **Review template** and change the first field's
`label`, or set `"overrides":{"span":90.5,"thickness":7.5}`. Click **Load
template**. **Reset** uses the embedded design's defaults. **Reopen original**
restores the bundled example.

## Proposed version 1 contract

The [4,531-byte example](../examples/templates/mount.json) contains the
entire [source design](../examples/sketch/mount.json). Its `span` input
binds to native `width`. The bore's `x` formula and private `y` literal
stay inside the design. Anyone receiving the package can read the entire
construction, labels and notice. Include only material you can share.

All members are required. Objects use named fields. Unknown members,
duplicate keys (including escaped equivalents), positional records,
trailing JSON and unsupported versions fail closed.

| Member | Rule |
|---|---|
| `kind`, `version` | `"cad-template"`, integer `1`. No fallback or implicit migration. |
| `identity` | `source`, `id`, `revision`: nonblank strings, up to 64 UTF-8 bytes each. `source` is a namespace; nothing resolves it as a URL. Change revision when the definition changes. |
| `name`, `description`, `notice` | Plain text up to 128, 1,024 and 2,048 bytes. Carry the applicable attribution and terms in `notice`. Identity and notices are author claims. |
| `design` | `Design` format 1, `solid-part` model version 2. Only unsuppressed `sketch`, `extrude` and `pocket` operations. All native limits and dependency checks apply. |
| `fields` | 1–16 records in display order. Each has a distinct `key` (≤64 bytes), distinct native `parameter` ID, `label` (≤128 bytes), `description` (≤512 bytes), `unit:"mm"`, inclusive `minimum`, `maximum` and positive `step`. |
| `presets` | 0–16 `{name,values}` records. Names are unique after trimming, ≤128 bytes. Each `values` object supplies every public field exactly once. |
| `overrides` | Object keyed by public field, empty for an unmodified template. Missing values use the bound source literals. |

Fields can bind only to positive length literals that feed the output.
The source literal is the single default. Step controls keyboard increments;
typed values may lie between steps. Bounds constrain the interface and the
headless evaluator. A valid range alone cannot guarantee valid geometry.
For example `span:12` fails the native sketch direction check.

`cad_documents::solid_inputs::package::Template::read` preflights raw UTF-8
JSON (≤256 KiB) through `cad-input` before typed decoding. The existing
reader caps containers at 4,096 members and keys at 256 bytes; serde_json's
nesting limit applies. No archive, script, schema supplied by the package,
external resource, project or installed component lookup is supported.
`cad-documents` now uses its existing `cad-input` dependency directly in
production. The resolved package set is unchanged.

The reader checks the defaults, every preset and the merged opening values
through [M2's native evaluator](model-forms-m2.md). The browser compiles
the projected `ModelDescriptor` before replacing the form. Failure at
either step preserves the current session. Kernel builds happen on demand
after installation. A late kernel rejection can leave a newly installed
template without a preview; it cannot display the prior model's scene.
The prototype does not certify every possible combination.

`Template::variant` returns review bytes in memory: a complete copy of
the original definition and notice with only nondefault overrides.
Reopening uses this embedded construction even if another template reuses
the same identity. Serialization can normalize numeric spelling and key
order. Geometry still depends on a compatible solid solver and kernel.

## Compatibility and evidence

| Input | Reader behavior |
|---|---|
| Supported template or self-contained variant | Validate, then propose a native design for the existing worker. |
| Bare `Design`, project, unknown kind or future version | Reject; existing readers retain their original roles. |
| Compiled washer, layout, rack, assembly, STEP reference or other solid operation | Reject as a template source. No conversion. |
| Missing, duplicate, derived or disconnected binding; invalid preset or override | Reject the package before replacing the form. |

`crates/cad-documents/tests/template.rs` mutates the positive fixture for
negative cases, checks variant independence and builds defaults, both
presets and a reopened variant with native OCCT. `scripts/model-forms-m3.mjs`
checks the same geometry in Chromium with the WASM worker. After initial
load it takes the browser offline, exercises rejected replacements, changes
field order and a label, steps a value and resets. The recipe records
`runtime/templates.json` and `runtime/variant.png` in a fresh
`out/model-forms-m3.*` directory.
