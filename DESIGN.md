---
name: Part Studio
description: Shared controls and drawing surfaces for Customizer, CAD Studio and Prepare.
colors:
  primary: "#1255bc"
  secondary: "#076f69"
  success: "#08714b"
  warning: "#ffe6ab"
  warning-content: "#643904"
  error: "#b42640"
  panel: "#fff"
  workspace: "#eff3f7"
  divider: "#d7e0e8"
  ink: "#142638"
  muted: "#506177"
  outline: "#bbc8d5"
  rail: "#152638"
  rail-ink: "#edf5ff"
  rail-line: "#405569"
  canvas: "#425569"
  view-tools: "#243345"
  bed-usable: "#203140"
  copy: "#455f76"
  copy-selected: "#10766e"
  dark-primary: "#93c4ff"
  dark-primary-content: "#10243d"
  dark-secondary: "#65cfcb"
  dark-success: "#62ddac"
  dark-error: "#ffa4b4"
  dark-error-content: "#430e19"
  dark-panel: "#18212f"
  dark-workspace: "#222e40"
  dark-divider: "#344156"
  dark-ink: "#edf2fb"
  dark-muted: "#b2bfd2"
  dark-outline: "#48566c"
  dark-rail: "#0d1826"
  rail-active: "#354b61"
  rail-select: "#253b51"
  rail-focus: "#a1cdff"
  rail-action: "#2365d4"
  rail-action-border: "#679ffe"
  rail-action-hover: "#174fab"
  view-active: "#dbe4ff"
  view-active-ink: "#1e306d"
  view-focus: "#b9c9ff"
  view-waiting: "#cedaff"
  view-warning: "#ffe29e"
  field-error: "#a41632"
  placement-success: "#086345"
  dark-placement-success: "#78edc4"
  dark-placement-error: "#ffa4ad"
  bed-boundary: "#9cb4bf"
  exclusion-stripe: "#d8764c"
  exclusion-base: "#793e3b"
  copy-border: "#bad5ec"
  copy-selected-border: "#97ffeb"
  copy-focus: "#facc15"
typography:
  mobile-input:
    fontFamily: "system-ui, sans-serif"
    fontSize: "1rem"
  compact-brand:
    fontFamily: "system-ui, sans-serif"
    fontSize: "0.9375rem"
  projection-axis:
    fontFamily: "system-ui, sans-serif"
    fontSize: "19px"
  library-heading:
    fontFamily: "system-ui, sans-serif"
    fontSize: "clamp(1.65rem, 3vw, 2.25rem)"
    fontWeight: 690
    lineHeight: 1.2
    letterSpacing: "-0.036em"
  panel-title:
    fontFamily: "system-ui, sans-serif"
    fontSize: "1.12rem"
    fontWeight: 670
    lineHeight: "1.5rem"
    letterSpacing: "-0.025em"
  component-name:
    fontFamily: "system-ui, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 600
    letterSpacing: "-0.02em"
  body:
    fontFamily: "system-ui, sans-serif"
    fontSize: "0.875rem"
    lineHeight: "1.25rem"
  description:
    fontFamily: "system-ui, sans-serif"
    fontSize: "0.8125rem"
    lineHeight: 1.5
  action:
    fontFamily: "system-ui, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 550
  field-note:
    fontFamily: "system-ui, sans-serif"
    fontSize: "0.75rem"
    lineHeight: 1.4
rounded:
  annotation: "0.25rem"
  list-item: "0.5rem"
  selector: "0.32rem"
  field: "0.375rem"
  row: "0.4rem"
  box: "0.625rem"
  toolbar: "0.75rem"
  copy: "5px"
