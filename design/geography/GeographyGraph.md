# Geography Graph

The Geography Graph is a compiled-in Graph Type for importing and transforming geographic vector
and raster data. It is implemented by a new `extensions/geography` (`snd_geography`) crate and produces
one reusable geographic dataset artifact. It is separate from the Geometry Graph: geographic data
needs to retain coordinate-reference-system (CRS), feature-table, and raster-grid semantics that a
Mesh cannot represent.

`snd_geography` owns its reflected data types, type system, node library, and compile integration. It
depends on `snd_graph` and `snd_exec` in the same direction as the other Graph Type crates. It also
depends on `snd_geometry` to register the Geometry-side bridge nodes described below; neither
`snd_geometry` nor the generic graph/editor crates depend back on Geography. The root `sandtable`
crate opts into the feature by registering `snd_geography` during bootstrap.

This must be compiled-in rather than implemented solely as a loadable Cli/Wasm extension. Per
`design/graph/Value.md` and `design/app/Extensions.md`, only compiled Rust can register the new
`Reflect` value representations required for datasets, features, CRS definitions, schemas, and
rasters.

```mermaid
flowchart LR
    files["SHP / GeoJSON / GeoTIFF"] --> geography["Geography graph"]
    geography --> artifact["GeoDataset artifact"]
    artifact -->|GraphRef| geometry["Geometry bridge node"]
    geometry --> primitives["Points / Curve / Mesh"]
    artifact -->|GraphRef| system["Future System consumers"]
```

## Execution and output contract

A Geography graph is always `GraphExecutionKind::Compile`. Like Geometry, it has no trigger and is
evaluated by a pull from one required output node. `GeographyOutput` accepts one `GeoDataset`; every
graph therefore compiles to exactly one artifact. A `GeoDataset` is a tagged value containing either
one vector feature collection or one raster layer. A heterogeneous collection of multiple layers is
not a v1 artifact.

Compilation uses `snd_exec`'s ordinary verification, topological ordering, node dispatch, and
artifact cache. Nodes are side-effect-free. Exporting a dataset is not part of the v1 Geography
graph because writing files is an Execute-kind side effect and belongs in a future System node.

All node results are materialized in memory. V1 targets ordinary local desktop datasets rather than
out-of-core or tiled processing. Allocation or artifact-size failures are reported explicitly; a
node must not silently truncate a dataset. The shared compiled-artifact cache may evict a large
artifact under its normal size-based policy.

### External-file cache dependencies

The graph revision alone is insufficient as an artifact-cache key because import nodes read
workspace files. The effective key combines the graph version/checksum with a deterministic content
fingerprint for every reachable source file. `ReadShapefile` fingerprints the selected `.shp` and
all sidecars it consumes (`.shx`, `.dbf`, and optional `.prj`/`.cpg`); GeoJSON and GeoTIFF readers
fingerprint their selected file. Changing, adding, or removing a consumed sidecar invalidates the
artifact automatically. Paths are resolved relative to the active workspace and cannot escape the
workspace through lexical or canonical traversal.

## Data model and type system

Geography defines its own concrete `Type` enum under `GraphTypeSystem`, following
`design/graph/Types.md`. Its categories cover:

- **Dataset** — `GeoDataset`, `VectorDataset`, and `RasterLayer`. Vector and raster remain distinct
  on transformation-node ports and convert losslessly to `GeoDataset` only at the output boundary.
- **Vector** — feature, geometry, coordinate sequence, and feature selection values. Geometry
  supports Point, MultiPoint, LineString, MultiLineString, Polygon, MultiPolygon, and
  GeometryCollection. A dataset may mix these families.
- **Raster** — band selection, grid metadata, nodata definition, and resampling method values.
- **Metadata** — `Crs`, bounds/extent, and vector schema.
- **Basic and field values** — nullable booleans, integers, floats, strings, dates, JSON values, and
  contextual typed fields used by filtering and property derivation.

All persistent/runtime values use `RawValue` and registered Bevy reflection as specified by
`design/graph/Value.md`; Geography does not introduce a second serialization mechanism.

### Vector coordinates

Coordinates are XY with optional Z. Nodes always expose traditional GIS order—x/easting/longitude,
then y/northing/latitude—even when a CRS authority definition declares a different formal axis
order. Compatible operations preserve Z. Planar topology may interpolate or discard Z where a
well-defined three-dimensional result does not exist, and the affected node documents that behavior.
Linear-reference M values are outside v1.

