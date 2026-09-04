# Geometry Graph

The Geometry Graph is a built-in extension Graph Type used to procedurally generate meshes, for use as a `Type::Asset(Mesh)` value (via a `GraphRef` value, per `design/graph/Value.md`) inside a System graph. Implemented in `extensions/geometry` (`snd_geometry`), depending on `snd_graph` (node/type definitions) + `snd_graph_exec` (to actually compile) + `snd_editor` and whichever UI-tier crates (`snd_editor_controls`/`snd_editor_elements`) its own UI needs directly — same architectural shape as `snd_system`/`snd_shader`.

The System graph's `GeometryGraph` bridge node owns the child Geometry graph and opens it through
the same navigation used by `Subgraph`. When reached during System execution it compiles the
child's `MeshOutput` and exposes the resulting mesh to the parent graph.

## Graph execution kind

Always `GraphExecutionKind::Compile` (per `design/NodeGraph.md`), matching Shader — a Geometry graph compiles as soon as it's ready, producing a static Mesh artifact other graphs reference as a value.

## One graph = one complete mesh

Unlike Shader (split per pipeline stage), a Geometry graph has no stage concept: a single graph instance runs an entire procedural generation — a modifier stack, in the style of Blender's Geometry Nodes — and produces exactly one Mesh as its output.

## Node paradigm: high-level procedural primitives

Same reasoning as Shader (`design/shader/ShaderGraph.md`) — System already covers low-level, general-purpose programming, so Geometry graph nodes stay high-level and procedural: primitive generators (Cube, Sphere, Plane, ...), modifiers (Extrude, Subdivide, Bevel, ...), combinators (Boolean, Merge), and distribution (Scatter, Instance-on-Points), rather than direct vertex/index-buffer manipulation. The full concrete node list is designed in `design/geometry/GeometryNodes.md`, not here.

## Type system: multiple geometry primitives internally, one fixed output

Confirmed distinct from the "meshes only" framing initially proposed: internally, a Geometry graph's ports **can** carry multiple geometry primitive types as intermediate values flowing between nodes — Points, Curves, Volumes, and Meshes, converted between each other by nodes (e.g. a Scatter node produces Points, an Instance-on-Points node consumes Points + a Mesh and produces a Mesh) — matching Blender Geometry Nodes' interconvertible-primitive model. **The graph's final output, however, is always fixed to exactly one Mesh** — there is no "graph output type" setting the way Shader has a per-graph stage setting; only the internal node graph gets to use the richer primitive set.

Geometry's concrete `Type` enum (implementing `GraphTypeSystem` from `design/graph/Types.md`) is its own **bespoke type set** — not a direct mirror of a single low-level primitive set the way Shader mirrors WESL. It includes both the geometry-domain types above (`Points`, `Curve`, `Volume`, `Mesh`) and a set of general-purpose basic types (scalars, vectors, booleans, strings — whatever a `SetAttribute`/math node needs to operate on), plus room for additional geometry-specific types beyond the four domain primitives as the node set grows (e.g. a dedicated curve-profile or instance-transform type). Basic types use `graph/Types.md`'s new hierarchical `Category` shape the same way any Graph Type's types do (e.g. `"Basic/Scalar"`, `"Basic/Vector"`, `"Geometry/Points"`, `"Geometry/Volume"`).

