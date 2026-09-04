<p align="center">
  <img src="./branding/SandTableLogo.png" />
  <!-- These are expected to fail until the repository is made public -->
  <img src="https://img.shields.io/github/license/patrickisgreene/SandTable" alt="GitHub License" />
  <img src="https://img.shields.io/badge/dynamic/toml?url=https://raw.githubusercontent.com/patrickisgreene/SandTable/refs/heads/master/Cargo.toml&query=$.workspace.dependencies.bevy.version&label=bevy&logo=bevy" alt="Bevy Version" />
</p>

SandTable is a nodegraph application for building and running data processing pipelines, authoring shaders, and generating procedural geometry. Inspired by military sand tables used for planning and visualization, it provides a flexible, visual workspace for transforming data, images, textures, and meshes.

## Features

- **Node-based workflow** — Connect nodes to build graphs visually, with per-port type negotiation (a port can require an exact type, accept any of a set, or accept a whole category) and live link validation as you edit.

- **Three Graph Types** — every graph in a project belongs to one of these, and a graph of one type can reference another type's compiled output without a direct link between them.

  - **System Graph** — the general-purpose graph, runs on demand and can have side effects. Node library:

    | Category | Nodes |
    |---|---|
    | Logic & flow | `BooleanOperation`, `Not`, `Compare`, `Select`, `Branch`, `MergeFlow` |
    | Math | `Arithmetic`, `Absolute`, `Clamp`, `MinMax`, `Power`, `Round`, `Remap`, `Random` |
    | Vector & transform | compose/decompose, vector math, dot/cross, normalize, transform point/direction |
    | Conversion & string | `Cast`, `ParseNumber`, `ToString`, concat/format/search/replace/split/trim/case |
    | Collections & structured data | array construction/query/transforms, JSON and RON parse/query/serialize |
    | Path & filesystem | lexical path operations, metadata/list/read/write/create/copy/move/delete |
    | Image | solid/gradient/checker/noise generation, resize/crop/composite/blur/color/encode/save/preview |
    | Asset orchestration | `ShaderProgram`, `SaveMesh`, `PreviewMesh` |
    | Utility | `Log`, `Delay`, `CurrentTime`, `NewUuid`, `Hash`, `Assert`, `TextNote` |
    | Subgraph | `Subgraph`, `SubgraphInput`, `SubgraphOutput` |
    | Variable | `VariableInput`, `VariableOutput` |

  - **Shader Graph** — compiles to WESL; one graph targets exactly one stage (Vertex, Fragment, or Compute), mixing high-level shading nodes with first-class low-level constructs. Node library:

    | Category | Nodes |
    |---|---|
    | Stage inputs | `VertexPosition`, `VertexNormal`, `VertexUv`, `VertexColor`, `VertexTangent`, `Varying`, `ScreenUv`, `ThreadId`, `LocalThreadId`, `WorkgroupId`, `DispatchSize` |
    | Shared inputs | `Time`, `CameraPosition`, `ModelMatrix`, `ViewMatrix`, `ProjectionMatrix` |
    | Fixed outputs | `VertexOutput`, `FragmentOutput` (Compute has no single output — it writes via buffer/texture nodes instead) |
    | Buffer / texture I/O (Compute) | `BufferRead`, `BufferWrite`, `TextureRead`, `TextureWrite` |
    | Low-level / control flow | `If`, `Loop`, `RawWesl` (escape hatch) |
    | Math | `Add`, `Subtract`, `Multiply`, `Divide`, `Dot`, `Cross`, `Normalize`, `Length`, `Lerp`, `Clamp`, `Saturate`, `Min`, `Max`, `Abs`, `Pow`, `Sqrt`, `Sin`, `Cos`, `Fract`, `Floor`, `Ceil`, `Mod`, `OneMinus`, `Step`, `SmoothStep` |
    | Vector | `Split`, `Combine`, `Swizzle` |
    | Texture | `SampleTexture2d`, `TextureSize`, `NormalMap` |
    | Shading utility | `Fresnel`, `Remap`, `Noise` |
    | Color space | `GammaToLinear`, `LinearToGamma`, `RgbToHsv`, `HsvToRgb` |
    | Subgraph & Variables | `Subgraph`, `SubgraphInput`, `SubgraphOutput`, `VariableInput`, `VariableOutput` |

  - **Geometry Graph** — Blender-style procedural mesh generation; one graph produces exactly one mesh. Node library:

    | Category | Nodes |
    |---|---|
    | Primitive generators | `Cube`, `Sphere`, `Plane`, `Cylinder`, `Cone`, `Circle`, `Grid` |
    | Modifiers | `Extrude`, `Subdivide`, `Bevel`, `Solidify`, `Transform`, `Triangulate`, `FlipNormals`, `MergeByDistance` |
    | Combinators | `Boolean`, `JoinGeometry`, `Duplicate` |
    | Distribution | `ScatterPoints`, `InstanceOnPoints`, `PointsToVertices` |
    | Curve | `CurvePrimitive`, `CurveToMesh`, `ResampleCurve` |
    | Volume | `VolumeBox`/`VolumeSphere`, `MeshToVolume`, `VolumeToMesh`, `VolumeCombine`, `VolumeDisplace`, `SampleVolume`, `VolumeResolution` |
    | Attributes | `SetPosition`, `SetAttribute`, `SampleAttribute`, `DomainConvert`, `Normal`, `Index`, `RemoveAttribute` — full point/edge/face/corner attribute-domain model |
    | Fixed output | `MeshOutput` |
    | Subgraph & Variables | `Subgraph`, `SubgraphInput`, `SubgraphOutput`, `VariableInput`, `VariableOutput` |

