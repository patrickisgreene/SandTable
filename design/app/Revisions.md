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
3. **Selective/compensating, not a rewind** — restoring doesn't truncate the log or replace the target with an old snapshot. The reader replays the target while omitting the current session's ops after the chosen marker, then diffs the live state against that filtered result. Applying that diff as a new edit preserves interleaved operations authored by other sessions, including later writes to the same field. The log only grows.

`ClientId` is session-scoped. A restart intentionally begins a new identity, so restore only removes edits made during the current launch; edits from earlier launches are treated like another client's edits.

## Op invertibility

Restore does not require each serialized op to carry its old value. Domain state `diff` implementations produce the compensation after filtered replay, avoiding the same-field collaborator overwrite that a literal old-value inverse could cause.

## Interaction with compaction

Per `design/file/FileFormat.md`'s revised model, a `Snapshot` op is a **read-performance cache only** — it never removes or supersedes the fine-grained ops it summarizes. Those ops stay fully intact in the log until `Purge` actually removes them once they age past the retention window. This means restore invertibility holds for **anything still inside the retention window, regardless of how many `Snapshot`s have been taken in the meantime** — there is no separate "squash boundary" that silently narrows what's restorable. The only real cutoff is the `Purge`/`Vacuum` boundary itself, which is already documented and accepted as a hard "gone for good, no exceptions" limit (see `design/file/FileFormat.md`'s Purge section) rather than a new gap to solve here.

## Checkpoints and UI

A successful save writes one marker for every changed graph, custom theme, profile, or Variables pool. Labels are automatic change summaries. Each supported target exposes newest-first history; a row expands to show its grouped-operation summary and requires an explicit confirmation before restore. Built-in themes remain immutable.

Snapshot-only legacy files remain readable. Their latest snapshot is the baseline for future markers, but history predating fine-grained records cannot be reconstructed or restored.
