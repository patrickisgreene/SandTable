# Variables

File-wide global variables usable from any graph in the file, matching CLAUDE.md's original framing: "file level global variables that can be used in any graph type" — one shared pool for the whole file, not scoped to an individual graph.

**History of this decision, kept for context**: an earlier pass of this document moved Variables to be per-graph-scoped instead, reasoning from the current code's own TODO comment ("once more than one graph can be open at a time, this should become a component on the graph's own entity instead of a global resource"). That per-graph design is reverted here — the user wants every graph in the file, regardless of Graph Type, reading and writing the exact same shared variable pool, matching the original brief. The multiple-simultaneously-open-graphs problem the per-graph design was solving for is real, but it's solved differently below (a single shared `Resource`, not a per-graph `Component`) rather than by splitting the pool.

## Grounded in the current implementation

`Variables` is an app-wide resource owned by `snd_app`, not by the editor or a concrete Graph Type. `VariableId(u64)` provides stable identity and each `Variable` stores a stable `VariableTypeId { graph_type, local_type }` plus its generic `RawValue`. The editor only renders and edits the pool through graph-type registrations.

## Data model

- **`VariableId(u64)`** — stable identity across reorders/deletes/renames, unchanged in role from today, generated **file-wide** (there is only ever one pool, so there's only one id space).
- **`Variable { id, name, ty, value }`** — `ty` is a stable `VariableTypeId` containing the registering Graph Type's ID and stable local type ID; `value` is a `RawValue`. `VariableTypeRegistry` entries provide the display label, exact erased `PortType`, accepted `RawValue` type path, default value, and either a standard or graph-provided literal-control factory. A reading Graph Type may map a foreign variable onto any local type that accepts its concrete `RawValue`.

## Storage

Own top-level storage domain in `design/file/FileFormat.md`'s unified op log — `domain: Variables`, a singleton `TargetId::Variables` target. Within that target, entries use `variables.<id>.name`, `.type`, and `.value`, plus `variables.next_id`; the `.type` value is the stable `graph_type:local_type` encoding. Variable edits never enter general Properties or a graph target.

## ECS representation

`Variables` stays a global `Resource` (not a per-graph `Component`) — there is exactly one instance for the whole open file, mirroring the storage shape above. Multiple simultaneously-open/referenced graphs (e.g. a System graph and the Shader graph it references via `ShaderProgram`) all read and write this same resource; there's no per-graph isolation to preserve.

## UI

The CRUD panel is dynamically populated from `VariableTypeRegistry`; it has no dependency on System's `Type`. Standard scalar controls use `snd_controls`, while a Graph Type can register a custom literal-control factory for new value types. Switching the viewed graph or entering a Subgraph never changes the list.

## Per-Graph-Type variable nodes

Every Graph Type gets `VariableInput`/`VariableOutput` nodes, reading/writing the shared file-wide pool:

- **System** already has them (`design/system/SystemNodes.md`), previously described as reading/writing "their own owning graph's" Variables — that binding now points at the shared pool instead.
- **Shader** and **Geometry** get the same two nodes, added to `design/shader/ShaderNodes.md` and `design/geometry/GeometryNodes.md` respectively (already listed there under each doc's "Subgraph & Variables" section).

All Graph Types can both read (`VariableInput`) and write (`VariableOutput`) — there's no read-only restriction for Compile-kind graphs (Shader/Geometry). A Shader or Geometry graph writing a variable takes effect the next time that graph compiles (per its `GraphExecutionKind::Compile` timing, `design/NodeGraph.md`), the same way any other side effect of a compile becomes visible only once the compile actually runs.

## Subgraph interaction

A nested graph (via a `Subgraph` node, `design/system/SystemNodes.md`) reads/writes the **same shared** file-wide pool as its parent and every other graph in the file — nesting depth has no effect on which variables a `VariableInput`/`VariableOutput` node sees, consistent with variables being file-wide rather than per-graph. Passing values into/out of a subgraph *as an interface* (rather than through the global pool) still goes exclusively through `Subgraph`'s dedicated `SubgraphInput`/`SubgraphOutput` node mechanism — the two mechanisms coexist for different purposes (explicit interface vs. ambient shared state).

## Registration contract

Graph Type crates register variable types through `RegisterVariableTypeExt` and implement the reflected `VariableNodeSpec` contract on their Variable Input/Output nodes. The shared editor uses that contract to keep stable selections and graph-local port types synchronized without importing any concrete node crate. Runtime variable access is keyed by `VariableId`, so renaming a variable never breaks an executing node's binding.
