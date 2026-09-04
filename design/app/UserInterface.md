# User Interface

The overall UI layout, per REDESIGN.md's three-region model (Top/Bottom/Left panels) plus the modal dialog layer and the extensible panel/tool registration built up across this redesign. Written last, per REDESIGN.md's own instruction to do so once the underlying features are settled — pulls together `design/app/AppStructure.md` (`PanelRegistry`), `design/app/States.md` (`RunningState`/`DialogKind`), `design/app/SubGraph.md` (breadcrumb), and `design/app/Executions.md` (`exec_panel`).

## Layout regions

```
┌───────────────────────────────────────────────────┐
│  Top Panel  (file_panel: menu / tabs / breadcrumb) │
├──────┬──────────────────────────────────┬──────────┤
│ Left │                                  │          │
│Panel │         Canvas (node graph)       │ (Floating│
│(tools)│                                  │  panels) │
├──────┴──────────────────────────────────┴──────────┤
│  Bottom Panel  (exec_panel + registered panels)     │
└───────────────────────────────────────────────────┘
```

The Canvas is the unchanged default main content region — grid, camera, node/link rendering — showing whichever graph is currently active (per `design/app/SubGraph.md`'s breadcrumb stack / `WorkspaceViewedGraph`), regardless of Graph Type.

## Top Panel

Grounded in today's `file_panel`: a floating pill header holding the File menu (deliberately an independent overlay, not part of the tab system, so it can stay open alongside anything else), a row of tab-like buttons — Revisions / Appearance / Profiles / Variables — each opening a dropdown panel below it (`ActivePanel(Option<PanelKind>)` tracks which one, if any), and the breadcrumb (`design/app/SubGraph.md`).

`PanelKind`'s fixed set (Revisions/Appearance/Profiles/Variables) stays hardcoded, not Graph-Type-extensible — consistent with `design/app/Profiles.md`'s settings staying fixed. The breadcrumb now needs to handle arbitrary nesting depth (`design/app/SubGraph.md`'s new stack-based model) — exact scroll/collapse treatment for deep nesting isn't designed here (already flagged as open in that document).

## Bottom Panel and registered panels

`exec_panel` (`design/app/Executions.md`) uses the chrome-free `Overlay` region because it supplies
its own bottom-centered floating-pill presentation. `AppStructure.md`'s `PanelRegistry` entries
**each declare their own preferred region** (`PanelRegion::{Bottom, Left, Floating, Overlay}`)
rather than all landing in one fixed place. Bottom and Left reserve 220 px and 280 px respectively
whenever populated, collapse when empty, and use registration-ordered tabs when more than one panel
occupies the region. `Floating` supplies a draggable window, while `Overlay` directly hosts a panel
whose scene supplies its own placement and chrome. The first registered docked panel starts selected.

## Left Panel (new)

The Left Panel is a docked, registry-populated tool region. A Graph Type crate can contribute a tool (for example, Shader-specific graph arrangement) the same way it contributes an execution or preview panel. No concrete built-in Left tool is required for v1, so the region remains collapsed until one is registered.

## Modal dialogs

`RunningState::Dialog(DialogKind)` (`design/app/States.md`) — including the `VerificationFailed` variant — renders as a blocking overlay using the same backdrop pattern (`DarkenedBackdrop`) `file_panel`'s dropdowns already use for their own backdrop-dismiss behavior, but full-screen/blocking rather than anchored to a header button, matching `Dialog`'s "must be resolved before editing can resume" semantics. Per `design/system/SystemExecution.md`'s "Live validation" section, this dialog is the secondary/detail path — the primary feedback is the Run action's disabled state plus inline per-node problem markers on the canvas itself, both live during editing rather than gated behind a dialog.

## Open questions (not yet decided)

- **Left Panel's concrete tool list** — explicitly deferred, per this round's decision; only the extensibility mechanism is designed here.
- ~~**Bottom/Left multi-panel tabbing**~~ — **resolved**: both regions use tabs, ordered by registration, with the first selected by default.
- ~~Floating panel window management~~ — **resolved, minimal v1**: a `Floating` panel is a simple draggable (repositionable) overlay window — not resizable, not dockable back into `Bottom`/`Left`. Richer window management (resize, re-docking) is future work once there's an actual Floating panel (e.g. a Shader preview or Geometry viewport) to validate the need against.
- **Breadcrumb UX at deep nesting** — carried over from `design/app/SubGraph.md`'s own open question, still unresolved.
