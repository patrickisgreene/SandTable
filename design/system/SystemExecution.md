# System Execution

Describes how running a System graph works end to end: trigger, pre-flight verification, `GraphRef` resolution, compile, dispatch, and execution records. System is always `GraphExecutionKind::Execute` (per `design/system/SystemGraph.md`) — nothing here runs ahead of time; everything below happens in response to an explicit trigger.

## 1. Trigger

Two trigger sources: the editor (today's exec panel UI, tied into `RunningState::{Executing, Trace}`, unchanged from today), and headless CLI-driven execution (`sandtable run`, `design/app/CliArgs.md`) — the one other trigger source in scope for this design. No scheduled/automated triggers beyond these two.

## 2. Pre-flight verification (new)

Before anything executes, a single verification pass walks the graph and collects **every** problem at once, rather than today's behavior of failing node-by-node mid-dispatch:

- **Cycle detection** — same check the topological sort already performs (`CyclicGraph`), just reported as part of this pass instead of surfacing only once compilation is attempted.
- **Missing required inputs** — any reachable node with a required input port that has neither an incoming link nor a literal `Value` set (today's dispatch-time `MissingInput` error, moved earlier).
- **Unresolvable `GraphRef`s** — any port holding a `Value::GraphRef` whose target graph doesn't exist, or exists but fails to compile (see step 3) — checked here rather than discovered mid-run.

If verification finds any problems, **nothing executes** — all failures are surfaced together (e.g. as a list) instead of the run stopping at the first one encountered. This replaces today's "compile, then fail at whichever node hits a missing input during dispatch" behavior.

Verification recurses into nested graphs reached via `Subgraph` nodes, since they're logically part of the same executable graph — confirmed: a `Subgraph` node's contents are checked as part of the same pass (cycles, missing inputs, unresolvable `GraphRef`s all walk into it), not validated as an independent unit. See also `design/app/SubGraph.md`, which shared this same open question and is resolved identically.

## Live validation (primary path)

Per this round's decision, verification isn't only a trigger-time gate — it runs continuously while editing. The Run action stays disabled for as long as the currently-viewed graph has any of the problems listed above, and affected nodes show inline problem markers as the graph is edited, recomputed on every structural change (link/unlink, add/remove node, set/clear a literal) rather than only when the user attempts to trigger a run. This catches most problems at the moment they're introduced (e.g. deleting a link that fed a required input) instead of only when the user later tries to run.

This makes the trigger-time pre-flight pass (steps 2–5 below) mostly a formality by the time a run is actually attempted — the graph should already be known-valid. The pass still exists and still runs before every trigger (it's also what CLI-driven `sandtable run` relies on, which has no live-editing session to have validated anything continuously), and `DialogKind::VerificationFailed` (`design/app/States.md`) still exists as the place to see the full collected failure list in detail — reached via a "why is this disabled" affordance on the Run action rather than being the first and only place failures ever surface.

## 3. `GraphRef` resolution

For every `Value::GraphRef(id)` encountered during verification, the referenced graph is resolved **lazily, on demand**: if a cached compiled artifact already exists for that graph at its current revision/checksum, it's reused; otherwise the referenced graph (which must be a `GraphExecutionKind::Compile` graph — Shader or Geometry) is compiled right there as part of resolving the reference, and the result is cached keyed by that graph's revision/checksum for reuse by future runs. A referenced graph that fails to compile is a verification failure for the referencing port, not a runtime surprise later in dispatch.

## 4. Compile (topological sort)

Once verification passes, the reachable subgraph from the trigger node is topologically sorted (Kahn's algorithm, unchanged from today), in `TargetKind::Push` (downstream from a source) or `TargetKind::Pull` (upstream from a sink) direction depending on how the run was triggered.

## 5. Dispatch

The scheduler (`RunQueue`/`dispatch_ready_nodes`) drives each node through its execution states as inputs become ready. A multi-target trigger compiles each target independently into the same batch using disjoint runtime entities; overlapping scopes execute once per target and may overlap safely. Each target produces its own execution record, and a failure is collected without cancelling siblings. `fill_default_inputs` fills any unlinked input from its literal `Value` first — by this point verification has already guaranteed every required input is resolvable, so this step can no longer discover a missing input, only apply a value that verification confirmed exists. Each node then runs according to its own `NodeExecutionMode` (renamed from today's `execution_kind`, per `design/system/SystemGraph.md`):

- `Sync` — runs inline on the main schedule.
- `MainThread` — runs inline with scoped access to assets and the file-wide variable pool.
- `Background` — runs via `AsyncComputeTaskPool`.
- `Gpu` — dispatched through the GPU execution path; image outputs are read back before downstream nodes are released.

## 6. Execution records

Per CLAUDE.md's Executions Storage, each run produces a stored record. That record **includes** the compile runs of any Shader/Geometry graphs resolved via `GraphRef` during the run (linked or embedded as a summary) — giving a complete picture of everything a given System run actually depended on, not just the System graph's own nodes.

## Open questions (not yet decided)

- ~~Trigger sources beyond the manual UI trigger~~ — **resolved**: CLI-driven triggers are in scope (see "1. Trigger" above and `design/app/CliArgs.md`'s `sandtable run --sequential` flag for the parallel-vs-synchronous choice across multiple targets); no scheduled/automated triggers beyond manual UI and CLI.
- ~~Subgraph recursion in verification~~ — **resolved**, see "2. Pre-flight verification" above: a `Subgraph` node's nested graph is recursed into as part of the same verification pass, not validated independently.
- ~~How verification failures are presented in the UI~~ — **resolved**, see the new "Live validation" section above.
- ~~Cache eviction for `GraphRef`-resolved compile artifacts~~ — **resolved**: a simple bounded cache (count or size cap), evicting the least-recently-used artifacts first once it overflows. No user-facing controls or tie-in to `Vacuum` (`design/file/FileFormat.md`) — this is purely an in-memory/on-disk compile-artifact cache, orthogonal to the file format's own garbage-collection story.
