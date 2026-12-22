# What the user edits

The two requirements in tension are “show me how I made this” and
“changing the pilot lug should leave its sibling alone”. A kernel solid
doesn't answer the first. A program counter by itself doesn't answer the
second. These are four ways to represent **the same operations**. `R`
extrudes the rounded rectangle, `T` makes a drill spanning −1 to h+1,
`P` subtracts its four copies, `B` makes a 32×20×5 blank and `C` bores
at (3,1). `x=w/2−8`, `y=d/2−8`, `d=60`, `h=5`, `a=4`, `b=6`.

|Source|Plate|Two output lugs|
|---|---|---|
|Ordered instructions, backward references only|`base:=R(w,d,h,4); tool:=T(4.5,h); cut:=P(base,tool,x,y); emit cut`|`stock:=B(); t:=T(a,h); L:=C(stock,t); u:=T(b,h); H:=C(stock,u); emit L,H`|
|Pure CSG forest, numeric parameters permitted|`Difference(R(...), Union(Translate(i*x,j*y,T(4.5,h)) for i,j=±1))`|`[Difference(B(),Translate(3,1,T(a,h))), Difference(B(),Translate(3,1,T(b,h)))]`|
|Typed operation DAG without persisted timeline|`{cut:P(base,tool,x,y),tool:T(...),base:R(...)}, roots=[cut]`|`{H:C(stock,u),L:C(stock,t),t:T(a,h),u:T(b,h),stock:B()}, roots=[L,H]`|
|Authored features with explicit typed links and history|`[base:R(...),tool:T(...),cut:P(base,tool,x,y,off=false)] → cut`|`[stock:B(),t:T(a,h),L:C(stock,t),u:T(b,h),H:C(stock,u)] → L,H`|

* **Tape.** Named values avoid the implicit “current body” trap and
  support two roots cheaply. Roll back to a prefix, show its last requested
  body, skip a suppressed modifier by returning its input. Refuse forward
  use and deletion of a live name; undo restores the list. Correct even
  with full replay. Moving an independent definition early discards the
  suffix cache. Placing pilot last fixes one benchmark and makes editing
  clearance worse. Adding a dependency cache brings it close to the hybrid.
* **Tree.** Traversal and child order encode construction. Difference is
  directional. Roll back by replacing a subtree, suppress by choosing the
  left operand (keep the right in undo or add a switch); delete a subtree
  only if remaining arity works. Root forest for multiple bodies. Repeated
  blank values may memoize, yet editing a single blank in source doesn't
  tell us whether the other must change. Paths shift on insertion.
  Bindings, stable named intermediate results and preserved suppression
  are useful extensions that leave the pure-tree comparison. Replacing R
  with a union of boxes/cylinders changes seams; a later edge fillet
  needs an operation beyond primitive CSG. Reject an import that would
  erase authoring links or duplicate a shared definition without consent.
* **Bare DAG.** Reuse by ID; validate ports and cycles, derive order, keep
  roots explicit. Disable by typed bypass, reject or explicitly redirect
  dependents on deletion. Inspect an ancestor closure rather than the
  prefix the user remembers. “Move this independent tool up and save”
  has no durable meaning. Good CLI-only choice. A graphical graph editor
  would also need node layout, connection gestures and a linear accessible
  alternative. A generated stable list helps but can't recover author order.
* **Hybrid.** Keep one source list; its position is presentation order.
  Compile ports and links each build. Reorder independently of execution,
  require dependency-before-use for ordinary UI moves, present a more
  general graph import with dependency badges. Inspect a prefix only if
  closed, otherwise show the selected feature's ancestors explicitly.
  Same deletion and suppression rules as the DAG. A moved Cut never
  silently switches target bodies. Changing **which operation happens
  first** requires reviewing a rewire, possibly different references and
  geometry. That extra interaction is a real cost versus a sequential
  active-body editor. Lowering may erase labels, grouping, expression
  structure, suppressed tools, order, coordinates of the original datum
  and distinct occurrences sharing geometry. Never regenerate source
  from the lowered result.

## Decision method

[Weights and vetoes](plan.md) preceded the runs. Scores are engineering
judgments, not usability measurements. Each cell rates the representation
with explicit rejection of unsafe edits, using the bounded reference set.
No candidate qualifies for unguarded subshape references. Hard exclusions
apply before totals: any variant that silently selects a cap, drops a
failed feature at save or can't replay an accepted edit is out. Trees
and bare graphs would need extra source semantics to satisfy all tasks.

|Criterion|Weight|Tape|CSG|DAG|Hybrid|
|---|---:|---:|---:|---:|---:|
|Correctness through edits|20|4|3|5|5|
|Comprehension|12|5|3|2|4|
|Error locality|10|4|2|4|5|
|Durable references|12|4|2|5|5|
|Serialization and migration|8|5|5|4|4|
|Partial evaluation|12|2|2|5|5|
|Rust/WASM feasibility|8|5|5|4|4|
|Future sketches|5|4|2|5|5|
|UI simplicity|7|5|3|1|3|
|Structured edits|6|4|3|5|5|
|Weighted / 5|100|4.11|2.93|4.10|**4.58**|
|Equal weights||4.20|3.00|4.00|**4.50**|
|Double comprehension, serialization and UI||4.30|3.07|3.72|**4.40**|
|4× those three||**4.51**|3.23|3.31|4.20|

Sum `weight×cell` and divide by changed total weight. The tape narrowly
beats the DAG for this interactive brief; raising the DAG UI score by
one point reverses second place. Timeline proximity aids repair; implicit
workplane state would lower tape scores further. Typed sketch/profile
outputs fit all linked forms. Pure CSG has the easiest interpreter but
little evidence for persistent constraint references. Rust containers
and closed enums work on both targets; graph validation and larger
working sets cost more. The weights reward authoring tasks, not speed alone.

## What we actually paid

The [two interpreters](../../experiments/m6/src/engine.rs) share the typed
fixture language, B-rep operations, errors, root mesh policy and full
oracle. Tape is a restricted source dialect checked in `compile(true)`;
graph accepts forward references and topologically lowers the same list.
There is **zero** on-disk graph overhead. `tape` occupies lines 46–63
and `graph` 66–87 including whitespace; compare these small differences
against the common validator and geometry code, not as editor estimates.
The same compiler scans for ready steps in both modes; a tape-only
compiler could elide this. Count conceptual units explicitly: both need
named quantities, instructions, typed links, roots, cache entries and a
dirty rule (six); tape adds prefix position, hybrid adds a derived order
and dependency generations (seven versus eight). Classification is
subjective. [Observed work, bytes and timings](experiments.md).

Both localized the deliberate empty common to `overlap` and the collapsed
pattern to `cut`. Only tape rejected the reversed but acyclic history.
Both pay for the final Boolean after a diameter change; a graph cannot
cache half a Boolean. Graph won on the branch and reorder, with no second
persistent format. Choose the hybrid source; start with full evaluation,
then enable graph reuse under an independent switch. Prefer tape if
editing studies show only linear parts and users expect implicit rewiring,
or measured memory/maintenance budgets preclude dependency reuse and a
single prefix is sufficient. A headless-first brief could drop timeline
persistence. See [precedents](research.md) and [decision](decision.md).
