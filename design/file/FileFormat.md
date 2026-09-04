# File Format

The `.snd` file format: a single RON encoding (no bincode-next), one unified append-only operation log for every domain instead of today's three parallel per-domain CRDT databases (graph/listmap/properties) — plus a trailing self-describing index that makes reading a single target cheap, and a clear split between what bounds file growth (`Purge`) and what physically reclaims disk space (`Vacuum`). The AI domain described in `design/app/AI.md` stores non-secret agent/provider profiles, conversations, pairings, permissions, and audit records in the same log.

There is no separate settings/config file alongside this one: all persistent document and
non-secret AI state other than loadable-extension files themselves (which live in the platform
extensions directory, per `design/DirectoryStructure.md`) lives inside this one `.snd` file's
domains below. AI credential values are the deliberate exception: `design/app/AI.md` keeps them in
the operating-system credential manager so a shared `.snd` file never carries secrets.

## Encoding: RON only

There is exactly one encoding. "Binary" and "textual" are not two different serializations — they're the same RON content in two presentations:

- **Textual** — plain RON, human-readable, directly editable/debuggable, appendable line by line.
- **Binary** — the same RON content, zstd-compressed as one blob (see `design/file/Compression.md`).

No bincode-next anywhere in this format.

## Structure: one append-only log, plus a trailing index

Every edit to every domain — Graph, Themes, Profiles, Variables, Properties, Executions, LinkedFiles, and AI — is a chronological sequence of tagged operations, one RON value per line. Reading the file in the general case means replaying this sequence in order to rebuild in-memory state. But the common case — open one target (one graph, for `sandtable run --graph`, or for resolving one `Value::GraphRef`) — doesn't need that: a small trailing index (below) lets a reader jump straight to just that target's relevant lines.

### File layout

```
line 1:        header (format version, etc.)
line 2..N:     op records, RON, one per line, strict append order
line N+1:      the current Index op (domain: Meta, target: File)
last 24 bytes: fixed binary footer — magic b"SNDX" (4B) + u64 LE byte offset of the Index line (8B)
               + u32 LE checksum of that offset (4B) + reserved padding (8B)
```

The footer is the only non-RON-line content in the file, and it exists purely to turn "find the current index" into an O(1) seek instead of a full backward scan. Everything else is ordinary RON text, line by line.

### Op record shape

```ron
(
    seq: 1042,                                 // monotonic, file-wide, assigned at append time — canonical order
    ts: "2026-08-29T14:03:11Z",                // wall-clock, advisory only, RFC3339
    author: ClientId("b7e1c2a0-...-install"),  // app-session writer, see "Client identity" below
    actor: Some(ActorId("agent-...")),          // AI origin only; otherwise None
    action: Some(ActionId("action-...")),       // AI tool/batch correlation; otherwise None
    domain: Graph,                              // Graph | Themes | Profiles | Variables | Properties | Executions | LinkedFiles | AI | Meta
    target: Graph(GraphId("...")),              // TargetId, see below
    kind: Op(LinkGraphNode(..))
        | Snapshot(state: ..)                   // cached materialized state of `target`, see "Snapshot" below
        | RevisionMarker(label: "before refactor")
        | ClientRegistration(ClientId(..))      // domain: Meta only, see "Client identity" below
        | Index(entries: {..}),                 // domain: Meta only
    csum: 0x1a2b3c4d,                           // xxh3 of this line's bytes minus this field
)
```

```rust
enum TargetId {
    Graph(GraphId),
    Theme(RecordId),
    Profile(RecordId),
    Execution(RecordId),
    Variables,  // singleton — the one file-wide variable pool, see design/app/Variables.md
    Properties, // singleton — the one file-wide flat bag
    LinkedFiles,// singleton — persisted reference-file paths
    AiProfile(RecordId),
    AiConversation(RecordId),
    AiAudit,    // singleton append-only live audit target
    File,       // domain: Meta only — the Index/footer bookkeeping target
}
```

`domain` spans everything the app's storage sections describe: Graph, Themes, Profiles, Variables, Properties, Executions, LinkedFiles, and AI. Each individual `Graph` (per `design/app/SubGraph.md`, arbitrarily nested and independently identified by its own `GraphId`) is its own `target`, with its own independent history, snapshot, and index entry — nesting depth has no effect on this structure. `Variables` and `LinkedFiles` are singleton targets, like `Properties`. AI profiles and conversations are independently indexed targets; the live audit is a dedicated target whose entries remain live until an explicit audit-clear action retires them.

Each graph stores its Graph Type in the reserved `graph_type` graph attribute. Files created before
this attribute existed remain valid: an absent value means the built-in `system` Graph Type. The
attribute is the stable identity used by runtime type/execution registries and by conditional
extension-panel visibility; it is not inferred from the graph's current node contents.

Compensating restore uses filtered replay rather than embedding old values in every operation: replay from the last usable snapshot while omitting the restoring session's post-marker operations, then use the target state's `diff` implementation to produce new forward operations. This preserves interleaved foreign edits without expanding every value-setting record.

