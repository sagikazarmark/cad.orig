# Handoff · keep the editor private

## M6.1 acceptance table

Rows refer to the [original handoff](../m6.1/editor-handoff.md). `wide`
and `narrow` have independent traces in [evidence](evidence). Their
named files and source snapshots are in the [local ZIP](../../Part-Studio-M6.2.zip).

|Event|Observation and evidence|
|---|---|
|Open or switch|`fixture`, `keySession`, `common`, `failedOpen` start at revision zero. Late identical A → B → A and a cylinder preview crossing a project switch have no current acceptance. See `faults/faults.json` and scheduler tests.|
|Incomplete expression|`width /` stays in the field with `expr.syntax` and an offset. Escape restores `100.0mm`. A withheld download returns during a draft and is discarded. Composing Enter leaves r0 unchanged.|
|Width|`keyWide` is exactly one Formula at expected r0. `array, blank, first, holes, px, width, x` are affected. UI and CLI frames change from X ±42 to ±52.|
|Delete|`ref.missing` leaves Tool selected at r1, undo 1, redo 0. Separate replacement test rewires and deletes atomically; Undo restores the original.|
|Suppress|`keySuppressed` removes four frame origins and all bores. `keyRestore` restores them. Single root throughout.|
|Reorder|`keyReorder` has Tool first and focused. Signature equals `keyRestore`. Export requires the new ticket.|
|Failure|`empty`, `again`, `failedOpen` record accepted nonoverlap. The alert names `overlap` and `a, b`; the current source can be backed up. `commonUndo` and `commonRepair` restore 500 mm³. Trap and timeout use Restart CAD in a separate fault run.|
|Plan after Undo|`keyUndo` requires review at both sizes. In the blank plate run the `stale` and `equal` backups are blocked by the CLI. `planned` and `reviewed` produce valid centered files on both targets.|

## Screenshot review

Reviewed thirteen final Chromium captures, including the full-height
narrow pages. In the ZIP look under `evidence/`:

* `plate/blank.png` and `plate/plate.png`: dedicated first-solid heading,
  three starting choices, no old generator name. The plate shows four
  separate openings; output, operands and session-only status are visible.
* `other/{caseOpen,bracketOpen,windowOpen}.png`: open case, both bracket
  bores and the shifted rectangular window are visible after reopening.
  Repeated default labels such as Translate are hard to distinguish.
  Use the numbered selector and give the features descriptive names.
* `wide/` and `narrow/`, `creation.png`, `shared.png`, `failure.png`,
  `recovery.png`: focus ring on Name and Apply, old width in the tree
  during drafting, failed build separated from saved status, red alert
  with inputs, restored current status and enabled download. At 390 px
  the inspector is far below the model. The sticky status can cover a row
  in full-page captures. Tab traversal works but is long. Hide tree reduces
  scrolling. Affected IDs still require cross-referencing user labels.

These are inspection findings. The [attended exercise](tutorial.md#attended-exercise--open)
is still open. Test discoverability of local copies, operation choice,
row naming and status comprehension before expanding access.

## Future boundary

No assembly registration, mating, face naming or new file format here.
Carry forward the [M6.1 frame contract](../m6.1/evaluation.md#future-assembly-snapshots-m63).
If a later milestone is authorized, test explicit snapshots with two
occurrences and an independent fork. Cover missing frames on suppression,
pattern path changes, a rotated bore and revision changes after Undo.
Treat a tool origin as construction data. A surface attachment would
need separate verification. Preserve checked import, project limits,
manufacturing invalidation, privacy and rollback tests.