spacing:
  "1": "0.25rem"
  "2": "0.5rem"
  "3": "0.75rem"
  "4": "1rem"
  "5": "1.25rem"
  "6": "1.5rem"
  catalog-gap: "1.125rem"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.panel}"
    rounded: "{rounded.field}"
    typography: "{typography.action}"
    padding: "0 0.75rem"
    height: "2.5rem"
  button-default:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink}"
    rounded: "{rounded.field}"
    typography: "{typography.action}"
    padding: "0 0.75rem"
    height: "2.5rem"
  button-outline:
    textColor: "{colors.primary}"
    rounded: "{rounded.field}"
    padding: "0 0.5rem"
  button-ghost:
    textColor: "{colors.rail-ink}"
    typography: "{typography.action}"
    rounded: "{rounded.field}"
    height: "2.2rem"
  button-disabled:
    backgroundColor: "{colors.workspace}"
    rounded: "{rounded.field}"
  save-recovery:
    backgroundColor: "{colors.warning}"
    textColor: "{colors.warning-content}"
    rounded: "{rounded.field}"
    padding: "0.5rem 0.75rem"
    width: "100%"
  filter-pressed:
    backgroundColor: "{colors.rail}"
    textColor: "{colors.rail-ink}"
    rounded: "{rounded.field}"
    typography: "{typography.action}"
  component-option:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink}"
    rounded: "{rounded.box}"
    padding: "0 1.125rem 1.125rem"
  dimension-input:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink}"
    rounded: "{rounded.field}"
    height: "2.125rem"
  feature-row:
    rounded: "{rounded.row}"
    padding: "0.375rem 0.625rem"
    width: "100%"
  view-tools:
    backgroundColor: "{colors.view-tools}"
    rounded: "{rounded.toolbar}"
    padding: "0.3125rem"
  views-disclosure:
    backgroundColor: "{colors.view-tools}"
    rounded: "{rounded.field}"
    padding: "0.25rem"
  plate-button-pressed:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.panel}"
    rounded: "{rounded.field}"
  bed-copy:
    backgroundColor: "{colors.copy}"
    textColor: "{colors.panel}"
    rounded: "{rounded.copy}"
  bed-copy-pressed:
    backgroundColor: "{colors.copy-selected}"
---

# Design System: Part Studio

## Overview

**Creative North Star: "The Maker’s Workbench"**

A maker can look up from a pair of calipers and find the corresponding dimension on screen. The graphite document bar stays above the work. Light panels hold measurements and commands, while a darker drawing surface keeps the edges of the part visible. The evening theme changes the panels and preserves the drawing surface.

The part takes a different form at each step. Customizer opens with illustrated components. CAD Studio puts the solid between its history and the inspector. Prepare shows the space each copy occupies on a printer bed. In each view, the controls sit close to the geometry they affect.

**Key Characteristics:**

- A graphite document bar and a slate viewport shared by both editors.
- Tabular numerals for dimensions, revisions and plate positions.
- Blue for actions and selection, teal for related features.
- Scaled part drawings, solid previews and placement footprints.

## Colors

Cool gray panels separate the controls from the drawing, with stronger color for interaction and status. `web/app.css` loads Tailwind CSS and daisyUI. `web/studio.css` scopes the tokens to `.studio` and `.prepare`; the dark variants follow `data-theme="dark"` on each root.

### Primary

