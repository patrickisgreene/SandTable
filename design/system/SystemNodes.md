# System Nodes

The clean-slate node library for the System Graph Type. System is SandTable's general-purpose data-processing, automation, and asset-orchestration graph. This is a product-facing v1 library, not an inventory of nodes from the pre-redesign editor.

Shader expressions belong in Shader graphs and procedural mesh construction belongs in Geometry graphs. Image generation and processing remain in System: there is no separate Image Graph Type, and image pipelines commonly combine file I/O, generated data, GPU processing, and saving or previewing results.

## Design rules

- **Port literals replace generic source nodes.** There is no `Constant`, `ShapeConstant`, or `LoadAsset`. An unlinked input can hold a reflected literal, including a path, blob, or `GraphRef` where its type permits one.
- **Prefer configurable families over one node per operation.** `Arithmetic`, `VectorMath`, `Compare`, and `ChangeCase` expose a small operation enum instead of multiplying nearly identical node types.
- **Side effects use explicit execution flow.** Filesystem writes, logging, delays, assertions, and similar actions have `Execution` ports. Data links still describe values; execution links describe which side effects run and in what order.
- **Pure nodes are demand-driven.** A pure node runs when a selected downstream execution path requires its value. An unselected branch does not evaluate its value dependencies.
- **Potentially blocking work uses `NodeExecutionMode::Background`.** GPU image transforms use `Gpu`; image generators emit CPU-backed pending assets with `Sync`; operations that need asset or variable resources use the scoped `MainThread` mode.
- **Variables are file-wide.** `VariableInput` and `VariableOutput` address the one shared variable pool for the entire `.snd` file, regardless of Graph Type or subgraph depth.
- **Destructive actions are explicit.** Deletion and overwriting are visible node operations with structured failures.

## Required System types

In addition to the existing scalar, vector, transform, path, and asset types, System needs:

| Type | Purpose |
|---|---|
| `Bytes` | Arbitrary binary data for file and image encoding workflows |
| `Duration` | Explicit time spans rather than unit-ambiguous numbers |
| `DateTime` | File metadata and clock values |
| `Execution` | Flow-only token used to order and gate side effects; it has no literal control |

Arrays use `PortType`'s existing array dimension rather than separate type variants. `Execution` only connects to `Execution` and never participates in ordinary conversions.

## Execution-flow semantics

Execution edges extend the scheduler without turning ordinary values into control tokens:

1. A run starts from the selected Push/Pull target as usual.
2. Reaching an execution input activates that node. Pure upstream nodes needed for its value inputs are evaluated on demand.
3. A node emits through its execution output only after it succeeds. Failure stops that path.
4. `Branch` activates exactly one output. Dependencies used only by the unselected output are not evaluated.
5. Side effects are ordered by chaining each node's `then` output into the next node's execution input.
6. `MergeFlow` continues after whichever incoming path activates it; it is not an all-input barrier.

The compiler and live validator must distinguish value dependencies from execution dependencies. Validation still reports structural problems across every possible path, while run-time input requirements are evaluated only for the selected path.

## Node library

Port notation uses `name: Type`; `exec` means `Execution`. Operation selections are node properties unless stated otherwise.

### Logic and flow

| Node | Inputs | Outputs | Mode | Purpose |
|---|---|---|---|---|
| `BooleanOperation` | `a`, `b: Bool` | `value: Bool` | Sync | And, Or, Xor, Nand, or Nor |
| `Not` | `value: Bool` | `value: Bool` | Sync | Boolean negation |
| `Compare` | `a`, `b: Numeric` | `value: Bool` | Sync | Equality and ordering after normal type negotiation |
| `Select` | `condition: Bool`, `if_true`, `if_false: T` | `value: T` | Sync | Selects a value without controlling side effects |
| `Branch` | `exec`, `condition: Bool` | `true`, `false: Execution` | Sync | Activates exactly one execution path |
| `MergeFlow` | one or more `exec_*` | `then: Execution` | Sync | Rejoins alternative paths |

### Math

