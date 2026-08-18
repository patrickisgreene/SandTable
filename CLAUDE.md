# Design

A Desktop app for creating node graphs and executing them with a git like revision history for graphs, themes, settings profiles.

### Important Dependencies
- bevy 0.19.1

### Useful dependencies
- derive_more 2.1.1
- strum 0.28.0

## Documentation Files
- /README.md - Project README
- /CLAUDE.md - File used by the AI agent.

### Architecture Overview

### Platforms
- Windows
- Linux

### File Format

The file format is a custom CRDT storage format that uses bincode to store a rust structure containing an operations based CRDTS for storage of multiple types.
- Graph Storage - The Stores the actual node graph data, and the data for each nodes.
- Themes Storage - This stores themes that can be imported and exported.
- Profiles Storage - This stores Preferences Profile information.
- Properties Storage - This stores file wide settings, (Like readonly state).
- Executions Storage - Stores data related to prior executions.

##### Graph Storage
The graph storage section of the file should allow us to store the Actual node graph with all data
needed to run and execute the node. Stores Data used to regenerate an instance of a node using bevy's reflection infrastructure, as well as extra paramters for each graph to store information about that specific graph in the library.

##### Themes Storage
Stores the themes used to bevy_feathers UiTheme resource. Most likely willl be empty. But the goal is we can store a bunch of themes in one file then import them, like a sort of plugin infrastructure. Also contains a similar list of attributes. For storing data about the theme that is not part of the theme.
In practice we can load the colors into the bevy_feathers UiTheme resource and the other variables else where as needed.

##### Profiles Storage
This is the source of truth for user configuration, Sets the selected / input settings. Similar to themes can be imported and switched at the click of a button. It is identical to themes just storing different data.

##### Properties Storage
This stores global file wide settings. This one is **NOT** like the other map structures it stores a flat key => value map per file. instead of a key => value map **per string key**.

##### Executions Storage
This stores data about the last executions of the graph, It is identical to Themes just storing different data.

##### Linked Files
These references to other files. whose data should be included with this file. This is to allow some files to act as libraries. that contain useful nodes.

### File IO

To allow mulltiple users to use the same file at the same time without conflicts. A custom File Reader / Writer is needed to make the required file locks before reading/writing.

### Application

The application Is simply A Node graph editor and file explorer for our file format. Everything will be dont from the 'Editor'. As such the app has Two Basic States

- **Loading**: Perform the load process from the file and prepare the editor.
- **Running**: The actual application state. 

### User Interface

We are going to use the new bevy feathers library to create the user interface. As three seperate parts.

1. **Widgets**: These are reusable base objects (frame, labels)
2. **controls**: These are the custom user input controls, for our specific use cases. (node port type input, text, checkbox).
3. **Elements**: These are the User interface objects (FileBrowser, Node, MenuBar, etc.).

### Theming
Most important is we want a modern looking desktop application with a dark color scheme.

For now lets try to stick to the default bevy theme that is generated within the bevy_feathers library's create_dark_theme function. In the future we are going to Create a custom Purple based default theme. And keeping as close to the default for now will make that process as easy as possible.

# Deveopment

### Configuration Details

- rustfmt - /rustfmt.toml
- cargo deny - /deny.toml

#### RustFMT configuration
- Located here /rustfmt.toml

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
    cargo expand           # View macro expansion results.
    cargo deny check       # Lint your dependencies: licenses, bans, advisories, sources
    cargo audit            # Check Cargo.lock for security vulnerabilites & outdated crates.   
  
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