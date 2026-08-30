# System Nodes

The System Graph Type's concrete node library. Unlike Shader/Geometry (genuinely new, proposed from scratch in their own `*Nodes.md` docs), this is primarily a **migration inventory** — the current `crates/editor/src/nodes/` content, moving to `crates/system/src/nodes/` per `design/DirectoryStructure.md`, with notes on what needs to change given the redesign's new asset-sourcing model.

## Current inventory (migrates as-is)

| Category | Node | Purpose |
|---|---|---|
| — (root) | `Constant` | Outputs a fixed literal value (single output port) |
| — (root) | `ShapeConstant` | Outputs a geometric shape literal (family-based: Cuboid + other shape families, each with their own relevant fields) |
| `math/` | `MathOperation` | Arithmetic over numeric types, operation chosen from a small node-local enum (Quat/Transform excluded — they don't support arithmetic) |
| `string/` | `StrContains` | Substring containment check |
| `string/` | `ToString` | Converts a value to its string representation |
| `image/` | `PreviewImage` | Inline preview of an image-typed input, tracked live via the persistent link graph |
| `image/blur/` | `BlurImage` | GPU compute box blur (fixed radius), shader bundled into the binary via `embedded_asset!` |
| `mesh/` | `PreviewMesh` | Offscreen-rendered inline preview of a mesh-typed input (fixed viewing angle, no orbit camera — v1 scope cut) |
| `filesystem/` | `PathExists` | Checks whether a filesystem path exists |
| `filesystem/` | `ReadTextFile` | Reads a text file's contents |
| `filesystem/` | `WriteFile` | Writes data to a file |
| `console/` | `LogValue` | Logs a value to the console/log output |
| `process/` | `Sleep` | Delays execution |
| `subgraph/` | `Subgraph`, `SubgraphInput`, `SubgraphOutput` | Nests another graph (stored in the same file) as a single node; `SubgraphInput`/`SubgraphOutput` declare the nested graph's boundary parameters |
| `variable/` | `VariableInput`, `VariableOutput` | Reads/writes the owning graph's own variables (per `design/app/Variables.md`, now per-graph rather than file-level) |
| `utility/` | `TextNote` | Freeform annotation/comment — not a functional node, a canvas note |
| — (root) | `ComputeShader` | Runs a user-supplied compute shader against an input image, producing a new image |
| — (root) | `ShaderProgram` **(new)** | Combines separate Shader-graph stage compiles (`vertex`/`fragment`/optional `compute` input ports, each a `Value::GraphRef`) into one usable compiled shader. See `design/shader/CompileShader.md` for its compile-time linking behavior. |

## Changes needed for the redesign

- **`LoadAsset` removed entirely** — now that an asset-typed port can hold `Value::Path` directly as its own literal (`design/system/SystemGraph.md`'s "asset ports accept multiple value sources"), a dedicated loader node has no remaining purpose distinct from just setting the port's literal. `ComputeShader`'s compute-shader input becomes an ordinary asset-typed port with the same `Value::Path`/link/`Value::GraphRef`/`Value::Blob` sourcing options as any other asset port, rather than routing through `LoadAsset`.
- **No node needed for `GraphRef`** — referencing a compiled Shader/Geometry graph (`Value::GraphRef`, per `design/graph/Value.md`) is a port's literal value, picked via an inline asset-picker-style control, not a graph node.

## v1 gap-fill (minimal, not a full redesign)

The inventory above was what the first implementation happened to be tested against, not a curated v1 set — a full curation pass is a dedicated future exercise, out of scope here. This pass only closes gaps the rest of this redesign already implies System needs:

| Category | Node | Purpose |
|---|---|---|
| `math/` | `Compare` | Equality/ordering comparison (`==`, `!=`, `<`, `<=`, `>`, `>=`) over numeric types, operation chosen the same family-selected way as `MathOperation`; outputs `Bool` |
| `math/` | `Cast` | Explicit conversion between compatible `Type`s (e.g. `Int` → `Float`, `Float` → `String`) — distinct from implicit port-negotiation casts, for when a user wants one on the graph explicitly |
| `utility/` | `Branch` | Selects one of two input values based on a `Bool`, System's closest equivalent to control flow without introducing a real execution-graph branch |

## Open questions (not yet decided)

- **Full v1 node-set curation** — explicitly deferred, see above; this pass only added the three gap-fill nodes.
