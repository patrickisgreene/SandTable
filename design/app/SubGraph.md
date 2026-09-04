# Subgraph

How nested graphs — a group of nodes acting as a single node, per REDESIGN.md's stated goal — work. Grounded in the current implementation (`core/system/src/nodes/subgraph/`, `core/app/src/core/subgraph_breadcrumb.rs`), with two scope expansions confirmed this round: arbitrary nesting depth, and generalizing the mechanism to every Graph Type instead of just System.

## Naming fix: `GraphId` vs. `GraphNodeId`

Found while grounding this document: today's code reuses `GraphNodeId` for two different things — a node's own id *within* a graph, and a *whole graph's* own identity (`Subgraph::subgraph_id`, and `design/graph/Value.md`'s `GraphRef` target). Same collision pattern as the `AppCommand`/`EditorCommand` and `GraphExecutionKind`/`NodeExecutionMode` fixes made earlier in this process. Resolved the same way: split into **`GraphId`** (a whole graph's own identity — what `GraphDatabase` keys graphs by, what `Value::GraphRef` points at, what `Subgraph` now stores) and **`GraphNodeId`** (stays scoped to "a node's id within a graph," its current sole meaning going forward).

Both types are defined together in `snd_graph` — they're symmetric graph-engine identifiers (one identifies a graph, the other a node within one), so there's no reason to split them across crates. `snd_file` (which needs `GraphId` for `Value::GraphRef` and `TargetId::Graph(GraphId)`, per `design/graph/Value.md`/`design/file/FileFormat.md`) takes a new dependency on `snd_graph` for this type — see `design/WorkspaceStructure.md`'s updated dependency graph. This doesn't pull the graph engine's execution/UI machinery into `snd_file`, just this one identifier newtype.

## The `Subgraph` node (generalized per Graph Type)

Per Graph Type crate implements its own `Subgraph`/`SubgraphInput`/`SubgraphOutput` nodes (System already has them, per `design/system/SystemNodes.md`; Shader and Geometry gain their own per this round's decision — not yet added to `design/shader/ShaderNodes.md`/`design/geometry/GeometryNodes.md`, see Open Questions). A `Subgraph` node always nests a graph **of the same Graph Type** as its parent — a Shader graph's `Subgraph` node nests another Shader graph, never a System or Geometry graph. Cross-Graph-Type references stay exclusively `Value::GraphRef`'s job (`design/graph/Value.md`), not `Subgraph`'s.

Structurally unchanged from today's `Subgraph` node otherwise:

- `graph_id: Option<GraphId>` (renamed field, per above) — the nested graph's identity. Only briefly `None`, between initial construction and the `AddNode` command minting the real id.
- `name: SmolStr` — set via the card's standard title-bar rename, giving each `Subgraph` instance a distinct label (avoids every nested-graph card showing as a generic "Subgraph," including in the breadcrumb).
- `inputs`/`outputs: BTreeMap<SmolStr, Type>` — a cached view of the nested graph's own `SubgraphInput`/`SubgraphOutput` declarations, becoming that Graph Type's own concrete `Type` (per `design/graph/Types.md`) rather than today's `VariableType`, following `design/app/Variables.md`'s move away from that restrictive enum. Resynced once, when **exiting** the nested graph (not continuously) — same deliberate timing as today, avoiding needing to react to every edit made while inside.
- Ports are computed directly from `inputs`/`outputs`: one input port per declared `SubgraphInput`, one output port per declared `SubgraphOutput`.
- An "Open ↗" button in the node's footer enters the nested graph.

## Arbitrary-depth nesting (new)

Today's `SubgraphBreadcrumb` is a single `Option<entry>` — root-only nesting, a subgraph can't contain its own `Subgraph` node. Confirmed this round: the redesign supports **arbitrary depth**. `SubgraphBreadcrumb` becomes a stack:

Structured-control-flow nodes can also own multiple named child graphs through
`OwnedGraphRegions`. Unlike `SubgraphSpec`, these regions do not publish a dynamic parent-node
interface and are not reusable graph references. The same breadcrumb and lifecycle machinery opens
and owns them by a stable region key. Shader's side-effecting `If` is the first user, with `then`
and `else`. Shader `Loop` owns `body`; its loop-carried value interface is declared by the parent
node and mirrored onto dedicated aggregate `LoopInput`/`LoopOutput` boundary nodes whenever the
body is opened.

```rust
#[derive(Resource, Debug, Default)]
struct SubgraphBreadcrumb(Vec<SubgraphBreadcrumbEntry>);

struct SubgraphBreadcrumbEntry {
    node:     GraphNodeId, // the Subgraph node's id, in whichever graph contains it
    subgraph_id: GraphId,   // the nested graph's own id
    label:    String,       // snapshot of the Subgraph card's name at entry time
}
```

Entering a subgraph pushes an entry; exiting pops one (running that level's `resync_subgraph_ports`-equivalent as it pops, same as today's single-level exit behavior). The currently-viewed graph is always the top of the stack (or the file's root graph, if the stack is empty) — `WorkspaceViewedGraph` follows the same pattern as today, just now driven by stack-top instead of an `Option`.

## Downstream consequences of arbitrary depth

- **Verification** (`design/system/SystemExecution.md`) already recurses into `Subgraph` nodes; that recursion must now go to arbitrary depth rather than one level, which the existing description already accommodates conceptually (it wasn't depth-limited in its own wording, just written against a root-only mental model).
- **Compile/execution** walks (`design/shader/CompileShader.md`, `design/geometry/CompileGeometry.md`, `design/system/SystemExecution.md`) similarly need to treat a nested `Subgraph`'s contents as part of the same reachable-node walk, recursively, not just one level in.
- **Variables** (`design/app/Variables.md`) stay per-graph at every depth — a deeply nested subgraph has its own `Variables` component same as any other graph, unaffected by nesting depth.

## Open questions (not yet decided)

- ~~Adding `Subgraph`/`SubgraphInput`/`SubgraphOutput` to Shader/Geometry~~ — **resolved**, added to `design/shader/ShaderNodes.md`/`design/geometry/GeometryNodes.md`.
- ~~Cycle detection across nesting~~ — **resolved**: the same recursive verification walk that already descends into `Subgraph` nodes (`design/system/SystemExecution.md`, `design/shader/CompileShader.md`, `design/geometry/CompileGeometry.md`) tracks the stack of `GraphId`s currently being visited as it recurses. If a `Subgraph` node's target `GraphId` is already on that stack, that's a cycle — reported as a verification failure the same way a missing-input or unresolvable `GraphRef` is, no separate mechanism needed. Works at arbitrary depth for free since it's just a stack membership check, not a fixed-depth traversal.
- ~~Where `GraphId` is physically defined~~ — **resolved**, see above: `snd_graph`.
- ~~Subgraph recursion in verification~~ — **resolved**: confirmed, a `Subgraph` node's nested graph is recursed into as part of the same verification pass as its parent (cycles, missing inputs, unresolvable `GraphRef`s), not validated as an independent unit — see `design/system/SystemExecution.md`'s "Pre-flight verification" section, which shared this exact open question.
- **Performance/UX of deep nesting** — no limit is proposed, but arbitrary depth was a green-field decision, not something validated against, e.g., breadcrumb UI legibility at depth 10.
