# Design documents

```json
{
  "format_version": 1,
  "model": "washer",
  "model_version": 1,
  "parameters": {
    "outside_diameter": 12.0,
    "bore": 5.4,
    "thickness": 2.0
  }
}
```

Save JSON in the toolbar or `cad defaults washer > washer.json`. Reopen it
with **Open JSON** or `cad validate washer.json --json`. A preset expands to
a complete document; it has no dependency on the preset name surviving a
software update. `config.json` inside each full ZIP can also be reopened.
The browser caps imports at 1 MiB. A failed import keeps the active design.
Avoid duplicate parameter keys: the JSON value parser keeps the last value.

The guarantee is equivalent mechanical geometry within CAD tolerances for
the same accepted document, model version, implementation and pinned kernel.
Order, whitespace and source platform do not define a separate design.
Compare part IDs, transforms, clearances, dimensions, topology, volumes and
mesh tolerance. Export timestamps, triangulation order, IDs of individual
faces and file bytes may change. See [measurements](verification.md).

Version 1 rejects unsupported format and model versions. No silent upgrades.
A future migration should read the old typed version, explicitly translate
units and defaults, show any changes, then validate the new version before
writing another file. Bump the model version when parameter meaning or
geometry changes incompatibly. Do not mix display preferences, selection,
camera, zoom, export format, hidden parts or generated geometry into designs.

Only the selected model and view mode can be linked (`?model=enclosure&multi`).
Design sharing currently uses files, including editing or pasting JSON in a
local editor. URL fragments would avoid HTTP query logging of dimensions
but remain in history and copied links; browser storage on shared computers
also needs opt-in and deletion controls. Neither is used. TOML adds another
parser and no direct null representation for optional inputs. JSON already
serves both local tools and JS/WASM, so keep one interchange format.