### Client identity

`ClientId` is generated once per application session and registered in every `.snd` file that session writes. It distinguishes concurrent/running writers without platform configuration. Because it is intentionally not durable across restarts, selective restore considers only operations from the current launch to be "mine."

AI operations retain this process/session `ClientId` and additionally set `actor` and `action`.
`ActorId` identifies the agent profile or paired external client; `ActionId` correlates one tool call
or approved mutation batch with its audit entry and resulting operations. These fields are optional
so ordinary user, CLI, and extension operations do not invent an AI identity.

### Conflict detection stays scoped per target, not per log position

Two ops being adjacent in the log doesn't mean they conflict. Conflict detection applies exactly like a per-domain `conflicts_with` model, scoped by each op's `target` rather than by which physical database it lived in. The log's job is durability, ordering, and cheap targeted reads; the CRDT conflict model itself is `snd_file`-level logic, not `snd_graph`.

## The trailing Index

`Index.entries` maps each `TargetId` to:

```ron
(
    version: 1042,                        // monotonic per-target op counter — see "GraphRef caching" below
    snapshot_offset: Some(88213),         // byte offset of the latest Snapshot line for this target, or None
    tail_offsets: [90344, 90501, 91002],  // ops appended after that snapshot — read-performance bookkeeping only
    revision_markers: [(seq: 900, offset: 88900, label: "before refactor")],
    dead_before: 40000,                   // bytes before this offset are purge-eligible, see "Purge" below
)
```

Reading a single target means: seek to `EOF - 24`, read the footer, jump to the Index line, look up the target, read its `Snapshot` line plus its short tail — nothing else in the file is touched. This directly serves the "designed for multiple concurrent users" and cheap-incremental-I/O goals: a reader interested in one graph never pays for the rest of the file's history.

**Resilience to hand-editing.** The index is always an optional optimization, never a correctness requirement. If a human edits the file in a text editor (adds, removes, or reorders a line) and the footer's recorded offset no longer points at a well-formed, checksummed `Index` line, the reader silently falls back to a full linear scan/replay from byte 0 — exactly the general-case behavior described above — and regenerates a correct index and footer on the next save. The file stays genuinely hand-editable; the index just stops helping until it's rebuilt.

## `Snapshot`: a cache, not a compaction

A `Snapshot` op carries a target's full materialized current state, inline, as RON data. Its only purpose is letting a reader skip replaying everything before it for that target — **it does not remove or supersede the fine-grained ops it summarizes.** Those ops stay in the log, fully intact and available for revision viewing and compensating restore, until `Purge` (below) actually removes them once they age past the retention window.

This is a deliberate departure from an earlier version of this design that used an abstract `Squash` op to mean "these superseded ops are replaced by this merged state." Making `Snapshot` purely additive is what lets the format have fast reads *and* full restore fidelity within the retention window at the same time, instead of trading one for the other.