| Node | Inputs | Outputs | Mode | Purpose |
|---|---|---|---|---|
| `Arithmetic` | `a`, `b: Numeric` | `value: Numeric` | Sync | Add, subtract, multiply, divide, or remainder |
| `Absolute` | `value: Numeric` | `value: Numeric` | Sync | Absolute value |
| `Clamp` | `value`, `min`, `max: Numeric` | `value: Numeric` | Sync | Inclusive clamp |
| `MinMax` | `a`, `b: Numeric` | `value: Numeric` | Sync | Minimum or maximum |
| `Power` | `base`, `exponent: Numeric` | `value: Numeric` | Sync | Exponentiation |
| `Round` | `value: Float` | `value: Float` | Sync | Floor, ceil, round, or truncate |
| `Remap` | value and source/destination ranges | `value: Float` | Sync | Linear range remapping with optional clamping |
| `Random` | `seed: U64`, `min`, `max: Numeric` | `value: Numeric` | Sync | Deterministic seeded random value |

### Vector and transform

| Node | Inputs | Outputs | Mode | Purpose |
|---|---|---|---|---|
| `ComposeVector` | scalar components | `value: Vector` | Sync | Builds a selected vector family |
| `DecomposeVector` | `value: Vector` | scalar components | Sync | Splits a vector |
| `VectorMath` | `a`, optional `b: Vector` | `value: Vector` | Sync | Component arithmetic, reflect, project, min, or max |
| `DotProduct` | `a`, `b: Vector` | `value: F32` | Sync | Dot product |
| `CrossProduct` | `a`, `b: Vec3F32` | `value: Vec3F32` | Sync | Three-dimensional cross product |
| `VectorLength` | `value: Vector` | `value: F32` | Sync | Vector magnitude |
| `Distance` | `a`, `b: Vector` | `value: F32` | Sync | Distance between vectors |
| `Normalize` | `value: Vector` | `value: Vector` | Sync | Unit-length vector with defined zero behavior |
| `ComposeTransform` | translation, rotation, scale | `value: Transform` | Sync | Builds a transform |
| `DecomposeTransform` | `value: Transform` | translation, rotation, scale | Sync | Splits a transform |
| `TransformPoint` | `transform`, `point` | `value: Vec3F32` | Sync | Applies translation, rotation, and scale |
| `TransformDirection` | `transform`, `direction` | `value: Vec3F32` | Sync | Applies rotation and scale only |

### Conversion and strings

| Node | Inputs | Outputs | Mode | Purpose |
|---|---|---|---|---|
| `Cast` | `value: T` | `value: U` | Sync | Explicit supported conversion, including user-approved risky casts |
| `ParseNumber` | `text: String` | `value: Numeric`, `valid: Bool` | Sync | Parses the configured numeric type |
| `ToString` | `value: Any` | `value: String` | Sync | Stable display conversion |
| `Concat` | `values: [String]`, separator | `value: String` | Sync | Joins strings |
| `Format` | template and named values | `value: String` | Sync | Replaces named placeholders |
| `Contains` | text and pattern | `value: Bool` | Sync | Substring search |
| `StartsWith` / `EndsWith` | text and pattern | `value: Bool` | Sync | Prefix or suffix test |
| `Replace` | text, pattern, replacement | `value: String` | Sync | Literal replacement |
| `Split` | text and separator | `values: [String]` | Sync | Splits a string |
| `Trim` | `text: String` | `value: String` | Sync | Trims start, end, or both |
| `ChangeCase` | `text: String` | `value: String` | Sync | Lower, upper, title, snake, or kebab case |
| `StringLength` | `text: String` | `value: U64` | Sync | Unicode scalar count, not byte length |

Regular expressions are deferred until pattern compilation caching and error presentation are designed.

### Collections

Collection nodes preserve the element type negotiated through their array ports.

| Node | Inputs | Outputs | Mode | Purpose |
|---|---|---|---|---|
| `MakeArray` | variadic `item_*: T` | `values: [T]` | Sync | Constructs an array |
| `ArrayLength` | `values: [T]` | `value: U64` | Sync | Element count |
| `ArrayGet` | values and index | `value: T`, `valid: Bool` | Sync | Bounds-checked lookup |
| `ArraySlice` | values, start, length | `values: [T]` | Sync | Bounds-clamped slice |
| `ArrayAppend` | values and value | `values: [T]` | Sync | Appends one element |
| `ArrayConcat` | `a`, `b: [T]` | `values: [T]` | Sync | Concatenates arrays |
| `ArrayContains` | values and value | `value: Bool` | Sync | Equality-based membership |
| `Sort` | `values: [Comparable]` | `values: [Comparable]` | Sync | Stable ascending or descending sort |
| `Reverse` | `values: [T]` | `values: [T]` | Sync | Reverses element order |

