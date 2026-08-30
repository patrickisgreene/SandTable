# States

The bevy States making up the app, grounded in the actual current definitions (`crates/app/src/state.rs`, `src/load/state.rs`) plus the additions needed for the redesign's pre-flight verification (`design/system/SystemExecution.md`).

## Hierarchy

```
AppState
├── Loading  (default)
│   └── LoadState (SubState): Boot -> Asset -> Populate -> Layout -> Configure -> Present
└── Running
    └── RunningState (SubState): Edit (default) | Executing | Trace{id} | Dialog(DialogKind)
```

## `AppState` — unchanged

```rust
pub enum AppState {
    #[default]
    Loading,
    Running,
}
```

## `LoadState` — unchanged

Sub-state of `AppState::Loading`, defined in the root `sandtable` crate (`src/load/state.rs`), not `snd_app`:

```rust
pub enum LoadState {
    #[default]
    Boot,      // loading spinner setup
    Asset,     // begin asset load process
    Populate,  // read the workspace file, insert loaded data
    Layout,    // create base UI elements
    Configure, // apply user preferences from the loaded file
    Present,   // generate UI elements, ready for use
}
```

`Configure` is also where theme resolution happens (`design/app/Themes.md`): under `ThemeMode::Manual` this is just applying the stored `ThemeRef` as before, but under `ThemeMode::FollowSystem` it additionally queries the OS's current light/dark preference and picks between the Profile's `LightTheme`/`DarkTheme` slots accordingly — a small addition to what was previously a pure "read a stored value and apply it" stage.

`Present` is where `design/app/AppStructure.md`'s `PanelRegistry` gets consumed — the stage that today directly calls `spawn_main_menu`/`spawn_grid`/`spawn_exec_panel` is generalized to also iterate `PanelRegistry` and spawn every Graph Type's registered panels.

## `RunningState` — unchanged shape, one new `DialogKind`

Sub-state of `AppState::Running`:

```rust
pub enum RunningState {
    #[default]
    Edit,
    Executing,
    Trace { id: Option<Uuid> },
    Dialog(DialogKind),
}
```

`Edit` applies uniformly regardless of which Graph Type is currently being viewed — editing a Shader or Geometry graph is still `RunningState::Edit`, with the visible panel content differing only because of which Graph Type's `PanelEntry`s are relevant, not because of a distinct state. Confirmed this round, no exceptions needed.

### New: `DialogKind::VerificationFailed`

```rust
pub enum DialogKind {
    PickFile,
    UnsavedChanges,
    SaveAs,
    VerificationFailed(Vec<VerificationFailure>), // NEW
}
```

Ties the pre-flight verification pass from `design/system/SystemExecution.md` into the existing state machine rather than inventing a new mechanism. Per that document's "Live validation" section, this dialog is no longer the primary way a user discovers a problem — the Run action is already disabled while the graph is invalid, so this flow mostly covers the CLI-less detail case:

1. User triggers a System graph run while in `Edit` (only possible at all once live validation reports the graph clean, or via an explicit "show me why" affordance while it's disabled).
2. Pre-flight verification runs — including lazily compiling any `GraphRef`-referenced Shader/Geometry graphs (`design/system/SystemExecution.md`, steps 2–3) — entirely before any `RunningState` transition.
3. **On failure**: `Edit` → `Dialog(VerificationFailed(failures))`. In practice this should be rare given live validation already blocked the Run action, but remains reachable (e.g. a `GraphRef`-referenced graph that fails to compile due to something outside the currently-viewed graph). The user acknowledges and returns to `Edit`; nothing executes. Consistent with `UnsavedChanges`/`SaveAs`'s existing "must resolve before editing resumes" pattern.
4. **On success**: `Edit` → `Executing` (unchanged from today), compile + dispatch proceed, and completion auto-transitions to `Trace { id }` as it does today.

### No new state for compiling

Per this round's decision, Shader/Geometry graphs have no standalone "compile this now" user action in v1 — compiling only ever happens lazily, as a side effect of a System run's pre-flight `GraphRef` resolution (step 2 above). Since that resolution happens *before* `Executing` is entered, no `Compiling` `RunningState` is needed; it's an internal detail of the verification step, not a user-visible blocking state of its own.

## Open questions (not yet decided)

- ~~Whether `Edit` truly needs no per-Graph-Type distinction~~ — **resolved**, see above.
- ~~Live/continuous validation~~ — **resolved**, see `design/system/SystemExecution.md`'s "Live validation" section — it's the primary mechanism now, with this document's trigger-time dialog as the fallback/detail view.
- **`Trace` view and nested compiles** — `design/system/SystemExecution.md` says an execution record includes any Shader/Geometry compiles it relied on; whether/how the `Trace { id }` view surfaces that isn't addressed at the state-machine level — likely a `design/interface/*.md` concern.
