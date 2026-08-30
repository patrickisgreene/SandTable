# SandTable

A Desktop app for creating node graphs and executing them with a git like revision history for graphs, themes, settings profiles.

### Important Dependencies
- bevy 0.19.1

### Useful dependencies
- derive_more 2.1.1
- strum 0.28.0

## Documentation Files
- `/README.md` — Project README
- `/CLAUDE.md` — This file, used by the AI agent.
- `/design/` — The design documentation for the ongoing redesign. This is the authoritative source for architecture, file format, crate structure, node graph model, and per-Graph-Type (System/Shader/Geometry) design — not this file. Start at `design/WorkspaceStructure.md` (crate-level architecture) and `design/DirectoryStructure.md` (on-disk layout). `design/Roadmap.md` has the proposed implementation sequence and overall readiness assessment.

### Platforms
- Windows
- Linux

### Note on this file's scope

Earlier versions of this file inlined descriptions of the file format, storage domains, UI tiers, and theming directly here. Those are now specified in much greater depth in `design/`, and have already gone through multiple rounds of revision there (e.g. the file format moved from bincode-next to a single RON encoding; the file format moved from three parallel CRDT databases to one unified op log; Variables briefly moved to per-graph scoping before reverting back to file-wide). Keeping a second, shorter copy of that content here would just drift out of sync — treat `design/` as the single source of truth for "what the app is," and keep this file to development workflow and agent operating rules only.

# Development

### Configuration Details

- rustfmt - `/rustfmt.toml` (removed along with the rest of the pre-redesign code, per `design/Roadmap.md` step 1 — recreate when the workspace restructure lands)
- cargo deny - `/deny.toml` (same — recreate alongside `rustfmt.toml`)

#### RustFMT configuration
- Will live at `/rustfmt.toml` once recreated; not currently present.

### Remote
- For now a private git repo on github.com. Its origin is set.

### Development commands

#### Running / Testing
```bash
    cargo test                        # test main package
    cargo test -all                   # test all packages
    TODO: Add Commands Here
```

#### Checking / linting
```bash
    cargo check                  # Check alll crates
    cargo check -p $package      # Check a specific package
    cargo clippy                 # Lint all crates
    cargo clippy -p $package     # List a specific package
```

#### Fomatting / cleaning
```bash
    cargo fmt              # Format the whole workspace.
    cargo clear            # Clear the rust cache
```

#### Utilities
```bash
    cargo fix              # Automatically apply rustc error fixes.
    cargo tree             # List full dependency tree.
    cargo udeps            # List unused dependencies.
    cargo expand            # View macro expansion results.
    cargo deny check       # Lint your dependencies: licenses, bans, advisories, sources
    cargo audit             # Check Cargo.lock for security vulnerabilites & outdated crates.
```

### Research
- **NEVER GUESS OR SPECULATE ON INTENT**: Prefer to ask questions instead of guessing what the intent is, any time something strikes you as confusing, immediatlly ask clarifing questions.
- When given a task that requires design decisions. Consider our Design goals and if you think there is a better way please bring it up first. **Always ask about it if you think you know a better way to do something**
- Remember Since bevy is rapidly changing, **Always look at the correct version of bevy**. Many things have changed recently So if you need online information its important we always look at the correct version of bevy.
- **Always ask the user about design decisions**

### Code Style
- **Write Clean readable code**: Make code as clean and clear to understand as possible. keep consistent variable naming conventions and pick good object names.
- Use derive Macros when possible for common traits, and the strum crate can offer alot of functionallity as well
- When possible shorten code as much as possible by using for loops / iterators. For example when testing, instead of hardcoding a long list of asserts, iterate over the expected results and assert that way saving lines.
- When making changes always consider the **Documentation files** listed above and update the information in them if it has become stale or is no longer valid.
- Always document the intended use as well as any caveat's to its use. As well as default behavior. It is ok to link back to other docs when necessary. instead of repeated the same information.

### Writing Bevy Code
- When writing bevy code always follow examples shown in the bevy examples folder. Since were on the latest bevy version there are a lot of recently added helpers like the bsn! for spawning, etc.
- Use bevy's `Plugin` & `PluginGroup` to seperate code into smaller files / modules to improve readability. For example for Camera logic make a `CameraPlugin` and keep all systems related to the camera to that plugin. instead of in that plugins parent. The same goes for if you have 2 plugins that are intended to be primarily used together you can add a `PluginGroup` to represent them.

### Writing Documentation / Comments
- When writing documentation Be as clear as possible and dont repeat yourself.
- Include mermaid diagrams for compex archetectual explanations.
- Include rust code examples when documenting/commenting rust code.

### Verification / Testing
- Since cargo can take along time. allow me to perform the verification step. Simply summerize your work with anything i should know when testing.
- The IDE can handle running cargo check automatically on code change, and ill fix any simple errors that arise.