- **Arbitrary-depth Subgraphs** — Nest any graph as a single node, at any depth, in any Graph Type, with cycle detection.

- **File-wide Variables** — One shared variable pool, readable and writable from every graph in the file regardless of its Graph Type.

- **Single-file projects with full revision history** — All graphs, themes, and preference profiles live in one `.snd` file, backed by a CRDT-based append-only operation log that supports multiple concurrent editors, per-target revision history, and compensating restore (undoing your own past edits without discarding anyone else's). Optional zstd compression trades cheap incremental saves for a smaller file.

- **Execution history** — Every run of a System graph is recorded — status, duration, per-node results, and any Shader/Geometry compiles it depended on.

- **Themes & Profiles** — Light/dark/follow-system theming with fully custom color themes, and switchable per-user Profiles (zoom/pan sensitivity, keybindings, theme selection) that can be saved, imported, and swapped per project or workflow.

- **Extensions** — Add nodes to an existing Graph Type, define an entirely new Graph Type, or bundle Theme/Profile presets. Ship as a compiled-in Rust crate, or load at runtime from a directory via a Cli or Wasm backend described by a RON manifest — no recompiling the app required.

- **CLI** — `sandtable open [FILE]` launches the editor; `sandtable run <FILE> --graph <GRAPH>` runs a graph headlessly for scripting and CI.

## Use Cases

- **Data Processing**
  Build reusable pipelines for cleaning, transforming, combining, and analyzing structured or unstructured data.

- **Image / Texture Processing**
  Create node graphs for image manipulation, texture generation, filtering, compositing, and format conversion.

- **Shader Authoring**
  Build Vertex, Fragment, and Compute shaders visually and combine them into a usable shader program, without hand-writing WESL.

- **Procedural Geometry**
  Generate and modify meshes with a Blender Geometry Nodes-style modifier stack — primitives, booleans, curves, volumes, and scatter/instancing.

## Roadmap

SandTable is being built from scratch against the design in [`design/`](./design/). This sequence follows [`design/Roadmap.md`](./design/Roadmap.md)'s dependency order — leaf crates first, then the crates that build on them — with each crate built directly in its final shape. The project has completed step 4.

1. **Workspace & crate layout**
   - [x] Set up the crate layout (`app`, `file`, `graph`, `exec`, `extension`, `widgets`, `controls`, `elements`, `editor`, `system`, plus reserved `shader`/`geometry` slots)
   - [x] Adopt the naming conventions used throughout from the start: `AppCommand`/`EditorCommand`, `GraphExecutionKind`/`NodeExecutionMode`, `GraphId`/`GraphNodeId`
   - [x] Bootstrap the root `sandtable` binary/lib (`SandTablePlugins`, `SandTablePlugin`, the `Loading` → `Running` state machine)

2. **`snd_file`**
   - [x] Unified append-only RON operation log, one log covering every domain — Graph/Themes/Profiles/Variables/Properties/Executions/LinkedFiles
   - [x] Trailing self-describing index + footer for O(1) single-target reads
   - [x] `Purge` (logical, retention-window) / `Vacuum` (manual physical reclaim)
   - [x] Optional zstd compression (whole-file blob)
   - [x] Client identity, corruption detection/recovery, file locking
   - [x] Wire the new format into `SndFileReader`/`SndFileWriter`/the Bevy asset loader so the app actually saves/loads through it

3. **`snd_graph` + `snd_graph_exec`**
   - [x] Generic `PortType<T>` / `GraphTypeSystem` trait mechanism, with object-safe erased descriptors for reflected nodes and the shared editor
   - [x] `RawValue` (`Vec<u8>` + Bevy reflect) value representation, plus `GraphRef`
   - [x] Node schema versioning & migration
   - [x] `snd_graph_exec`: `GraphExecutionKind::{Compile, Execute}` compiler/scheduler, with a versioned 256 MiB memory/persistent compile-artifact cache
   - [x] `ExtensionNode`/`PropertyBag` skeleton

4. **`snd_extension`**
   - [x] RON manifest parsing (`node_types`, optional `graph_type`)
   - [x] Cli backend (fresh process per call)
   - [x] Wasm backend (cached module, sandboxed)
   - [x] `sandtable_api_version` compatibility gate

5. **`snd_system`**
   - [x] Build the clean-slate System node library from `design/system/SystemNodes.md` (execution flow, data transformation, filesystem automation, image generation/processing, asset orchestration, subgraphs, and file-wide variables)
   - [x] Build the `snd_editor_widgets` → `snd_editor_controls` → `snd_editor_elements` UI tiers
   - [x] Finish the remaining System node library and `PanelRegistry` registration — the concrete `GraphTypeSystem` implementation and existing-node extraction are complete

6. **App-level features**
   - [x] Profiles (switchable settings bundles)
   - [x] Themes (`Manual`/`FollowSystem`, custom color themes)
   - [x] Variables (file-wide global pool)
   - [x] Revisions (per-target, session-selective compensating restore)
   - [x] Live validation (inline problem markers, Run-action gating)
   - [x] `UserInterface` panel regions (Top/Left/Bottom/Floating)

7. **Subgraph nesting, CLI `run`, Executions**
   - [x] Arbitrary-depth `Subgraph` nesting + same-type cycle detection
   - [x] `sandtable run` (graph-label metadata and editing, `--target`, `--direction`, `--sequential`, nested subgraphs)
   - [x] Parallel multi-target execution — CLI default and editor Run All dispatch independent target scopes concurrently, with disjoint runtime entities and one execution record per target
   - [x] Executions storage + `exec_panel`

8. **Extension-defined Graph Types + polish**
    - [x] Declarative UI panels for extension-defined Graph Types
    - [-] Full manifest schema (field-by-field)
    - [-] Hot-reload investigation - Implement mid session reload.
    - [-] Cli sandboxing hardening

9. **Optional Extensions**
    - [x] Geography — artifact and Graph Type foundations implemented; see the completion entry below
    - [x] AI Integration
    - [x] Graph Tools

10. **`snd_shader`**
   - [x] Type system (WESL-mirrored scalar/vector/matrix/texture/sampler/buffer types)
   - [x] `ShaderNodes` library (stage inputs, math/vector/texture, low-level control flow)
   - [x] `CompileShader`: per-stage WESL codegen + `ShaderProgram` cross-stage linking
     - [x] Add reflected per-node WESL emission and deterministic reachable-node compilation
     - [x] Add cacheable stage artifacts, `GraphRef` resolution, interface validation, resource bindings, and render/compute linking
     - [x] Give side-effecting `If` separate owned `then` and `else` Shader subgraphs
       - [x] Add the shared keyed owned-region contract and reflected registry access
       - [x] Allocate, persist, open, recursively delete, and deep-duplicate owned region graphs
       - [x] Preserve pure value-selecting `If` behavior and expose `Then`/`Else` editor entry points only in side-effecting mode
     - [x] Give `Loop` an owned body Shader subgraph with iteration-value inputs and outputs
     - [x] Recursively verify and inline structured-control-flow subgraphs during stage compilation
     - [x] Preserve ordinary Shader `Flow` ports for ordering compute writes outside structured regions
     - [x] Add compiler tests for nested branches, nested loops, invalid region interfaces, and generated WESL

11. **`snd_geometry`**
   - [x] Type system (Points/Curve/Volume/Mesh + attribute domains)
   - [x] `GeometryNodes` library (primitives, modifiers, combinators, distribution, volumes, attributes)
     - [x] Add the shared runtime geometry-value codec and category plugin foundation
     - [x] Add validated `Cube`, `UVSphere`, `Plane`, `Cylinder`, `Cone`, `Circle`, and `Grid` generators
     - [x] Add mesh modifiers, joins, duplication, distribution, and Points-to-Mesh workflows
     - [x] Add Curve primitives and resampling
     - [x] Add dense-SDF Volume primitives, combination, displacement, and sampling
     - [x] Add named attribute editing, sampling, removal, and explicit domain conversion
     - [x] Add `CurveToMesh` and Mesh/Volume conversion workflows
     - [x] Select and integrate `manifold-rust` before adding direct mesh `Boolean`
     - [x] Add the fixed `MeshOutput` node
     - [x] Add Geometry subgraph and Variable nodes
   - [x] `CompileGeometry` (direct computation, not codegen)
     - [x] Add `MeshOutput`, reachable verification, deterministic CPU evaluation, concrete Mesh artifacts, and revision-cache registration
     - [x] Add recursive Geometry subgraphs, Variables, extension nodes, and `GraphRef` dependency fingerprints
     - [x] Add asynchronous Background/GPU dispatch and GPU-to-host readback

12. **Geography extension completion**
   - [x] Add workspace-contained GeoJSON, Shapefile, and GeoTIFF importers
   - [x] Integrate bundled PROJ and GEOS for cross-platform CRS and topology operations
   - [x] Implement the vector, typed field-expression, topology, and raster node libraries
   - [x] Implement the Geography compiler and required `GeographyOutput` artifact node
   - [x] Register the five Geometry bridge nodes: `GeoPoints`, `GeoCurves`, `GeoPolygonsToMesh`, `RasterToTerrain`, and `GeoProperty`
   - [x] Add node-level verification, feature-specific diagnostics, and invalid-input reporting
   - [x] Add importer, operation, compiler-cache, bridge, and Windows/Linux packaging tests

13. **Infrastructure**
    - [x] cargo audit, clippy, configs

14. **Documentation**
    - [ ] Doc site (mdBook + GitHub Pages, driven off `design/`)

15. **Cleanup**
    - [ ] Verify there are no more old files or unused code laying around somewhere
    - [ ] Bug fixes

# Inspiration

- *[Blender](https://www.blender.org/)*
- *Unity's ShaderGraph*

# Contributing
TODO: Actually fill out this section.
