# CLI Arguments

Command-line arguments and how they operate. Restructured from today's flat single-command shape (`crates/app/src/cli.rs`'s `CliArgs`) into subcommands, to accommodate the new headless execution mode without overloading one flag set.

## Subcommands

### `sandtable open [FILE]`

Launches the GUI — today's only behavior, now named explicitly. `FILE` is optional, same as today (`Option<PathBuf>`). For backward-compatible ergonomics, a bare `sandtable [FILE]` with no subcommand keyword is still equivalent to `sandtable open [FILE]` — the default when no subcommand is given.

Reuses today's `workspace_dir()` logic unchanged: the Bevy asset root is `FILE`'s parent directory (resolved to absolute against `current_dir()`) if a file was given, or the current working directory otherwise.

### `sandtable run <FILE> --graph <GRAPH> [--target <NODE>] [--direction push|pull] [--sequential]`

**New.** Headless execution — runs a System graph's target and exits, no window opened. This is also `design/system/SystemExecution.md`'s answer to "trigger sources beyond the manual UI trigger": the CLI, specifying a graph by `--graph`, is the one other trigger source in scope. Per `design/system/SystemExecution.md`:

1. Opens `FILE`, locates the graph identified by `--graph` — accepted as either its `GraphId` (UUID) or its human-friendly label (see "Graph label" below), whichever the caller has on hand. If both happen to match different graphs (unlikely, but possible if a label collides with another graph's UUID string), the UUID form wins.
2. Runs the pre-flight verification pass. On failure, prints the collected failures to stderr and exits non-zero — no execution attempted.
3. On success, compiles (`--direction`, defaulting to `push`, maps to `TargetKind::Push`/`Pull`) and dispatches from `--target`. There is no single default target node — `--target` is optional, and omitting it runs every push/pull-targeted node in the graph. By default these run in parallel (today's `AsyncComputeTaskPool`-driven scheduling, unchanged); passing `--sequential` runs them one at a time instead, in an unspecified-but-deterministic order (topological where a dependency exists between two targets, otherwise declaration order) — useful for reproducible headless runs or when targets have external side effects that shouldn't interleave.
4. Writes an execution record (including any `GraphRef`-triggered Shader/Geometry compiles, per `design/system/SystemExecution.md`) and exits 0 on success.

#### Graph label (new requirement)

Resolving `--graph` by "human-friendly name" requires graphs to actually have one. No current design doc gives a `Graph` an optional label — `design/file/FileFormat.md`'s op log only keys a graph by its `GraphId`, and `design/shader/ShaderGraph.md`'s per-graph "stage" property is the only precedent for graph-level metadata beyond identity. The natural fix: a `label: Option<String>` field alongside that kind of per-graph metadata in the file format's `Graph` target data (`design/file/FileFormat.md`), settable from the UI (e.g. the breadcrumb or a graph-properties affordance, `design/app/UserInterface.md`) the same way a `Subgraph` node's own `name` is already settable via its title bar (`design/app/SubGraph.md`). Not required to be unique — `--graph`'s UUID form is always available as an unambiguous fallback.

Exit codes: `0` success, `1` on any error (verification failure, mid-run execution error, file-not-found) — see "Exact exit code scheme" below for why this stays a single non-zero code rather than a granular scheme.

## Global flags (apply to both subcommands)

Carried over from today's `CliArgs`, unchanged in behavior:

| Flag | Purpose |
|---|---|
| `-v` / `--verbose` (count) | Log level: 0 = Info (default), 1 = Debug, 2+ = Trace |
| `-l` / `--log-filter <FILTER>` | Appends to the default log filter |
| `-r` / `--remove-default-log-filter` | Drops Bevy's default log filter instead of appending to it |

New:

| Flag | Purpose |
|---|---|
| `--extensions-dir <PATH>` | Loads extensions from this directory **in addition to** the default platform user-data directory (`design/DirectoryStructure.md`) — doesn't replace it. Intended for developing/testing a loadable extension without installing it to the default location. |

## Open questions (not yet decided)

- ~~How `--graph` identifies a graph~~ — **resolved**, both forms accepted, see above (and the new "Graph label" requirement it introduces).
- ~~Default target node for `run`~~ — **resolved**: there is no default target node concept at all; omitting `--target` runs every push/pull-targeted node in the graph asynchronously.
- ~~Exact exit code scheme~~ — **resolved, no granular scheme**: `run` (headless mode) returns exit code `1` on any error — verification failure, mid-run execution error, file-not-found — no distinct codes per failure kind; the stderr output is what distinguishes them, not the exit code. `open` (GUI mode) never exits non-zero for a bad/missing `FILE` argument — it just continues into its normal `LoadState` cycle as if no file had been given at all (the same empty-workspace state a bare `sandtable` launch reaches), rather than treating a bad path as a hard startup error.

- ~~Clap mechanics for the bare-`FILE`-defaults-to-`open` behavior~~ — **resolved**: clap's default-subcommand mechanism (`#[command(subcommand)]` with a configured default) handles `sandtable file.snd` and `sandtable open file.snd` identically without custom positional-parsing logic — an ordinary use of an existing clap feature, not a novel mechanic.