Mixed and collection geometry is preserved on import. `ExtractGeometry` explicitly selects and
normalizes a homogeneous point, line, or polygon family before conversion to Geometry primitives.

### CRS

Every dataset carries either a known `Crs` or an explicit `Unknown` state. A CRS literal accepts an
EPSG authority code or WKT. Readers preserve source metadata; they do not guess WGS84 when metadata
is absent. `AssignCrs` sets or corrects metadata without moving coordinates, while `Reproject`
transforms vector coordinates or a raster grid into a requested CRS.

Reprojection supports any CRS definition understood by the selected projection backend, rather than
a curated list. Operations whose distances or tolerances use linear units—most notably `Buffer`—
reject geographic latitude/longitude inputs and require an explicit prior reprojection to a
projected CRS. They never auto-select a projection or silently treat degrees as metres.

The compiled backend uses `proj` with `bundled_proj` and network-grid downloads disabled. Released
applications therefore do not discover or load an arbitrary system PROJ at runtime. Building still
requires the SQLite3 and libtiff development dependencies required by PROJ's source build. The
adapter normalizes transforms to traditional GIS XY order, applies them atomically, and retains Z.

### Feature properties

A vector dataset presents one typed, nullable column schema. Supported scalar columns are boolean,
integer, float, string, and date. GeoJSON arrays and objects are retained in a serializable JSON-value
column rather than stringified or rejected. Shapefile DBF metadata is converted to the closest
lossless member of this set.

Field nodes provide the expression model. `Property` and geometry-derived field nodes produce
contextual values; typed comparison, boolean, conditional, numeric, and string nodes compose them.
`FilterFeatures` consumes a boolean field, and `SetProperty` consumes a typed field. This avoids an
embedded SQL/expression language and avoids a separate fixed node for every predicate.

Nodes combining vector datasets require matching CRS. Columns unify by name and type, and a column
missing from one input becomes nullable. Conflicting same-name types fail verification/execution
until the user applies `CastProperty` or `RenameProperty`; nodes do not reproject or coerce implicitly.

Each output feature has an ID stable for the lifetime of that compiled artifact. Geometry conversion
stores this scalar ID on the natural target domain. Feature properties remain authoritative in the
`GeoDataset`; they are not copied into Geometry's scalar/vector attribute storage.

### Raster layers

A raster layer retains its CRS, affine grid transform, extent, width and height, ordered bands,
per-band numeric data type, and nodata definition. V1 supports GeoTIFF input and fully materialized
rasters. It does not provide raster algebra, reclassification, vector/raster overlay, or other
analysis-heavy operations.

Raster resampling explicitly selects nearest, bilinear, cubic, average, mode, minimum, or maximum.
Nearest is the default because it does not invent new categorical values. Each method applies only
to compatible band types and treats nodata as absent rather than as a numeric sample.

## V1 node library

The names below are the v1 product-facing inventory. Families such as `Overlay` and the field math
nodes use a node property to choose an operation, following the family-selected pattern in
`design/geometry/GeometryNodes.md`.

### Core and import

| Node | Purpose |
|---|---|
| `GeographyOutput` | Required single output; accepts vector or raster as a `GeoDataset` |
| `ReadShapefile` | Reads `.shp` geometry, required sidecars, DBF properties, encoding, and optional CRS |
| `ReadGeoJSON` | Reads a GeoJSON feature collection while preserving mixed geometry and nested properties |
| `ReadGeoTIFF` | Reads a georeferenced single- or multiband TIFF with grid, CRS, band types, and nodata |

Import paths use the existing workspace-relative Path literal/control pattern. Readers return an
atomic error for missing required files, malformed content, unsupported encodings/data types, or
inconsistent sidecars.

The compiled-in implementation uses the pure-Rust `geojson`, `shapefile` (with `encoding_rs`), and
`geotiff-reader` crates. The compile context supplies the directory containing the active `.snd`
file; readers canonicalize both it and the selected source before I/O, so absolute paths, `..`
traversal, and symlink escapes cannot leave the workspace. Shapefile dependency discovery requires
SHP/SHX/DBF and includes optional PRJ/CPG files when present. Import nodes run as Background work.

