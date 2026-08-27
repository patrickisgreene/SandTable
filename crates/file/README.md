# File Format Architecture

The `.snd` file format is a custom CRDT-based storage format serialized with **bincode**. It supports concurrent multi-user editing with conflict detection and automatic merging.

## High-Level Structure

```mermaid
graph TD
    subgraph ".snd File"
        SndContents["SndContents"]
    end

    SndContents --> Graph["graph: GraphDatabase"]
    SndContents --> Profiles["profiles: ListMapDatabase"]
    SndContents --> Themes["themes: ListMapDatabase"]
    SndContents --> Executions["executions: ListMapDatabase"]
    SndContents --> Properties["properties: PropertiesDatabase"]
    SndContents --> Linked["linked_files: PropertiesDatabase"]

    Graph -.->|"node graphs with full revision history"| GDesc["BTreeMap<GraphId, Vec<GraphRevision>>"]
    Profiles -.->|"user config profiles"| PDesc["BTreeMap<ListMapId, Vec<ListMapRevision>>"]
    Themes -.->|"UI themes"| TDesc["BTreeMap<ListMapId, Vec<ListMapRevision>>"]
    Executions -.->|"execution history"| EDesc["BTreeMap<ListMapId, Vec<ListMapRevision>>"]
    Properties -.->|"flat key-value, no history"| PrDesc["BTreeMap<SmolStr, SndData>"]
    Linked -.->|"file references, no history"| LDesc["BTreeMap<usize, PathBuf>"]
```

## Three CRDT Database Types

```mermaid
graph LR
    subgraph "GraphDatabase"
        GD_Rev["GraphRevision"] --> GD_Ops["GraphEditOperations"]
        GD_Ops --> GD_Edit["GraphEdit (8 variants)"]
    end

    subgraph "ListMapDatabase"
        LM_Rev["ListMapRevision"] --> LM_Ops["ListMapEditOperations"]
        LM_Ops --> LM_Edit["ListMapEdit (4 variants)"]
    end

    subgraph "PropertiesDatabase"
        Pr_State["PropertiesState (current state only)"]
        Pr_State --> Pr_Ops["PropertiesEdit (2 variants)"]
    end

    style GD_Edit fill:#4a9
    style LM_Edit fill:#49a
    style Pr_Ops fill:#94a
```

| Database Type | Used For | Revision History | Key Structure |
|---|---|---|---|
| `GraphDatabase` | Node graphs | Yes (compactable) | `BTreeMap<GraphId, Vec<Revision>>` |
| `ListMapDatabase` | Themes, Profiles, Executions | Yes (compactable) | `BTreeMap<ListMapId, Vec<Revision>>` |
| `PropertiesDatabase` | Properties, Linked Files | No (current state only) | `BTreeMap<K, V>` |

## Graph Edit Operations

Each `GraphEdit` variant mutates the graph state:

```mermaid
graph TD
    AddNode["AddGraphNode(id, data)"]
    RemoveNode["RemoveGraphNode(id)"]
    LinkNodes["LinkGraphNode(from, to, tag)"]
    UnlinkNodes["UnlinkGraphNodes(from, to)"]
    UpdateAttr["UpdateAttribute(key, value)"]
    DeleteAttr["DeleteAttribute(key)"]
    UpdateMeta["UpdateNodeMeta(node, key, value)"]
    DeleteMeta["DeleteNodeMeta(node, key)"]

    AddNode --> NodeData["Node data = BTreeMap<SmolStr, SndData>"]
    UpdateMeta --> MetaData["Per-node metadata"]
    UpdateAttr --> GraphAttr["Graph-level attributes"]
```

## ListMap Edit Operations

Used by Themes, Profiles, and Executions:

```mermaid
graph TD
    Insert["Insert(map_key, entry_key, value)"]
    Remove["Remove(map_key, entry_key)"]
    UpdAttr["UpdateAttribute(key, value)"]
    DelAttr["DeleteAttribute(key)"]

    Insert --> TwoLevel["Two-level map: BTreeMap<K, BTreeMap<K2, V>>"]
```

## Revision History & Conflict Detection

```mermaid
sequenceDiagram
    participant Client
    participant Database

    Client->>Database: Submit edit with last-seen checksum
    Database->>Database: Check if checksum matches current
    alt Checksum matches (no drift)
        Database->>Database: Apply edit, create new Revision
        Database-->>Client: Success
    else Checksum mismatch (concurrent edits)
        Database->>Database: Run conflict detection on new revisions
        Database-->>Client: Conflict list
    end

    Note over Database: When revisions exceed max (64), old revisions<br/>are compacted via merge_into()
```

## SndData Value Type

The universal value type stored across all databases:

```rust
pub enum SndData {
    Uint(u32),
    Int(i32),
    Int64(i64),
    Uuid(Uuid),
    Bool(bool),
    String(String),
    Path(PathBuf),
    Float(f32),
    Double(f64),
}
```

## File I/O

```mermaid
sequenceDiagram
    participant App
    participant SndFileWriter
    participant LockFile as ".snd.lock"
    participant Disk as ".snd file"

    App->>SndFileWriter: write()
    SndFileWriter->>LockFile: acquire exclusive lock
    SndFileWriter->>Disk: read existing (if present)
    SndFileWriter->>SndFileWriter: bincode deserialize -> SndContents
    SndFileWriter->>SndFileWriter: apply CRDT edit
    SndFileWriter->>SndFileWriter: conflict check
    SndFileWriter->>SndFileWriter: bincode serialize -> bytes
    SndFileWriter->>Disk: atomic write (temp file + rename)
    SndFileWriter->>LockFile: release lock
```

## Bevy Asset Integration

```mermaid
graph LR
    subgraph "Before DefaultPlugins"
        Src["SndAssetSourcePlugin"] --> |"registers .snd source"| AssetSource
    end

    subgraph "After DefaultPlugins"
        Load["SndAssetLoaderPlugin"] --> |"registers loader"| AssetLoader
    end

    AssetSource --> |"lock-coordinated read"| SndReader
    SndReader --> |".snd files"| SndFileReader
    SndReader --> |"other files"| DefaultReader["Default Reader"]
    AssetLoader --> |"bincode decode"| SndContents
```
