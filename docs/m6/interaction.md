# Interaction sketches · paper walkthrough

These are proposed states, with no production UI or usability trial.
Brackets indicate focus, `●` a published body, `◇` a construction tool,
`↳` a dependency, `!` an error. Text, symbols and accessible names carry
status independently of color. The timeline is one view of the same
source the CLI opens.

```text
Design   + Primitive   Hole   Pattern   Inspect   Undo   Redo   Prepare
History              Part view · Top / +Z             Properties
  XY                 y↑                               [Rounded plate]
 [● Blank]             ╭─────────────────────╮        plane XY; underside 0
                       │          +          │       [Width w  100] mm
                       ╰─────────────────────╯ →x     depth d 60; h 5; r 4
                     + = origin                       Apply   Cancel
```

1. **Add.** `+ Primitive → Rounded plate` on XY creates a draft outline,
   with handles mirrored about the origin. Type 100×60×5 and R4, Apply
   once. Box gives sharp corners. Use fixed XY initially; show axis labels
   and underside Z. Selection is a feature/body, never a face number.
2. **Drill and pattern.** Add a through drill to Blank. A single-hole
   preview shows the local axis, Ø4.5 and “through, 1 mm each side”.
   Choose Pattern → Four corners, enter inset 8. Preview four centers
   and total count; Apply commits tool and patterned subtraction together.
   The former root becomes construction stock. `Inspect tool` momentarily
   shows a striped translucent cylinder and dims stock. Hide/isolate
   affects display only.

```text
History              Evaluated: cut · r17             Properties
  ↳ Blank            ╭───────────────────────╮         [Four holes]
  ◇ Drill (hidden)   │ ⊕                  ⊕  │         target Blank; tool Drill
 [● Four holes]      │           +           │         x = w/2 − inset = 42
                     │ ⊕                  ⊕  │         y = d/2 − inset = 22
                     ╰───────────────────────╯         [Suppress] [Show inputs]
  Dimensions [w]     ←────── 100 mm ─────────→        Used by: Blank, x → cut
```

3. **Edit.** Selecting `w` highlights both outside X limits, all dependent
   rows and the x expression. A 120 mm draft previews axes at ±52;
   the last accepted body stays labeled until rebuilt. Enter commits.
   Select Drill to edit Ø6. Suppress shows the uncut plate and a bypass
   label; restore reinstates the four holes. Explain external consumers
   of lost frames before allowing suppression.
4. **Order.** Select Drill and Alt+Up or Move before Blank. Show proposed
   order with arrows still pointing into Four holes: “Same body, new
   display order.” Undo restores order. Moving Cut ahead of its inputs
   is disabled in this simple view with an explanation. A future change
   to operation order shows a before/after port diff and requires rewiring.
   Inspect a row to show its input/output temporarily, with final ghosted;
   Escape returns to final. Never export the inspected intermediate.

```text
Reference study (deferred)               Rule / Repair
 Stock       ╔A══════════B╗              vertical outside lines of Stock
[Round]      ║            ║              found 4; need 1  ! ambiguous
             ╚C══════════D╝              [Use (+X,+Y)] [All four] [Cancel]
 Slot        ┌─────┐ ┌─────┐             top plane support split: 2 faces
[! Support]  │  L  │ │  R  │             [Use XY + h] [Change rule] [Undo]
 ↳ blocked   └─────┴─┴─────┘             affected: Pocket → Part
```

5. **Select and repair.** Use a list of known signed box corners to preview
   the complete set of highlighted vertical lines. A top view shows their
   endpoints; switch to isometric for length. The drawing letters are
   explanatory, never persisted. If the operation requires one, the set
   action is disabled. Choose a signed slot or explicitly change operation
   to the four-edge variant. On a split, show old support and candidates
   in the history and inspector. Choose a construction plane if the
   intended reference was height. For an ambiguous mesh join list the
   source feature and alternatives without highlighting an arbitrary face.
   Review affected features, preview the rebuilt part, confirm one batch.
   Cancel keeps the unresolved state. Arbitrary edge picking and split-face
   repair views are research designs; ship the rounded profile first.

```text
History          Showing last valid r20       Properties · r21 saved
 One             [ghost overlap at ΔX=5]      ! Common: expected 1 solid, got 0
 Two             □          □  ΔX=20          inputs One, Two; inspect separately
[! Common]       current operands as outlines  [Edit ΔX] [Undo] [Retry]
 ↳ blocked       Export / Prepare unavailable No partial result published
```

6. **Recover.** The Common example illustrates failure handling even
   if only subtraction ships first. Select the failing row to inspect
   operands and repair separation to 5; Undo also restores the accepted
   snapshot. A new matching revision re-enables export. For worker
   failure offer Restart CAD and private backup. A save confirms intent
   only. Old completions never dismiss an error.

**Keyboard:** Tab cycles command bar, history, viewport and inspector;
arrows move list focus, Enter selects/applies, Space toggles a focused
visibility control, Escape cancels draft/drag/pick. Provide numeric fields
and move buttons for every gesture. Ctrl/⌘ Z and Shift+Z undo/redo accepted
transactions outside text editing, local text undo within. Ctrl/⌘ S
follows Projects, announces draft exclusions. Restore focus by stable
feature ID, announce pending/error/recovery, link the first diagnostic to
its input. Keep Prepare's history independent. Test keyboard-only, pointer,
390 px stacked inspector and accessible status on actual devices later.