### Metadata and CRS

| Node | Purpose |
|---|---|
| `Bounds` | Returns the dataset extent |
| `Crs` | Returns the known CRS or `Unknown` |
| `Schema` | Returns vector column metadata or raster band/grid metadata |
| `AssignCrs` | Assigns/replaces CRS metadata without transforming coordinates or cells |
| `Reproject` | Reprojects either vector geometry or a raster grid into a target CRS |

### Vector construction and editing

| Node | Purpose |
|---|---|
| `Point` / `LineString` / `Polygon` | Constructs geometry from coordinates; polygon inputs include exterior and hole rings |
| `Feature` | Combines geometry with a typed property row |
| `CollectFeatures` | Builds one vector dataset from features, schema, and CRS |
| `AddFeatures` | Appends compatible features to a dataset |
| `DeleteFeatures` | Removes a field-selected set of features |
| `ReplaceGeometry` | Replaces geometry for a selected feature set |
| `EditCoordinates` | Applies explicit insert/remove/replace edits to a geometry's coordinate sequence |
| `ExplodeMultipart` | Produces one feature per component while retaining properties |
| `ExtractGeometry` | Filters/converts mixed input to a homogeneous point, line, or polygon dataset |

These are immutable graph transformations: every node returns a new value. V1 has no interactive map
canvas, feature-selection tool, or vertex handles.

### Fields and properties

| Node | Purpose |
|---|---|
| `Property` | Reads a named typed column in the current feature context |
| `GeometryType` | Produces the current feature's geometry-family field |
| `SelectProperties` | Retains an ordered subset of columns |
| `RenameProperty` / `RemoveProperty` | Renames or removes a column |
| `CastProperty` | Explicitly converts a column with atomic failure on an invalid value |
| `SetProperty` | Adds or replaces a column from a typed field expression |
| `FilterFeatures` | Retains features for which a boolean field evaluates true |

The library also includes typed comparison, boolean, conditional, basic numeric, and basic string
field nodes. Field type and nullability propagate through links; unsupported type/operator pairs are
rejected during normal graph validation. Null handling is explicit in the field operation rather than
silently treating null as zero, false, or an empty string.

### Vector processing

| Node | Purpose |
|---|---|
| `MergeDatasets` | Concatenates compatible vector datasets under the explicit CRS/schema rules above |
| `Clip` | Clips features to polygonal geometry |
| `Buffer` | Creates planar buffers in the projected CRS's linear units |
| `Simplify` | Simplifies geometry using an explicit tolerance |
| `MakeValid` | Explicitly repairs invalid polygonal geometry |
| `Dissolve` | Merges polygonal features by selected grouping properties |
| `Overlay` | Union, intersection, or difference between polygonal datasets |
| `SpatialJoin` | Joins feature properties using an explicitly selected spatial predicate |

Topology nodes do not repair inputs automatically. Invalid geometry, ambiguous property collisions,
or an operation failure aborts the node and reports every identifiable feature-level error. No
partial dataset is emitted. Users repair, rename, cast, or filter explicitly and retry.

Topology uses the `geos` crate's statically bundled GEOS build. Backend objects remain private to
`snd_geography`; reflected and cached artifacts contain only Geography-owned values. All operations
except explicit `MakeValid` validate inputs before entering GEOS. GEOS results are planar and omit
Z, matching the dimensionality caveat above. Building requires CMake and a supported C++ compiler.

### Raster processing

| Node | Purpose |
|---|---|
| `SelectBands` | Selects and reorders bands |
| `CropRaster` | Crops to an extent in the raster CRS |
| `ResampleRaster` | Changes grid resolution/dimensions using an explicit resampling method |
| `Reproject` | Shared vector/raster node; creates a target grid for raster input |
| `SetNoData` | Sets, replaces, or clears nodata metadata and matching cells explicitly |

`Bounds`, `Crs`, and `Schema` provide raster metadata inspection; separate duplicate raster-info
nodes are unnecessary.

## Geometry integration

Graph links never cross Graph Types. Instead, the following nodes are registered into the Geometry
node library by `snd_geography`. Each has a `GraphRef` literal selecting a compiled Geography graph,
resolves its `GeoDataset` through the standard mechanism in `design/graph/Value.md`, and fails
verification when the referenced artifact has the wrong dataset kind or geometry family.

