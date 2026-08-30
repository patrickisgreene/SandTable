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

`exec_panel` (`design/app/Executions.md`) is the built-in default occupant. Per this round's decision, `AppStructure.md`'s `PanelRegistry` entries **each declare their own preferred region** (`PanelRegion::{Bottom, Left, Floating}`) rather than all landing in one fixed place — a future Shader preview or Geometry viewport might reasonably want `Floating` (a dockable window over the canvas) instead of competing for `Bottom` space with the exec panel. Multiple `Bottom`-region panels are expected to coexist as tabs, the same pattern already used elsewhere (e.g. Profile panel's Settings/Revisions tabs) — not confirmed independently for this case, but a direct, low-risk extension of an existing pattern.

## Left Panel (new)

Doesn't exist in the current codebase at all — genuinely new, per REDESIGN.md's own note. This document is **structural only**: it establishes that the Left Panel exists as a docked region for tools (REDESIGN.md's example: "auto graph layout"), and that it's populated the same extensible way as Bottom Panel content — `PanelRegistry` entries with `region: PanelRegion::Left`, so a Graph Type crate can contribute its own tool (e.g. a Shader-specific "arrange by pipeline stage" layout tool) the same way it contributes an execution or preview panel. **No concrete v1 tool list is proposed here** — deferred to a separate future design pass, per this round's decision.

## Modal dialogs

`RunningState::Dialog(DialogKind)` (`design/app/States.md`) — including the `VerificationFailed` variant — renders as a blocking overlay using the same backdrop pattern (`DarkenedBackdrop`) `file_panel`'s dropdowns already use for their own backdrop-dismiss behavior, but full-screen/blocking rather than anchored to a header button, matching `Dialog`'s "must be resolved before editing can resume" semantics. Per `design/system/SystemExecution.md`'s "Live validation" section, this dialog is the secondary/detail path — the primary feedback is the Run action's disabled state plus inline per-node problem markers on the canvas itself, both live during editing rather than gated behind a dialog.

## Open questions (not yet decided)

- **Left Panel's concrete tool list** — explicitly deferred, per this round's decision; only the extensibility mechanism is designed here.
- **Bottom Panel multi-panel tabbing** — assumed by analogy to existing tab patterns elsewhere in the app, not independently confirmed for this specific case.
- ~~Floating panel window management~~ — **resolved, minimal v1**: a `Floating` panel is a simple draggable (repositionable) overlay window — not resizable, not dockable back into `Bottom`/`Left`. Richer window management (resize, re-docking) is future work once there's an actual Floating panel (e.g. a Shader preview or Geometry viewport) to validate the need against.
- **Breadcrumb UX at deep nesting** — carried over from `design/app/SubGraph.md`'s own open question, still unresolved.
