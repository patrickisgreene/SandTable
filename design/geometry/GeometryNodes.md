# Geometry Nodes

This library is being implemented in phases around the confirmed "high-level procedural
primitives, multiple internal geometry types, single Mesh output" model from
`design/geometry/GeometryGraph.md`. Direct mesh booleans use `manifold-rust`; the dense-SDF Volume
path remains the tolerant boolean-style workflow for meshes that do not meet its solid-input
contract.

## Runtime representation

CPU nodes exchange `GeometryValue`, a tagged RON envelope around `GeometryPoints`,
`GeometryCurve`, `GeometryVolume`, and `GeometryMesh`. A port's Geometry `Type` remains the static
contract; the envelope's variant provides a second check when a node decodes its input. Producers
must validate an artifact before returning it.

## Primitive generators

`Cube`, `Sphere`, `Plane`, `Cylinder`, `Cone`, `Circle`, `Grid` — each outputs a `Mesh`.

The first phase implements all seven as reflected, background CPU nodes. Their settings are node
properties, with these defaults:

| Node | Defaults and behavior |
|---|---|
| `Cube` | Unit full dimensions; six quad faces |
| `Sphere` | Unit-radius UV sphere; 32 segments and 16 rings |
| `Plane` | Unit X/Y quad centered at the origin |
| `Cylinder` | Radius 1, depth 2, 32 vertices; n-gon caps |
| `Cone` | Radius 1, depth 2, 32 vertices; n-gon base |
| `Circle` | Unit-radius filled n-gon with 32 vertices |
| `Grid` | Unit X/Y size and one cell; quad cells |

Dimensions must be finite and positive. Axial subdivisions are capped at 4,096, and Grid/Sphere
reject configurations above one million generated points. `Sphere` currently exposes UV topology;
an Ico family can be added later without changing its output contract. `Circle` is deliberately a
filled mesh because the current `GeometryMesh` topology does not represent loose edges.

## Modifiers (Mesh → Mesh)

| Node | Purpose |
|---|---|
| `Extrude` | Extrudes selected faces/edges along a direction |
| `Subdivide` | Subdivision surface refinement |
| `Bevel` | Bevels edges/corners |
| `Solidify` | Adds thickness to a surface |
| `Transform` | Translate/rotate/scale |
| `Triangulate` | Converts n-gon faces to triangles |
| `FlipNormals` | Reverses face winding/normals |
| `MergeByDistance` | Welds vertices within a distance threshold |

## Combinators

| Node | Purpose |
|---|---|
| `Boolean` | Robust Union/Difference/Intersect between closed manifold meshes, backed by the native-Rust `manifold-rust` port |
| `JoinGeometry` | Merges multiple geometry inputs into one |
| `Duplicate` | Repeats a geometry input N times (precursor to instancing) |

## Distribution (Mesh → Points, Points + Mesh → Mesh)

| Node | Purpose |
|---|---|
| `ScatterPoints` | Distributes points across a mesh's surface or volume (random / on-faces family) |
| `InstanceOnPoints` | Places a copy of a Mesh at every input Point |
| `PointsToVertices` | Converts a Points primitive to mesh vertices with no faces |

## Curve (internal type, per `design/geometry/GeometryGraph.md`)

| Node | Purpose |
|---|---|
| `CurvePrimitive` | Generates a Curve (Line/Circle/Bezier, family-selected) |
| `CurveToMesh` | Extrudes a profile Mesh along a Curve, producing a Mesh |
| `ResampleCurve` | Redistributes a Curve's control points evenly |

## Volume (internal type, per `design/geometry/GeometryGraph.md`)

Volumes are in scope from v1. First-draft node list, matching the shape of the existing Mesh/Curve sections:

| Node | Purpose |
|---|---|
| `VolumeBox` / `VolumeSphere` | Generates a primitive `Volume` (level-set representation) |
| `MeshToVolume` | Voxelizes a `Mesh` into a `Volume` (surface or solid, family-selected) |
| `VolumeToMesh` | Surface-extracts a `Volume` back into a `Mesh` (e.g. marching cubes) |
| `VolumeCombine` | Union/Difference/Intersect between two Volumes (operation family-selected) — the numerically robust way to do boolean-style combination, unlike `Boolean`'s direct mesh-boolean approach above |
| `VolumeDisplace` | Offsets a Volume's implicit surface by a scalar or noise field |
| `SampleVolume` | Reads a Volume's scalar field at an arbitrary point (e.g. for use as a density/displacement input elsewhere in the graph) |
| `VolumeResolution` | Sets/reads a Volume's voxel size — the parameter governing its fidelity vs. memory/compute cost |

## Attributes

Per `design/geometry/GeometryGraph.md`'s full Blender-style attribute-domain model:

| Node | Purpose |
|---|---|
| `SetPosition` | Offsets/overrides position on a geometry's `Point` domain |
| `SetAttribute` | Writes a named attribute (arbitrary scalar/vector) onto a geometry, targeting one domain (`Point`/`Edge`/`Face`/`Corner`, field-selected — only domains meaningful for the input geometry's primitive type are offered) |
| `SampleAttribute` | Reads a named attribute back out on a given domain; type is inferred from whatever was written, not declared by the caller |
| `DomainConvert` | Explicitly moves a named attribute's values from one domain to another (e.g. averaging `Corner` values down to `Point`, or broadcasting `Point` values up to `Face`) — the only way data crosses domains; no implicit coercion elsewhere |
| `Normal` | Outputs the current per-element normal in context (a `Point`- or `Corner`-domain fixed attribute) |
| `Index` | Outputs the current element's index/ID in context, for whichever domain the node is evaluated over |
| `RemoveAttribute` | Deletes a named attribute from a domain |

Attribute math (`Add`/`Multiply`/`Lerp`/etc. over scalar and vector attribute values) reuses the same node pattern as Shader's math nodes (`design/shader/ShaderNodes.md`), re-implemented against Geometry's own `Type` per Graph Type per `design/graph/Types.md`; a math node's output type and implicit domain follow its input attributes', per the type-inference rule above.

## Fixed output node

`MeshOutput` — the graph's single required output, per `design/geometry/GeometryGraph.md`'s "graph's final output is always fixed to exactly one Mesh."

## Subgraph & Variables (per `design/app/SubGraph.md`/`design/app/Variables.md`)

`Subgraph`, `SubgraphInput`, `SubgraphOutput` — nests another Geometry graph as a single node, re-implemented against Geometry's own `Type`, same structural role as System's (`design/system/SystemNodes.md`). `VariableInput`, `VariableOutput` — read/write the owning graph's own `Variables` component, same role as System's equivalents.

These five reflected nodes are registered by `GeometryNodesPlugin`. Subgraph cards cache an exact
Geometry-typed interface and boundary nodes declare one named value each. Variable nodes implement
the shared `VariableNodeSpec` contract, bind by stable `VariableId`, and use the file-wide shared
pool. Scalar Geometry variable types are registered with the shared variable editor; recursive
subgraph evaluation and compile-time variable side effects belong to CompileGeometry's second
phase below rather than the node-library milestone.

## Constant / literal

Per `design/shader/ShaderNodes.md`'s resolution, a standalone `Constant` node is unnecessary — every port already carries its own literal value (`design/graph/Types.md`). No `Constant` node proposed here either, for the same reason.

## Phased implementation boundary

- ~~Volume nodes~~ — **resolved**: Volumes are in v1 scope (`design/geometry/GeometryGraph.md`); see the new "Volume" section above for the first-draft node list.
- ~~Attribute system depth~~ — **resolved**: full per-domain (point/edge/face/corner) attribute model with type inference, per `design/geometry/GeometryGraph.md`; see the expanded "Attributes" section above.
- `CurveToMesh` follows the initial Curve and mesh-operation passes.
- Direct mesh `Boolean` uses `manifold-rust` for deterministic, cross-platform manifold output.
  Inputs must be closed and consistently oriented. Floating-point Point attributes are passed
  through the backend's interpolated vertex properties; unsupported attribute domains and value
  types are omitted. `VolumeCombine` remains the tolerant workflow for unsuitable input meshes.