`snd_exec` resolves reachable compile-to-compile `GraphRef` dependencies before launching the
consumer compiler, detects dependency cycles, and supplies the resulting artifacts through
`CompileContext`. This keeps `snd_geometry` independent of `snd_geography`; the bridge nodes and
their conversions remain owned and registered by `snd_geography`.

| Geometry node | Output and behavior |
|---|---|
| `GeoPoints` | Converts a homogeneous point dataset to Geometry `Points` |
| `GeoCurves` | Converts a homogeneous line dataset to Geometry `Curve` values |
| `GeoPolygonsToMesh` | Triangulates polygon exteriors and holes into a Geometry `Mesh` |
| `RasterToTerrain` | Converts one selected band into a regular-grid Mesh |
| `GeoProperty` | Resolves a named typed property using the converted element's source-feature ID |

Point IDs use the Point domain, curve IDs use the Curve point domain, and polygon IDs are repeated on
each generated Face. `GeoProperty` follows the same inferred typed-field behavior as Geometry's
`SampleAttribute`, but reads from the referenced Geography artifact. It does not introduce a property
bag attribute into Geometry.

Because Geometry attributes are non-nullable, `GeoProperty` maps a missing or null source value to
the selected type's default (`false`, numeric zero, or an empty string). A present value of an
incompatible concrete type fails the node atomically rather than coercing it.

`RasterToTerrain` uses one vertex for every selected raster cell/sample, an explicit elevation band,
and an explicit vertical scale. XY positions follow the raster grid in its CRS. Nodata cells produce
holes rather than zero-height vertices. Users place `ResampleRaster` before conversion to control
mesh density; adaptive triangulation is outside v1.

## Explicit v1 exclusions

- Vector, GeoJSON, Shapefile, or raster export
- Key-based table joins and group/aggregate property operations
- Raster algebra, masks, reclassification, and vector/raster analysis
- Geodesic buffer/distance/topology and automatic local projection
- M coordinates
- Interactive map preview or editing UI
- Lazy, streamed, tiled, or disk-backed intermediate datasets
- Multiple heterogeneous layers in one compiled artifact

## Validation and acceptance cases

- Round-trip reflected Geography values through `RawValue` without losing CRS, schema, nested JSON,
  optional Z, raster band types, or nodata.
- Import valid and malformed Shapefile sidecar sets, mixed-geometry GeoJSON, and multiband GeoTIFF.
- Prove that changing any consumed source or sidecar fingerprint invalidates the cached artifact.
- Preserve `Unknown` CRS and reject reprojection/metric operations until `AssignCrs` is present.
- Reproject vectors and rasters from EPSG and WKT definitions while exposing traditional XY order.
- Exercise schema union, nullable missing columns, and explicit failures for incompatible collisions.
- Verify atomic, feature-addressed failures for invalid topology and unsuccessful casts/edits.
- Exercise multipart geometry, polygon holes, `MakeValid`, dissolve, all overlay modes, and spatial
  predicates without implicit repair or CRS conversion.
- Exercise every raster resampling mode, including nodata behavior and incompatible band-type errors.

- Convert point, line, polygon, and elevation artifacts through `GraphRef`; verify feature-ID property
  lookup and terrain holes.

Node configuration participates in the shared live and preflight graph verifier through the
reflected `NodeVerify` contract. Configuration errors are attached to their node (and port when
applicable) before compilation begins. Data-dependent errors remain execution-time checks:
operations collect independently detectable failures into structured diagnostics whose generic
subject is `feature <FeatureId>`. Any such diagnostic fails the node atomically, so neither a
partially edited Geography dataset nor a partial Geometry bridge artifact is published.

Geography regression coverage exercises importer rejection and source fingerprints, every overlay
and raster-resampling mode, bridge provenance/nodata/default behavior, and compile-cache dependency
identity. The `Geography platforms` CI workflow runs those tests and produces release binaries on
both Ubuntu and Windows, including the native PROJ/GEOS prerequisites used by packaged builds.

## Open questions

None at the requirements level. Exact third-party projection, topology, Shapefile, GeoJSON, and
GeoTIFF libraries are implementation-time dependency selections and must be checked against the
workspace's supported Rust toolchain and platforms before coding.
