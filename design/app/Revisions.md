# Revisions

Per-target revision history and restore, per CLAUDE.md's "store revisions of the current graph so they can be viewed / undo the file if needed." Mostly greenfield: the earlier codebase exploration confirmed there's no undo/redo at all today, only read-only CRDT history viewing (Profiles/Themes' Revisions tabs). This document designs the restore mechanism, not just documents existing behavior.

## Revision = a marker op in the unified log

Per `design/file/FileFormat.md`'s unified append-only log, a "revision" is an explicit **`RevisionMarker`** op — consistent with how `Snapshot` already works as an ordinary log entry rather than a separate structure:

```ron
(seq: .., ts: .., author: ClientId(..), domain: Graph, target: Graph(GraphId(..)), kind: RevisionMarker(label: "..."), csum: ..)
```

A marker groups everything appended for that target since the previous marker into one checkpoint. This mirrors today's `amend()` behavior (folding many small in-session edits into the currently-open revision rather than creating one per keystroke) — a marker is written at natural checkpoint boundaries (e.g. on save, or after a batch of related edits), not after every single op.

## Viewing

Unchanged in spirit from today's Profiles/Themes Revisions tabs: a read-only list of a target's `RevisionMarker`s (timestamp, author, label), expandable to see the ops grouped under each one. This same pattern now also applies to Graphs, which didn't have an equivalent read-only history view before.

## Restore: coarse-grained, per-target, selective/compensating

Confirmed this round as the model:

1. **Coarse-grained** — the user picks a past `RevisionMarker` for a target (a graph, a theme, a profile, ...) and restores to it. No step-by-step undo/redo stack.
2. **Per-target** — each target (a specific `GraphId`, a specific Theme/Profile record) has its own independent history and its own restore action. Restoring a graph never touches an unrelated theme or profile, even if their edits happened around the same time.
3. **Selective/compensating, not a rewind** — restoring doesn't truncate the log or revert the target's full state to the historical snapshot (which could silently discard another client's concurrent edits made since that point — unacceptable given multi-client concurrent editing is a core goal, per REDESIGN.md). Instead: compute the set of ops **the restoring client itself** made to that target since the chosen marker, compute their **inverse**, and append the inverses as new forward ops. Other clients' ops to the same target in that window are left completely untouched. The log only ever grows — restore is just another kind of append, same as every other edit.

## Op invertibility

This model requires every op type in the unified log to have a well-defined inverse (e.g. a link-creation op inverts to a link-removal op, a property `Insert` inverts to either a `Remove` or restoring the prior value). This is a real constraint on the op set's design, not automatic — worth keeping in mind as `design/file/FileFormat.md`'s exact op-record shape gets filled in.

## Interaction with compaction

Per `design/file/FileFormat.md`'s revised model, a `Snapshot` op is a **read-performance cache only** — it never removes or supersedes the fine-grained ops it summarizes. Those ops stay fully intact in the log until `Purge` actually removes them once they age past the retention window. This means restore invertibility holds for **anything still inside the retention window, regardless of how many `Snapshot`s have been taken in the meantime** — there is no separate "squash boundary" that silently narrows what's restorable. The only real cutoff is the `Purge`/`Vacuum` boundary itself, which is already documented and accepted as a hard "gone for good, no exceptions" limit (see `design/file/FileFormat.md`'s Purge section) rather than a new gap to solve here.

## Open questions (not yet decided)

- **Exact per-op-type inverse rules** — asserted as a requirement above, not worked out op-by-op.
- **Graph-level revision-viewing UI** — Profiles/Themes already have a panel with this; an equivalent for Graphs isn't designed yet, likely belongs in `design/app/UserInterface.md` or `design/interface/*.md`.
- **Revision labels** — sketched above as a `label` field on `RevisionMarker`, but whether/how a user assigns a custom label (vs. an automatic timestamp-based one) isn't discussed.
