Could `StructureRenderers` gain the `FixedObjectRenderer` slot deferred in [#9](https://github.com/sagikazarmark/schemaform/issues/9) and anticipated in [#22](https://github.com/sagikazarmark/schemaform/issues/22)? The use case is an optional settings group with the design system's Add/Remove button beside the title and a separate wrapper around its children. The host needs to place the adapter's authorized actions and keep the existing child controls, localization and findings.

Tested `schemaform` and `schemaform-dioxus` [0.9.0](https://github.com/sagikazarmark/schemaform/commit/b06754b5339202b2aa37660b9ee2f084af1151d3) and [main](https://github.com/sagikazarmark/schemaform/commit/dfb76c2e90700e749d54d443bfae66ea5fbf17d3) with Dioxus 0.7.10 in a native `VirtualDom`.

### Reproduction

1. Compile this schema and call `use_form` with `{}`. Repeat with `{"options":{"n":3}}`.

   ```json
   {
     "$schema": "https://json-schema.org/draft/2020-12/schema",
     "type": "object", "additionalProperties": false,
     "properties": {"options": {"type": "object", "additionalProperties": false,
       "properties": {"n": {"type": "number"}}}}
   }
   ```

2. Register `ControlRegistry::empty().matcher(1, matcher, Arc::new(BuiltinControlRenderer))` with a `ControlMatcher` that records each `definition.binding()` and returns `true`. Install it with `RenderConfiguration::builder().controls(...).build()`, bind and mount `SchemaForm`.
3. In both cases the matcher sees only `/options/n`. The adapter renders `/options` through [FixedObjectGroup](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform-dioxus/src/lib.rs#L2259-L2308). [StructureRenderers](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform-dioxus/src/render.rs#L910-L936) covers the shell and collections.

CSS can restyle the fieldset and buttons. It cannot supply a component for an action or insert a wrapper around just the children. Rebuilding the group outside the form would duplicate the presence rules and presentation.

### Proposal and acceptance test

Offer a bind-time slot with the localized node presentation, applicable presence affordances and an opaque child element. Keep the current fieldset as the default. With a custom renderer, verify Add, Remove and replacement of an incompatible value work through the supplied actions, read-only mode offers none, and the nested input retains its label, findings and summary focus target. This request only needs ordinary non-nullable fixed objects.
