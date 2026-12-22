# M6.4 · frozen modeling matrix

Start a233661. Inherit [M6.25](../m6.25/plan.md) and
[M6.3](../m6.3/plan.md) budgets, limits, gates and signed coordinates.
Use closed additive operation variants in the existing strict format;
old readers must reject unknown kinds, unchanged designs remain v1.
No new dependency. Restrict all tools to the same solid and pattern ports.

|Control|Prediction|
|---|---|
|Obround|Width 5, overall Y length 12, 8 high, centres ±3.5. Area π·2.5²+35. Replace the four round attachment tools, maintain centres, overrun and 5.5 mm side wall. At 150×6 expect 112022.126849 mm³. Probe both cap ends. Reject straight run ≤0.01 mm.|
|Step|Revolve a closed profile, Ø4 shaft, Ø8 head, H8 with top 3 enlarged. Volume π(4·5+16·3). In 6 mm stock with ±1 overrun remove π(4·4+16·2).|
|Taper|Same controls with a linear transition over the top 3. Volume π(4·5+3(4+8+16)/3). At stock top radius 10/3. Reject nonpositive, reversed or vanishing transitions and near-zero shaft.|
|Mirror|Reflect a solid across a principal plane at a signed offset. X=9 reflected about X=1 becomes −7. Preserve connectedness and volume. Regenerate from source edits. Construction axes stay right handed.|
|Compatibility / cost|Check native/worker/editor/assembly, legacy reader refusal, failures before kernel, strict quotas, inspected STEP and print meshes, ≥20 warm trials and retained live allocations. Investigate pinned API limits before exposing anything else.|

Use analytic profiles and translations. No general sketch, topology
selection, threads, automatic fit, production release or M6.5.
