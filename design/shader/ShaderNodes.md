# Shader Nodes

**First-draft proposal** — unlike `design/system/SystemNodes.md` (a migration of existing code), nothing here exists yet. This is a starting point for you to prune, rename, or expand, not a settled list. Organized by category; all types are WESL primitives per `design/shader/ShaderGraph.md`.

## Stage-specific input nodes

Availability depends on the graph's selected stage (`design/shader/ShaderGraph.md`):

| Node | Stage | Output(s) |
|---|---|---|
| `VertexPosition` | Vertex | Object-space `Vec3` position of the current vertex |
| `VertexNormal` | Vertex | Object-space `Vec3` normal |
| `VertexUv` | Vertex | `Vec2` UV coordinate |
| `VertexColor` | Vertex | `Vec4` per-vertex color |
| `VertexTangent` | Vertex | `Vec4` tangent (w = bitangent sign) |
| `Varying` | Fragment | Reads one named value interpolated from the paired vertex graph's declared varyings (ties into `design/shader/ShaderGraph.md`'s open "passing varyings between stages" question) |
| `ScreenUv` | Fragment | Normalized fragment screen-space coordinate |
| `ThreadId` | Compute | `Vec3<U32>` global invocation id |
| `LocalThreadId` | Compute | `Vec3<U32>` invocation id within the current workgroup |
| `WorkgroupId` | Compute | `Vec3<U32>` id of the current workgroup |
| `DispatchSize` | Compute | `Vec3<U32>` total dispatch size (read-only info, set by whatever issues the dispatch) |

## Shared input nodes (any stage)

| Node | Output(s) |
|---|---|
| `Time` | `F32` elapsed/delta time |
| `CameraPosition` | `Vec3` world-space camera position |
| `ModelMatrix` / `ViewMatrix` / `ProjectionMatrix` | `Mat4x4` transform matrices |

## Fixed stage output nodes

| Node | Stage | Input(s) |
|---|---|---|
| `VertexOutput` | Vertex | `position: Vec4` (required) + any number of named varyings to pass to the fragment stage |
| `FragmentOutput` | Fragment | `color: Vec4` (v1: single output, no multiple-render-target support yet) |

Compute has no single fixed output node — unlike Vertex/Fragment (which return one value), a Compute stage's effect is entirely through side-effecting writes. Any number of `BufferWrite`/`TextureWrite` nodes (below) can appear in a Compute graph; the graph's reachable-node walk (`design/shader/CompileShader.md`) is a `TargetKind::Push` from every such write node rather than a `TargetKind::Pull` from one fixed output, mirroring how System already handles multiple push-targeted nodes.

## Buffer / texture I/O (Compute only)

| Node | Purpose |
|---|---|
| `BufferRead` | `Buffer` + `U32` index → value (typed per the buffer's declared element type) |
| `BufferWrite` | `Buffer` + `U32` index + value → side effect; one of Compute's output nodes |
| `TextureRead` | `Texture2d` (storage-bound) + `Vec2<U32>` coordinate → `Vec4` |
| `TextureWrite` | `Texture2d` (storage-bound) + `Vec2<U32>` coordinate + `Vec4` → side effect; one of Compute's output nodes |

## Low-level / control flow

First-class per `design/shader/ShaderGraph.md`'s dual-tier decision — usable in any stage, not confined to Compute:

| Node | Purpose |
|---|---|
| `If` | Branches a value (or, for Compute, a side-effecting sub-chain) on a `Bool` condition |
| `Loop` | Bounded iteration (fixed or `U32`-valued count) over a sub-chain, for patterns that don't reduce to a plain math expression |
| `RawWesl` | Escape hatch: a literal WESL expression string with named typed inputs substituted in and one typed output — for anything the curated node set doesn't (yet) cover directly |

These lower the ceiling that "no low-level WESL constructs" previously implied, but the curated high-level nodes above stay the default, expected way to build most shading logic — this tier exists for the cases (control flow, buffer/texture I/O, an uncommon WESL builtin) that a purely expression-oriented node can't express cleanly.

## Math

`Add`, `Subtract`, `Multiply`, `Divide`, `Dot`, `Cross`, `Normalize`, `Length`, `Lerp`, `Clamp`, `Saturate`, `Min`, `Max`, `Abs`, `Pow`, `Sqrt`, `Sin`, `Cos`, `Fract`, `Floor`, `Ceil`, `Mod`, `OneMinus`, `Step`, `SmoothStep` — mostly generic over WESL scalar/vector types the same way today's `MathOperation` is generic over its numeric types (`design/system/SystemNodes.md`), likely implemented the same "one node, operation picked from a field" way rather than one node per operation.

## Vector

`Split` (`Vec2/3/4` → its scalar components), `Combine` (scalar components → `Vec2/3/4`), `Swizzle` (arbitrary component reordering/duplication, e.g. `.xyz`/`.wzyx`).

## Texture

| Node | Purpose |
|---|---|
| `SampleTexture2d` | `Texture2d` + `Sampler` + `Vec2` UV → `Vec4` color |
| `TextureSize` | `Texture2d` → `Vec2` dimensions |
| `NormalMap` | Unpacks a tangent-space normal from a sampled `Vec4` (typically chained after `SampleTexture2d`) |

## Shading utility

| Node | Purpose |
|---|---|
| `Fresnel` | View-angle-dependent falloff term |
| `Remap` | Linearly remaps a value from one range to another |
| `Noise` | Procedural noise, family-selected (Perlin/Simplex/Voronoi) similar in spirit to `ShapeConstant`'s family pattern |

## Subgraph & Variables (per `design/app/SubGraph.md`/`design/app/Variables.md`)

`Subgraph`, `SubgraphInput`, `SubgraphOutput` — nests another Shader graph as a single node, re-implemented against Shader's own `Type`, same structural role as System's (`design/system/SystemNodes.md`). `VariableInput`, `VariableOutput` — read/write the owning graph's own `Variables` component, same role as System's equivalents.

## Color space

`GammaToLinear`, `LinearToGamma`, `RgbToHsv`, `HsvToRgb` — needed for real material work, not deferred.

## Open questions (not yet decided)

- ~~Compute stage nodes~~ — **resolved**: Compute is confirmed in v1 scope (`design/shader/ShaderGraph.md`); see the new "Buffer / texture I/O" and "Low-level / control flow" sections above for the concrete node list.
- ~~Do `Step`/`SmoothStep`/comparison-based "select" nodes cross the line into control flow?~~ — **resolved, no**: they're ordinary shading-math operations, not control flow. Low-level WESL constructs showing up as individual nodes here and there is acceptable; the boundary from `design/shader/ShaderGraph.md` is about not building a general-purpose low-level *programming* graph (if/loop/function-call), not about banning every WESL-shaped primitive.
- ~~Color-space nodes~~ — **resolved, needed**: added above under "Color space."
- ~~Whether `Constant`'s pattern should be factored into `snd_graph` as a reusable generic~~ — **moot**: `Constant` is removed entirely (see below) — every port already carries its own literal value (`design/graph/Types.md`'s literal-port mechanism), so a dedicated constant-output node has no remaining purpose.