### Structured data

| Node | Inputs | Outputs | Mode | Purpose |
|---|---|---|---|---|
| `ParseJson` / `SerializeJson` | text/value and formatting options | `Json` / `String` | Sync | JSON conversion |
| `JsonGet` | value and JSON Pointer path | `value: Json`, `found: Bool` | Sync | Reads a path |
| `JsonSet` | value, path, replacement | `value: Json`, `changed: Bool` | Sync | Writes a path |
| `ParseRon` / `SerializeRon` | text/value and formatting options | `Ron` / `String` | Sync | Generic RON conversion |

### Paths and filesystem

Pure path manipulation is separate from filesystem access. Reads use background work; mutations also use execution flow.

| Node | Inputs | Outputs | Mode | Purpose |
|---|---|---|---|---|
| `JoinPath` | `parts: [Path]` | `path: Path` | Sync | Joins components |
| `ParentPath` | `path: Path` | `parent: Path`, `exists: Bool` | Sync | Lexical parent extraction |
| `FileName` | `path: Path` | `name: String`, `exists: Bool` | Sync | Final component extraction |
| `PathExtension` | `path: Path` | extension and existence | Sync | Extension extraction |
| `NormalizePath` | `path: Path` | `path: Path` | Sync | Lexical normalization without requiring existence |
| `PathExists` | `path: Path` | `exists: Bool` | Background | Filesystem existence check |
| `FileMetadata` | `path: Path` | size, timestamps, kind, existence | Background | Portable metadata |
| `ListDirectory` | path and options | `entries: [Path]` | Background | Optional recursion and filtering |
| `ReadText` / `ReadBytes` | `path: Path` | `String` / `Bytes` | Background | Reads file contents |
| `WriteText` / `WriteBytes` | `exec`, path, data, overwrite options | `then`, bytes written | Background | Writes file contents |
| `CreateDirectory` | `exec`, path, recursive | `then` | Background | Creates a directory |
| `CopyPath` / `MovePath` | `exec`, from, to, overwrite options | `then` | Background | Copies or moves a path |
| `DeletePath` | `exec`, path, recursive | `then` | Background | Explicit destructive deletion |

Arbitrary process execution, environment mutation, and HTTP requests are deferred beyond v1. They need dedicated security, cancellation, secret-handling, and reproducibility designs rather than thin operating-system wrappers.

### Image generation and processing

Generation nodes create images without source assets. Operations suited to parallel pixel work default to GPU.

| Node | Inputs | Outputs | Mode | Purpose |
|---|---|---|---|---|
| `SolidImage` | dimensions, color, format | `image: Image` | Sync | Solid-color image |
| `GradientImage` | dimensions, colors, direction, interpolation | `image: Image` | Sync | Linear or radial gradient |
| `CheckerImage` | dimensions, colors, cell size | `image: Image` | Sync | Checker pattern |
| `NoiseImage` | dimensions, seed, scale, octaves, kind | `image: Image` | Sync | Deterministic procedural noise |
| `ImageInfo` | `image: Image` | dimensions and format | MainThread | Image metadata |
| `ResizeImage` | image, dimensions, filter | `image: Image` | Gpu | Resampling |
| `CropImage` | image and rectangle | `image: Image` | Gpu | Bounded region extraction |
| `CompositeImage` | background, foreground, blend settings | `image: Image` | Gpu | Alpha/blend-mode compositing |
| `BlurImage` | image and radius | `image: Image` | Gpu | Configurable blur |
| `ColorAdjust` | image and color controls | `image: Image` | Gpu | Exposure, contrast, saturation, and tint |
| `EncodeImage` | image, format, quality | `bytes: Bytes` | MainThread | Encodes an image after ensuring CPU-readable pixels |
| `SaveImage` | `exec`, image, path, encoding options | `then`, bytes written | MainThread | Encodes and writes an image after ensuring CPU-readable pixels |
| `PreviewImage` | `image: Image` | none | Sync | 128 px editor-only inline preview retaining the last successful image |

Image decoding is handled by ordinary Path/Blob literal resolution on image ports. A future explicit decoder is only needed for pipelines treating encoded image bytes as data.