**Action blue** (#1255bc, dark #93c4ff) marks primary actions, focused fields, carets and text selection. Pair filled actions with white in daylight and #10243d in dark mode. On the graphite bar, Prepare has its own blue fill (#2365d4), light border (#679ffe) and darker hover (#174fab).

### Secondary

**Teal** (#076f69, dark #65cfcb) connects features to their dependencies. The print bed has a separate palette: slate footprints (#455f76) turn teal (#10766e) with a bright mint perimeter when selected.

**The Selection Rule.** In the history tree, mix 10% primary into the panel for the selected row and 14% secondary for related rows. Keep the selected name blue and semibold when the two states coincide.

### Neutral

| Role | Light | Dark | Use |
| --- | --- | --- | --- |
| Panel / workspace | #fff / #eff3f7 | #18212f / #222e40 | Editing surfaces and the surrounding ground |
| Divider / outline | #d7e0e8 / #bbc8d5 | #344156 / #48566c | Section boundaries and field edges |
| Ink / muted | #142638 / #506177 | #edf2fb / #b2bfd2 | Values and supporting text |
| Graphite rail | #152638 | #0d1826 | Document bar and active category, with #edf5ff text |
| Canvas / view tools | #425569 / #243345 | #425569 / #243345 | WebGL surround and camera controls |

### Status

Use green for ready (#08714b, dark #62ddac), red for errors (#b42640, dark #ffa4b4) and amber with brown text for warnings (#ffe6ab with #643904). The placement status has dedicated success and error text colors (#086345 and #ac1d36 in light, #78edc4 and #ffa4ad in dark). Pair each state with a message describing the current build, draft or placement.

## Typography

**Interface font:** `system-ui, sans-serif` with `font-variant-numeric: tabular-nums` throughout. Size and weight separate the library, the open panel, the editable value and its explanation. Keep units attached to the relevant label or reading.

### Hierarchy

- **Library heading** (690, 1.65–2.25rem, 1.2 line height, −0.036em): identifies the full-page chooser. Its search field uses 1rem text.
- **Panel title** (670, 1.12rem/1.5rem, −0.025em): pairs a section name with a muted 1.125rem SVG. **Component names** (600, 1.125rem, −0.02em) sit directly below the drawings.
- **Body** (0.875rem/1.25rem): workspace text and typical side-panel values. Give library descriptions a 1.55 line height.
- **Controls and descriptions** (0.8125rem): buttons use weight 550; panel explanations use a 1.5 line height. Inspector notes and tree details step down to 0.75rem with 1.4 line height.

## Layout

Use the Tailwind quarter-rem rhythm for related controls (0.25–0.5rem), groups (0.75rem) and desktop panel insets (1rem). Keep the center track flexible with `minmax(0, 1fr)` so the canvas backing resolution cannot widen the interface.

| Surface | Wide layout | Narrow layout |
| --- | --- | --- |
| Library | Center a 76rem maximum width with `clamp(1rem, 3vw, 3rem)` padding. Auto-fit columns from `min(100%, 19rem)` with 1.125rem gaps. | At 740px and below, use a 1rem gap and a horizontally scrollable filter row. |
| Editor | A 3.75rem minimum header, scrollable side panels and full-width status footer frame the model. At 1051px and above, either panel can collapse. | From 741 to 1050px, keep 310px for inputs and move output below the model. At 740px and below, show one task panel below the preview and status. |
| Prepare | Flank the bed with printer and copy controls (14–18rem) and placement and export controls (15–18rem). Use 1.25rem gaps and insets. | At 980px and below, stack the bed, status, four panel buttons and active controls with 0.5rem gaps. Release the sticky bed at heights of 650px or less. |

The standard editor reserves 296–360px on the left and 282–338px on the right. Solid editing uses 265–340px for history and 285–370px for the inspector. On phones, start at 35dvh for solid editing and 28dvh for configuration and preview. Preserve the user's slider setting (22–55dvh). Measurement temporarily expands the picking area to 50dvh, capped at 28rem, and hides the dimension dock. Short screens allow the workspace to scroll. The library uses the whole area below the header.

## Elevation & Depth

Keep controls and panels flat. The local daisyUI depth and noise settings are zero. Changes of tone and 1px dividers separate adjacent regions. Use a shadow when a control or message sits above another surface.

### Shadow Vocabulary

- **View tools** (`0 4px 12px #11213538`): separates the centered camera controls from the slate canvas.
- **Workspace error** (`0 8px 24px #0e233638`): lifts a fixed error message below the header. Save recovery stays in the header without a shadow.
- **Display settings** (`0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)`): Tailwind’s large shadow for the settings popover and diagnostics.

## Shapes

The document bar, docked panels and project drawer have square outer edges. Use the daisyUI selector radius (0.32rem) for small selectors, field radius (0.375rem) for inputs and buttons, and box radius (0.625rem) for component options and Prepare panels. The camera toolbar has a 0.75rem radius. Bed copies keep a small fixed 5px radius so their rectangular extents remain visible.

## Components

### Buttons and focus

Use a filled button for Apply, Arrange all and Download. The primary and default tokens describe the wide Prepare toolbar. Default buttons have a panel fill and divider border. Side panels use a gray fill for routine actions and an outline for All operations. On hover, ordinary controls use the workspace fill and outline border. Transparent document bar actions keep light text over a lighter graphite fill (#354b61). Disabled buttons mix 58% ink into the panel for their label. Button color, background and border change over 140ms ease-out. Reduced motion removes transitions from buttons, inputs, selects, checkboxes and ranges.

Keyboard focus uses a 2px primary outline with a 2px offset. Use pale blue on the document bar (#a1cdff) and view tools (#b9c9ff). Feature rows use a 3px primary ring; bed copies use a 3px yellow ring (#facc15). Narrow layouts and coarse pointers generally raise the minimum control height to 44px.

In a Gridfinity layout, give the selected bin four square Move buttons beside Rotate. Each moves one cell. Rotate the same 1rem SVG arrow for each direction, using a 2-unit stroke and rounded ends on a 24-unit viewBox. Hide the SVG from assistive technology and give each button a matching `aria-label` and `title`, such as “Move left”.

### Save recovery

When a local save fails or another tab changes the project, open a full-width amber disclosure in the document bar. The summary announces the problem and stays visible when collapsed. Explain what reloading would replace, then offer “Download private backup” and “Save as separate project”. Let the actions wrap and use the current text color for focus outlines. The band scrolls at 30dvh. While it is open on phones, the preview is capped at 26dvh.

### Library filters and component options

Group the category buttons beside search. A pressed filter uses graphite with light text. Announce the result count and offer “Show all components” for an empty result. Each option has a part drawing, name, description and explicit start action. Include a preset selector when available and a separate resume action for work in this tab. The start action changes from a light blue tint to solid blue on hover. Focus within outlines the option.

Draw components in SVG with a shared projection, a thin outline and distinct face, side and edge tones in blue, jade or ochre. Use a 14px dot grid behind the drawing. The illustration fills the card width and stands 9.5rem high, shrinking to 8rem on phones.

### Dimensions and history

Keep numeric entry available beside slider or drag controls. Fields use the outline color, darken to muted on hover and take the primary border on focus. Invalid dimensions use an error border and nearby explanation. In the solid inspector, two-column dimensions stack for shared controls and phones. Show which features use a value, the shared or local choice, and the draft’s impact near Apply and Cancel.

History rows show the feature name first, with operation or dependency details below. Hover and focus reveal related features. Selecting a row outlines it in blue (1px inset) and opens the inspector. A part’s visibility control acts independently of its selection.

Group a drill only when its construction has one consumer. The row represents the subtraction result. Expose Hole and Position in the inspector and individual features under Construction. Keep the requested section below the primary dimensions. Distinguish the displayed draft and the applied build in the status bar.

### Viewport and navigation

Keep the persistent camera toolbar outside the canvas picking area. Hover uses #465971; pressed toggles use #dbe4ff with #1e306d text. Above 740px screen width, show the view toggles inline. Adjust labels to the **viewport container**: reduce spacing at 630–720px, visually hide grouped button labels below 630px and the Display label at 510px or less. Preserve accessible names.

At 740px and below, keep Display, orientation, Fit and Reset view on one row with a **Views** button. Restore the text labels. Views starts collapsed and exposes Perspective, Edges and 3 views in a compact row aligned below the toolbar’s right edge. Use `aria-expanded` on Views and `aria-pressed` on each toggle. Escape closes the row and returns focus to Views.

Phone panel buttons use `aria-pressed`. Customizer offers Design, Inspect and Export. Solid editing offers History, Inspector and Export; a blank part starts with Shapes. Prepare offers Copies, Placement, Printer and Export. Keep stale-preview warnings and placement feedback next to the relevant view.

### Print bed

Wrap plate actions above the bed with 0.25rem gaps. Show each plate’s ID and copy count. Selected plate controls and active Prepare panel buttons switch immediately to solid primary fill and border with primary-content text, including on hover. At 980px and below, allow the wrapped controls to scroll beyond 7rem in height and hide “Remove empty” when disabled.

Match the bed aspect ratio to the printer. Use a dashed usable boundary, a 10% grid and diagonal hatching for excluded areas. Footprints carry copy IDs and orientation. Small footprints drop the secondary label first. Keep coordinate entry and keyboard movement alongside dragging. Show placement errors and slicer import warnings before export.

Keep the plate download at the top of its panel in both enabled and disabled states. Zoom to the selected copy and recenter on list selection. Show design fit independently of placement; a known conflict requires explicit prototype confirmation. Show saved plan quantity and revision beside the single-part export path.

## Do's and Don'ts

### Do:

- **Do** keep the slate canvas (#425569) consistent across light and dark themes.
- **Do** place the measured result near its input, such as radial wall thickness beside the washer dimensions.
- **Do** preserve a visible focus outline and numeric alternatives to dragging.

### Don't:

- **Don't** give related features the same blue treatment as the selected feature.
- **Don't** cover the model’s picking area with the persistent camera toolbar.
- **Don't** let a valid placement message imply that a part will fit or print successfully.
