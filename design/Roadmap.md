# Roadmap

Answers `DESIGN_PASS_2.md`'s meta questions (GitHub Pages, generating docs from Rust docs, how to sequence implementation) and gives a readiness verdict for the `design/` doc set as it stands after this second pass.

## Publishing the design docs (GitHub Pages)

Recommend deferring the actual site/CI setup until real code exists — there's nothing to link the docs against yet, and the doc set itself is still likely to move as implementation surfaces gaps. When it's time: `mdBook` is the natural fit for a Rust project (idiomatic, trivially wired into a `cargo doc`-adjacent workflow, has a mermaid preprocessor for the diagrams already used throughout `design/`), driven straight off the existing `design/` tree with minimal restructuring. Treat this as one of the later Roadmap steps below (step 10), not a prerequisite for starting implementation.

## Generating docs from Rust docs, deleting `design/` once built

Recommend against wholesale deletion once the app exists. Rustdoc documents *current* API/behavior — what a type or function does today. `design/*.md` documents *why* — the rationale, the alternatives that were rejected, the sequence of decisions that got here (the very thing this pass spent most of its effort preserving, e.g. why `Variables` moved from file-wide to per-graph, why `Snapshot` is additive rather than a `Squash`). These serve different audiences and neither substitutes for the other long-term.

A better fit than "generate rustdoc, delete design docs": a periodic **docs freeze** pass at major milestones (roughly, after each Roadmap step below ships) — strip fully-resolved "Open questions" sections down to a one-line summary of what was decided, keep the rest, and cross-link into rustdoc where a doc comment now says the same thing more precisely. `design/` shrinks over time as content graduates into code + doc comments, but it doesn't disappear.

## Proposed implementation plan sequence

Ordered to match the dependency direction `design/WorkspaceStructure.md`'s crate graph already implies (leaves first: `snd_extension`/`snd_graph`/`snd_file`, then `snd_graph_exec`/`snd_app`, then `snd_editor` and its UI-tier crates, then Graph Type crates). Each numbered item is a natural unit for one future plan file. Step numbering is unchanged from earlier drafts of this document despite this pass's `snd_graph`/`snd_editor` crate split — the split's two new crates (`snd_graph_exec`, and `snd_editor_widgets`/`snd_editor_controls`/`snd_editor_elements`) land as part of the existing steps whose content they were carved out of (steps 3 and 5 below), rather than getting their own numbered steps, to avoid a wholesale renumbering of this list's cross-references elsewhere in this document:

1. **Workspace restructure & renames** — `design/DirectoryStructure.md`'s layout (now including the `snd_graph_exec`/`snd_editor_widgets`/`snd_editor_controls`/`snd_editor_elements` crate stubs this pass added), `core` → `bootstrap`, `AppCommand`/`EditorCommand`, `GraphExecutionKind`/`NodeExecutionMode`, the `GraphId`/`GraphNodeId` split. Purely mechanical, no behavior change — de-risks everything after it by getting naming/layout right before new logic lands on top.
2. **`snd_file` rewrite** — unified RON op log, trailing index + footer, `Purge`/`Vacuum`, `Compression`. Self-contained; nothing above it needs to exist yet.
3. **`snd_graph` + `snd_graph_exec` generalization** — `snd_graph`: generic `PortType<T>`/`GraphTypeSystem` trait, the `RawValue` (`Vec<u8>` + reflect) representation + `GraphRef`, node schema versioning, the `ExtensionNode`/`PropertyBag` skeleton. `snd_graph_exec` (this pass's new crate, split out of what was previously just `snd_graph`'s `exec/` module): the compiler/scheduler/`GraphExecutionKind` engine — its logic not touching extensions can land alongside `snd_graph` itself, but its `ExtensionNode` Cli/Wasm dispatch wiring necessarily lands after step 4 below, since that's what it depends on for that piece.
4. **`snd_extension`** — manifest parsing (RON), Cli backend first (simpler, no persistent-process lifecycle), then Wasm.
5. **`snd_system` extraction** — move `nodes/` out of `snd_editor` into `snd_system`, and (this pass's decision, natural to do at the same time since both touch the same crate's module boundaries) split `snd_editor`'s `interface/` into the new `snd_editor_widgets`/`snd_editor_controls`/`snd_editor_elements` crates, leaving `snd_editor` itself holding only `edit/`, `keybindings/`, and `PanelRegistry`. Also: wire System's concrete `GraphTypeSystem` impl, `PanelRegistry` wiring (`design/app/AppStructure.md`), the `Compare`/`Cast`/`Branch` gap-fill and `LoadAsset` removal from an earlier pass.
6. **App-level features** — Themes (light/dark/`FollowSystem`), Profiles, Variables (file-wide `Resource`, its own storage domain), Revisions (compensating restore), live validation, `UserInterface`'s Top/Left/Bottom/Floating regions.
7. **Arbitrary-depth Subgraph nesting** + same-type cycle detection, CLI `run` (including the new graph-label metadata), Executions storage/`exec_panel`.
8. **`snd_shader`** — Type system, `ShaderNodes`, `CompileShader`/`ShaderProgram` cross-stage linking.
9. **`snd_geometry`** — Type system, `GeometryNodes`, `CompileGeometry`.
10. **Extension-defined Graph Types** (declarative UI panels, full manifest schema) + polish (hot-reload investigation, Cli sandboxing hardening, the doc site above).