### Asset orchestration

The System-facing schemas are registered in this phase. `ShaderProgram` and `SaveMesh` report an
explicit execution error until the Shader and Geometry compile-artifact producers land in roadmap
steps 8 and 9; they never silently succeed without an artifact. `PreviewMesh` is editor-only.

| Node | Inputs | Outputs | Mode | Purpose |
|---|---|---|---|---|
| `ShaderProgram` | vertex, fragment, optional compute `GraphRef`s | `shader: Shader` | Background | Validates and links compiled Shader-stage artifacts |
| `SaveMesh` | `exec`, mesh, path, format, overwrite options | `then`, bytes written | Background | Exports a Geometry graph result |
| `PreviewMesh` | `mesh: Mesh` | none | Sync | 128 px editor-only preview rendered through an isolated 512 px target |

There is no `ComputeShader` node initially. Compute work is authored as a Compute Shader graph; a future general dispatch node must first define buffer/texture binding, dispatch size, readback, and synchronization.

### Utility, subgraphs, and variables

| Node | Inputs | Outputs | Mode | Purpose |
|---|---|---|---|---|
| `Log` | `exec`, value, level | `then` | Sync | Structured execution-record and console message |
| `Delay` | `exec`, `duration: Duration` | `then` | Background | Non-blocking delay |
| `CurrentTime` | none | `value: DateTime` | Sync | Captures evaluation time |
| `NewUuid` | optional seed | `value: Uuid` | Sync | Creates an identifier |
| `Hash` | value and algorithm | `bytes: Bytes` | Background | Stable content hash |
| `Assert` | `exec`, condition, message | `then` | Sync | Fails the active path when false |
| `Subgraph` | referenced graph interface | matching outputs | Scheduler-managed | Executes a same-Type nested graph |
| `SubgraphInput` / `SubgraphOutput` | boundary declaration and value | interface value/declaration | Sync | Declares nested-graph boundaries |
| `VariableInput` | selected file-wide variable | `value: T` | Sync | Reads the shared pool |
| `VariableOutput` | `exec`, value, selected variable | `then` | Sync | Writes the shared pool as a side effect |
| `TextNote` | none | none | None | Freeform canvas annotation |

## Removed pre-redesign concepts

| Former node | Replacement or reason |
|---|---|
| `Constant` | Compatible unlinked port literals |
| `ShapeConstant` | Geometry primitive generators referenced through `GraphRef` |
| `LoadAsset` | Path, Blob, link, or `GraphRef` asset-port resolution |
| `MathOperation` | `Arithmetic` and focused math/vector families |
| `StrContains` | `Contains` |
| `ReadTextFile` / `WriteFile` | Typed text/byte read and write nodes |
| `Sleep` | `Delay` with `Duration` |
| `LogValue` | Execution-flow-aware `Log` |
| `ComputeShader` | Compute Shader graphs; general dispatch deferred |

No old implementation is presumed reusable merely because its name has a successor. Each node is implemented against `RawValue`, generic port types, execution flow, live validation, and current asset sourcing.

## Implementation sequence

1. **Execution foundation** — add `Bytes`, `Duration`, `DateTime`, and `Execution`; teach compilation, validation, and scheduling about execution edges and lazy branches.
2. **Pure core** — logic, math, vector, transform, conversions, strings, and collections.
3. **Structured data and paths** — JSON/RON and lexical paths.
4. **Side effects** — `Log`, `Assert`, `Delay`, then filesystem reads and mutations.
5. **Image generation** — solid, gradient, checker, and noise plus reusable GPU plumbing.
6. **Image processing and output** — transformations, encode/save, and previews.
7. **Asset orchestration** — `ShaderProgram`, `SaveMesh`, and mesh preview.
8. **Composition** — subgraphs and file-wide variables on the finalized execution model.

## Deferred candidates

- regular expressions;
- process and shell execution;
- environment-variable mutation;
- HTTP/WebSocket clients and secret storage;
- archives and database clients;
- generic Compute Shader dispatch;
- advanced image convolution, morphology, and color management;
- collection map/filter/reduce until callable-subgraph semantics are designed.

## Open questions

None at the library-boundary level. Implementation may refine operation enum members, supported image encodings, and portable filesystem metadata without changing node ownership or categories.