- **Graph/Themes/Profiles/Variables/Executions/LinkedFiles/AI profiles/AI conversations** snapshot opportunistically (e.g. once a target's tail grows past a threshold, or on every save — a simple starting default, tunable once real edit-session sizes are known) purely to keep reads fast. Their actual history depth is governed entirely by the retention window below, independent of snapshot cadence.
- **AI audit** may snapshot for read performance, but live audit entries are exempt from the ordinary revision-window purge. Only an explicit audit-clear action makes them purge-eligible; clearing a conversation does not clear its audit.
- **Properties** has no revision history at all (a flat map, no per-key history) — it can snapshot after literally every write, since its tail is always trivially short. See "Purge" for how its lack of history is actually enforced.

### GraphRef caching

`Value::GraphRef` resolution (`design/graph/Value.md`, `design/system/SystemExecution.md`, `design/shader/CompileShader.md`, `design/geometry/CompileGeometry.md`) needs to know "has the referenced graph changed since I last compiled it" cheaply. The Index entry's `version` field — a monotonic per-target append counter, bumped by one on every op (including `Snapshot`s) appended to that target — is that cache key:

- O(1) to maintain (an increment) and O(1) to query (one Index lookup), no content hashing needed on the hot path.
- A false "changed" (recompiling when content happens to be identical after an edit-then-revert) just costs a wasted recompile; a false "unchanged" is impossible, since it's a strict counter rather than a hash.
- **Persists across process restarts**, so a short-lived `sandtable run` CLI invocation can key an on-disk compile-artifact cache (e.g. `<cache-dir>/compiled/<graph-id>-<version>.bin`) and skip recompilation across separate invocations, not only within one long-lived GUI session.

## `Purge`: bounding history depth, cheaply

`Purge` is what actually enforces the retention window — it is the only thing that removes ops from being considered "live," and it is split into two halves with very different costs:

- **Logical purge** (checked on every save, O(1)): once a target has more `RevisionMarker`s than the retention cap, its `dead_before` field in the Index is advanced past the ops belonging to squash-eligible generations older than the oldest surviving marker. This is just a field update inside the Index line that save is already rewriting — no extra lock, and it never touches or blocks any other target's data. This is deliberately different from an earlier version of this design where purge was a full-file rewrite triggered by any one target's history — that meant one busy graph aging out old revisions could force a rewrite touching every unrelated theme, profile, and other graph in the file.
- **`Vacuum`** (manual only, v1): a "Compact File" action (`design/app/UserInterface.md`'s Top Panel File menu) is the only operation that physically reclaims the bytes logical purge has marked dead. It reads the whole file, keeps only bytes not marked dead by any target's `dead_before`, and writes a fresh compacted file + Index + footer via the same temp-file + atomic-rename pattern `design/file/Compression.md` already uses. This needs a full exclusive lock for its duration — the same cost class as a compressed save. There is no automatic trigger for v1; the file simply grows somewhat more than strictly necessary between manual compactions, which is an acceptable, predictable tradeoff over an auto-heuristic that could surprise a user with a slow save at a bad moment.
- **Retention window**: the last **100 revisions** per target — a firm v1 default now, not a placeholder, tunable later once real usage data exists (nothing about the design depends on this exact number, so revisiting it is a config change, not a redesign). Those retained revisions are the only safety net — once a target's history ages past the window and a `Vacuum` actually runs, the purged ops are gone for good, with no separate archive/export.
- **Properties** has no revision history at all, so its logical-purge threshold is effectively zero — its superseded writes become purge-eligible almost immediately, consistent with it having no `RevisionMarker`s to retain in the first place.

## Corruption detection and recovery

- Every op line's `csum` (xxh3 of the line's own bytes) is verified **lazily** — only for lines actually read, which thanks to the Index is normally just one target's snapshot and tail, not the whole file.
- **Crash mid-append**: at most one incomplete trailing line can result, since a writer appends a complete line as its unit of durability. On open, if the bytes past the last confirmed-good newline don't parse as a valid, checksummed line, the reader silently discards exactly that trailing partial line and logs a warning ("recovered from an incomplete write, discarded N trailing bytes") — the file is treated as ending at the last good line. This degrades to "the last unsaved edit is lost, everything else is intact," the expected outcome for a crash mid-write.
- **Mid-file corruption** (a checksum failure that is *not* the trailing-partial-write case) is reported as genuine corruption requiring user attention — a hard load error naming the affected byte offset/target, never silently skipped.
- The footer and Index line are themselves just another checksummed op line — if either is missing or fails its checksum, the reader falls back to a full linear scan (per "Resilience to hand-editing" above), which is never itself a fatal condition.
- A writer fsyncs after each append before reporting success to its caller, favoring durability by default.

## Locking and multi-client concurrency

Still uses file locking (fs4-based shared/exclusive lock model), with critical sections now concretely bounded by the structure above rather than merely asserted:

| Operation | Critical section |
|---|---|
| Normal edit append | O(size of the new op(s) + one Index line) — independent of total file size, log length, or other targets |
| Logical purge | Piggybacks on the same append above — no separate lock event |
| `Vacuum` | Full file, exclusive lock for the whole read-drop-dead-bytes-write-rename cycle — rare and explicit |
| Compressed save | Full file, exclusive lock — unchanged from `design/file/Compression.md` |

This directly serves "designed for multiple concurrent users": concurrent writers append in sequence, each holding an exclusive lock only long enough to write a handful of lines, rather than contending over rewriting the whole file.

## File identification

The file's leading bytes double as both a format marker and a compression indicator — no separate explicit "is this compressed" flag is needed: plain RON text starts with a human-readable RON value, while a compressed file starts with zstd's own magic bytes. The reader sniffs the first few bytes to decide which path to take.

## Open questions (not yet decided)

- ~~Exact revision retention count~~ — **resolved**: 100 per target, firm v1 default, see above.
- **Snapshot cadence** — "every save" is a reasonable, simple starting default for Graph/Themes/Profiles/Executions/LinkedFiles/AI profiles/AI conversations; whether a size- or count-based tail threshold is worth the extra bookkeeping isn't decided, and there's no data yet on typical edit-session shapes to tune it from.
- **`Vacuum` UX details** — confirmed manual-only for v1 (per this round's decision); the File menu entry's exact placement/confirmation flow still isn't designed in detail, but it lives in `design/app/UserInterface.md`'s Top Panel File menu alongside the compressed/plain toggle (see below) — a concrete home even if the interaction details aren't fleshed out yet.
- ~~How a user toggles compressed vs. plain mode~~ — **resolved**, see `design/file/Compression.md`: a Properties-storage (file-wide) preference, exposed via the same Top Panel File menu as `Vacuum`.
- ~~`crc32c` vs `xxh3`~~ — **resolved**: `xxh3`, for speed — no meaningful integrity-strength difference between the two at this scale.