**Volumes are in scope from v1**, not deferred as a future `Type` variant — full first-class treatment alongside Points/Curve/Mesh, with real nodes (see `design/geometry/GeometryNodes.md`'s new "Volume" section) rather than just a reserved enum entry.

The implemented v1 basic set is `Bool`, `String`, the `I32`/`U32`/`I64`/`U64`/`F32`/`F64`
scalar families and their two-, three-, and four-component vectors, `Mat3F32`, `Mat4F32`, and
`Transform`, plus the special literal-only `GraphRef` used by compiled-artifact bridge nodes.
Numeric conversions preserve scalar/vector width and require an explicit conversion
node. The domain conversions exposed by the type registry likewise require nodes: `Points -> Mesh`,
`Curve -> Mesh`, `Mesh -> Volume`, and `Volume -> Mesh`.
Inline literals are enabled for bool, string, numeric scalars, and graph references, matching the
editor's compact literal controls; vectors, matrices, and transforms are constructed by nodes.

Geographic vector and raster data do not expand this type set directly. The compiled-in Geography
Graph Type preserves datasets and CRS metadata in its own `GeoDataset` artifact, then registers
Geometry-side nodes that resolve a Geography `GraphRef` and convert it to `Points`, `Curve`, or
`Mesh`. This keeps the fixed Mesh output contract intact; see
`design/geography/GeographyGraph.md`.

## Attribute model: full Blender-style domains

Arbitrary named data (beyond the fixed normal/UV/tangent/color channels) attaches to a geometry's elements via **per-domain attributes**, following Blender Geometry Nodes' model directly rather than a minimal ad-hoc scheme:

- **Domains** — an attribute is stored against one specific domain of a geometry, not the geometry as a whole: `Point` (per-vertex on a Mesh, per-point on a Points/Curve primitive), `Edge` (per-mesh-edge), `Face` (per-mesh-face), `Corner` (per-face-corner, i.e. per-vertex-per-adjacent-face — needed for data that isn't smooth across a vertex's faces, like hard-edged UVs). Which domains are even meaningful depends on the concrete primitive: a `Points` primitive only has a `Point` domain; a `Mesh` has all four.
- **Named, typed storage** — an attribute is identified by `(name, domain)` and holds one value per element of that domain, typed as one of the basic scalar/vector types above (not the domain-specific structural types — an attribute's *value* type and the *domain* it's attached to are independent axes).
- **Type inference/propagation** — a node that reads an attribute by name (e.g. `SampleAttribute`) doesn't require the caller to separately declare its type; the type is inferred from whatever the attribute actually holds where it was written (`SetAttribute`), and an attribute-math node's output type follows its input attributes' types the same way a generic math node's output follows its inputs today. A node that needs to move data between domains (e.g. averaging a `Corner`-domain attribute down to `Point`, or broadcasting a `Point` attribute up to `Face`) does so via explicit domain-conversion nodes rather than implicit coercion — mirroring Blender's own explicit "Domain" field on its attribute nodes.
- **Reserved/fixed attributes** — position, normal, UV, tangent, vertex color stay first-class fixed channels (as today), effectively pre-declared attributes on well-known domains (position/normal on `Point`, UV/tangent often on `Corner`) rather than a fundamentally different mechanism from user-defined named attributes — the same underlying per-domain storage serves both.

This is a substantially larger surface than the earlier minimal `SetAttribute`/`SampleAttribute` sketch in `design/geometry/GeometryNodes.md` (which predates this decision and needs expanding to match — see that document).

The persisted artifact model uses one attribute store keyed by `(name, domain)` for fixed and custom
channels. `position`, `normal`, `uv`, `tangent`, `color`, and `source_feature_id` are reserved names
with validated domains and value types. Mesh topology uses face offsets plus corner vertex indices,
so it preserves n-gons; Edge-domain ordering is the lexicographically sorted set of unique undirected
edges derived from those faces. Volumes use a dense x-major signed-distance grid with an origin,
positive voxel size, dimensions, and one finite `F32` sample per voxel. Volume samples are structural
data rather than Point/Edge/Face/Corner attributes.

## Open questions (not yet decided)

None remaining at the Graph-Type level — see `design/geometry/GeometryNodes.md` for the still-open node-list-level questions this attribute model and Volumes decision feed into (concrete Volume node list, full attribute-domain node set), and `design/geometry/CompileGeometry.md` for GPU-heavy-node support and compile-granularity decisions.

Direct mesh Boolean operations use the pure-Rust `manifold-rust` backend. The direct path requires
closed, consistently oriented manifold inputs; the dense-SDF Volume path remains available when a
tolerant or voxelized result is preferred.