## Readiness verdict

**Correction to an earlier version of this section**: it previously claimed this pass had already "closed the cross-file inconsistencies and dangling `ANSWER:` fragments." That was aspirational, not accurate — as of the start of the doc-update pass that produced this revision, 18 `ANSWER:` fragments were still sitting unmerged across 8 files, plus several doc-internal staleness issues (a leftover "bincode-next" reference in `WorkspaceStructure.md`, two of that same document's open questions already answered elsewhere but never cross-linked). That merge pass is what this revision of the doc set actually represents; the verdict below reflects the doc set *after* it, not before.

The doc set is in good shape to start on plan file 1. Crate boundaries, the generic graph engine, the file format, and the extension model are all specified in enough depth to implement against.

**Worth re-checking before/during steps 2–3 specifically**: two decisions from this pass are wide-reaching rather than local edits — the `Value` enum's replacement with `RawValue` (`Vec<u8>` + Bevy reflect, `design/graph/Value.md`) touches `snd_file`'s op payload shape, port literals, `PropertyBag`, Variables, and Profile settings all at once; and Variables reverting from per-graph back to file-wide (`design/app/Variables.md`) changes its storage domain, ECS representation, and every Graph Type's node set. Both are now reflected consistently across the docs that reference them, but because they ripple this wide, it's worth a deliberate re-read of `design/graph/Value.md` and `design/app/Variables.md` against the rest of the doc set right before implementing steps 2 ("`snd_file` rewrite") and 3 ("`snd_graph` generalization") specifically, in case implementation surfaces a doc this pass missed.

Genuinely fine to leave open past this pass — none of these block plan files 1–4, and several won't matter until much later steps:

- Full extension manifest schema (field-by-field) — step 4/10.
- `WeslEmit` trait signature — step 8.
- Snapshot cadence tuning, exact `Vacuum` UX flow — step 2, tune from real usage.
- Per-Graph-Type preferences' future home (if ever needed) — no home designed, not blocking.
- Left Panel's concrete tool list — step 6, explicitly deferred by design.
- Bottom Panel multi-panel tabbing confirmation — step 6, assumed by analogy, not independently confirmed.
- Deep-nesting breadcrumb UX — step 7, cosmetic.
- Revision labels (custom vs. auto-generated) — step 6, cosmetic.
- Executions' live progress display for in-flight `GraphRef` compiles, and per-node failure detail for referenced compiles — step 7, UX polish on top of already-working data.
- `SystemNodes.md`'s full v1 node-set curation (only gap-fill nodes added so far) — step 5, ongoing curation rather than a blocking gap.
- Whether Boolean/`CurveToMesh` are v1-feasible — step 9, a product-priority call, not a design one.
