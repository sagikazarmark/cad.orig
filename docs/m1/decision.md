# M1 decision · reusable parametric applications

**Proceed to planning a limited, private M2. Hold public distribution and
installation.** Two mechanical generators use one editor and one native
catalog. Adding the washer required two files. The main cost of scaling up
is now building solids. The biggest uncertainty for an installer is the
gap between digital fit and actual printed parts. M2 work has not started.

[Run the demos](../../README.md#local-quickstart) · [Test record](testing.md) ·
[Code review map](architecture.md#review-checkpoints) · [Raw evidence](evidence/)

## Milestone matrix

“Delivered” describes the implementation and checks in the linked scope.
Performance and compatibility exceptions are part of the decision.

|Work|Outcome|Evidence or boundary|
|---|---|---|
|01 Research P0|Delivered|[Upstream comparisons and choices](research.md)|
|02 Model interface P0|Delivered|[Typed recipes, explicit compiled catalog](model-api.md)|
|03 Parameters P0|Delivered|[Validation, warnings and units](parameters.md)|
|04 Forms P0|Delivered|[Standalone planner, generated and custom controls](forms.md)|
|05 Execution P0|Delivered|[Single-flight scheduler, native and WASM, failure handling](runtime.md)|
|06 Assemblies P0|Delivered|[Shared definitions, rotated occurrences, distinct print poses](assemblies.md)|
|07 Modeling P1|Delivered for repeated features|[Ring, transforms and direct kernel idioms](modeling.md)|
|08 NUC rack P0|Delivered for the measured two-bay design|[Gauges, fit trays, paired and individual halves, coupon](generators/nuc-rackmount.md); physical tests outstanding|
|09 Enclosure P0|Delivered|[Independent base, lid, bosses, vents, cutouts](generators/enclosure.md)|
|10 UI P0|Delivered with browser exception|[Three live views](evidence/multi.png); [WPE selection screenshots failed](compatibility.md)|
|11 Configuration P0|Delivered|[Versioned files and complete presets](configuration.md)|
|12 Exports P0/P1|Delivered through 3MF Core|[Contents](exports.md), [independent readers](verification.md); slicers unavailable|
|13 CLI P0|Delivered|[Discovery through inspection](cli.md), [automated workflow](../../scripts/cli1.sh)|
|14 Performance P0|Measured; two target misses|[Two-bay edits and Xvfb WebGPU orbit](benchmarks.md)|
|15 Packaging P1|Investigation complete; release blocked|[Provenance, relinking and rights](distribution.md)|
|Developer exercise P0|Passed|[Washer and tutorial](adding-a-generator.md)|

## Twenty architecture decisions

1. **How ergonomic is authoring a new parametric model?** For a simple
   solid the integration cost is small. `git show 4232559` contains
   50 lines for the washer plus a module declaration and one catalog entry.
   The largest fixed costs are the derives, explicit defaults, metadata
   and feature gate. The generator supplies one radial-wall rule. Schema,
   editor, CLI discovery and downloads follow from registration. Complex
   feature construction still takes mechanical and kernel expertise.
2. **Which parts are genuinely reusable?** The practice planner exercises
   the parameter and form crates without CAD. The old lab exercises the
   viewport without a generator. The independent enclosure uses the same
   jobs, occurrence handling, scheduler, export paths and controls as the
   rack. See the [dependency inventory](distribution.md#separate-occt-free-packages).
3. **Can adding a model avoid infrastructure changes?** Yes. The washer
   and enclosure needed no new protocol variant, scheduler branch, worker
   command, renderer or Dioxus field. Rebuild consumers of the compiled
   catalog together. Adding an entirely new artifact format still requires
   a coordinated change.
4. **Are the parameters suitable for future generators?** Yes for bounded
   configurations. Serde and Schemars keep typed decoding and metadata
   together. Structural and semantic checks also run on the execution side.
   The Rust callback remains necessary for interdependent clearances and
   positions. Future document versions need explicit migration tests.
5. **What limits generated forms?** The [subset](forms.md#supported-fields-and-hints)
   covers inline objects, homogeneous lists, simple enums and options.
   Arbitrary unions, recursive schemas, drawing-based interaction, rich
   dependency expressions and automatic dimension diagrams require more
   work. Use a field callback or custom host with the same `Design` and
   `Spec`. An incomplete number is an invalid draft; file save waits for
   valid values.
6. **Is the higher-level CAD API sufficient?** For these recipes, yes.
   `Assembly`, `Part`, `Pose`, `features::ring` and the retained job address
   concrete repetition. The helper surface is intentionally small. A more
   general sketch or constraint language has no demonstrated benefit here.
7. **Where is direct cadrum access necessary?** Profile wires and arcs,
   sweeps by extrusion, edge filtering for local fillets and chamfers,
   mirrored supports, boolean composition, STEP access and meshing. Keeping
   solids available also lets tests measure real sections and interference.
8. **Can quality be separated safely?** Yes for the tested documents.
   STEP uses the retained solids. Manufacturing meshes are regenerated
   from them. All 54 [quality samples](evidence/quality1.jsonl) kept their
   per-design final triangle counts. The default rack rises from 30,832
   preview to 137,012 manufacturing triangles. The worker currently uses a
   debounced preview; continuous adaptive refinement remains unevaluated in
   the browser. Rerun coarse-to-fine tests on each kernel upgrade.
9. **Can it handle realistic assemblies?** Yes at the tested scale. Two
   rack halves, four spacers and two optional device references produce six
   printable occurrences. Translated repeats share packets and indices.
   Distinct orientations cost another rotated packet, and each viewport
   owns GPU resources. There is no collision solver, persistent topology
   naming, configurable rack standard or arbitrary bed packing.
10. **Is browser-native CAD practical?** Yes for local configurable parts.
    Cold gauge p95 was 1.06 s on accelerated WebGL2 and 1.57 s on flagged
    WebGPU. Enclosure edits took 445/380 ms p95 respectively. Slow builds
    leave the last valid preview available. Plan for about 8.18 MiB gzip
    and a worker linear memory capacity of 107.56 MiB after large exports
    on this test. Low-memory devices and network startup need separate tests.
11. **What needs performance work?** The repeated rack edit took 1.67/1.63 s
    p95 including debounce. On GL, median solid time alone was 1.17 s.
    Profile boolean tools and reuse unchanged halves before reducing mesh
    quality. Trace input and presentation on a physical display: Xvfb
    WebGPU orbit p95 was 44–61.4 ms despite low CPU draw time. GL reached
    16.8–17.1 ms. Investigate extra surface setup and longer memory soaks.
12. **How reliable are the artifacts?** Five paired native/browser ZIPs
    passed independent STEP, GLB, STL and 3MF checks, including transforms
    and dimensions. Maximum matched vertex difference was 3.08 × 10⁻⁷ mm.
    These checks cover selected designs. They cannot rule out every invalid
    boolean, mesh self-intersection, format consumer difference or print
    failure. Keep the manifest and configuration with the artifacts.
13. **What remains physically unverified?** Print the M3 coupon and both
    fit trays. Measure foot and screw engagement, access for plugs and
    airflow. Test rack ears, centre joint, deflection, creep, vibration,
    temperatures and safe installation under load. For the enclosure check
    shrinkage, lip fit, pilots, screw engagement, board, connectors, wiring
    and cooling. No fit, electrical safety, thermal or load rating is implied.
14. **Is standard 3MF practical?** Yes. All 28 packages in the original
    verification set passed strict lib3mf 2.5.0. Mesh resources, names,
    millimetre units and build transforms suffice for the tested cases.
    A 487.6 mm wide packed rack needs rearrangement or separate plates.
    No Bambu project, printer profile, slicer settings or machine instructions
    are generated. Slicer interoperability remains open.
15. **Which libraries could be extracted?** First `parameters` and
    `dioxus-parameters`; independently `preview`, `view-wgpu` and
    `dioxus-viewport`. Replace fixture-dependent tests/examples before
    packaging. Consider a separate scheduler core later. `cad-kit` still
    depends on exact kernel and preview types. No crates are ready to publish.
16. **What blocks distribution?** Conflicting restricted OCCT source notices,
    static LGPL source and relinking obligations, incomplete correspondence
    and third-party notices, plus separate BY-NC-SA design rights and
    attribution. Baseline modified-library relinking succeeded. A final
    M1 recipient rebuild and legal review are outstanding. A downloadable
    worker also delivers kernel code. See [release gates](distribution.md).
17. **Which assumptions remain?** The catalog has a legacy gauge metadata
    shim. The worker still exposes the old workload harness and uses a
    startup coupon. The scheduler understands the `Design`, scene and
    manifest contracts and a closed format set. The kit assumes one solid
    per definition, mm, Z up and linear print packing. Studio assumes at
    least one recipe, displays millimetres and selects the first recipe
    by default. Configuration is local-file based.
18. **What should be simplified or discarded?** Keep the older labs as
    regression references. Eventually exclude benchmark-only WASM exports
    and gauge compatibility keys from product builds. Type the most
    frequently accessed manifest fields if more consumers appear. Avoid a
    macro layer, dynamic plugin registry, separate form schema or automatic
    two-pass tessellation without a measured need.
19. **Are we ready for M2?** Yes for private engineering after review.
    The two applications and third-model exercise establish the development
    path. Public release, commercial use of derived designs and production
    installation remain on hold. The timing misses and WPE discrepancy
    are open issues.
20. **What should M2 focus on?** First validate hardware and slicer workflow
    on small parts, then a supported full assembly. In parallel, profile
    repeated solids, compare physical-display WebGPU and GL, and reproduce
    the WebKit presentation issue. Retest memory under longer edits and
    exports. Resolve design and kernel permissions before packaging. Use
    another independent generator to decide which helpers warrant extraction.
