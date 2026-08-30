# Geometry Nodes

**First-draft proposal** — like `design/shader/ShaderNodes.md`, this is a starting point for you to prune/expand, not a settled list. Organized by category, inspired by Blender's Geometry Nodes given the confirmed "high-level procedural primitives, multiple internal geometry types, single Mesh output" model from `design/geometry/GeometryGraph.md`.

## Primitive generators

`Cube`, `Sphere` (UV or Ico, family-selected similar to System's `ShapeConstant`), `Plane`, `Cylinder`, `Cone`, `Circle`, `Grid` — each outputs a `Mesh`.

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
| `Boolean` | Union/Difference/Intersect between two meshes (operation family-selected) |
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

## Constant / literal

Per `design/shader/ShaderNodes.md`'s resolution, a standalone `Constant` node is unnecessary — every port already carries its own literal value (`design/graph/Types.md`). No `Constant` node proposed here either, for the same reason.

## Open questions (not yet decided)

- ~~Volume nodes~~ — **resolved**: Volumes are in v1 scope (`design/geometry/GeometryGraph.md`); see the new "Volume" section above for the first-draft node list.
- ~~Attribute system depth~~ — **resolved**: full per-domain (point/edge/face/corner) attribute model with type inference, per `design/geometry/GeometryGraph.md`; see the expanded "Attributes" section above.
- **Whether Boolean/CurveToMesh are v1-feasible** given implementation complexity (robust mesh boolean operations are notoriously hard to get right) vs. deferring them past v1 — still open, a product-priority call rather than a pure design one. `VolumeCombine` (new, above) offers a numerically robust alternative path to boolean-style combination that doesn't carry the same implementation risk, worth considering as a v1 substitute if direct mesh `Boolean` proves too costly to get right.
