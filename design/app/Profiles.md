# Profiles

Groups of user-configuration settings that can be toggled, saved, imported, and switched — per CLAUDE.md, "the source of truth for user configuration... identical to Themes just storing different data." Unlike several other app docs, this is primarily a **migration doc**: Profiles are already substantially implemented (`core/editor/src/interface/elements/profile_panel/`), and this redesign carries that forward with one storage-layer change.

## Storage

Today, Profiles live in a `ListMapDatabase` ("profiles" store), with bounded revision history (capped like Themes/Graph/Executions). Under `design/file/FileFormat.md`'s redesign, Profile edits become `domain: Profiles` operations in the single unified append-only log, keeping full fine-grained history up to the shared **retention-window `Purge` policy** used by Graph/Themes/Executions — not Properties' near-immediate purge-eligibility, since Profiles keep a real revision history (viewable via the panel's Revisions tab, same as today). `Snapshot`s may be taken opportunistically for read performance, but (per `design/app/Revisions.md`) never narrow what's actually restorable — only `Purge` does that.

## Data shape

A Profile is identified by a record id and holds a flat bag of key → `RawValue` settings (per `design/graph/Value.md`'s generic `Vec<u8>` + reflect runtime value representation, superseding today's `SndData`) — the same "flat map per record" shape `ListMapDatabase` already gives Profiles and Themes, distinct from Properties' single flat map per whole file (per CLAUDE.md's storage distinctions).

## Fixed setting list

Confirmed to **stay fixed/hardcoded for v1**, not extensible by Graph Type crates (unlike UI panels, which are extensible via `design/app/AppStructure.md`'s `PanelRegistry`). Carried over from today's `ProfileSetting` enum:

- `ZoomSensitivity`, `PanSensitivity` — numeric editor-canvas preferences.
- Theme selection, stored under `theme_mode`, `theme`, `light_theme`, and `dark_theme`: `ThemeMode: Manual | FollowSystem`, plus either `Theme: ThemeRef` (used when `Manual`) or `LightTheme`/`DarkTheme: ThemeRef` (used when `FollowSystem`, resolved against the primary window's reported OS preference). Missing settings remain compatible: mode defaults to Manual, the light slot to Feathers Light, and manual/dark to Feathers Dark.
- Keybindings — `binding.<action>`-prefixed flat keys in the same attributes bag. This naming scheme is kept as-is going forward: it's already in the current codebase, and nothing about it has caused problems in practice, so there's no reason to redesign it as part of this pass.

If a genuine need for per-Graph-Type preferences arises later, it needs its own home — not the shared Profile schema, per this decision.

## UI

The `profile_panel` has a dropdown to pick which loaded Profile is being viewed and a Settings/Revisions tab bar. Settings edits the fixed fields above, including a conditional theme section: Manual shows one Theme dropdown; Follow System shows Light Theme and Dark Theme dropdowns. Revisions is a read-only view of that Profile's CRDT edit history. A "new profile" action creates a fresh Profile record.

## Switching and loading

`WorkspaceActiveProfile` tracks which Profile is currently active. Profile settings are applied to the running app during the `Configure` stage of `LoadState` (`design/app/States.md`), after the file's data has been populated but before the UI is presented.

The panel deliberately separates the Profile being browsed from the active Profile. Selecting a
dropdown item only changes which bundle is inspected and edited; the adjacent **Activate** button
persists that record id in the file-wide `active_profile` property and applies the bundle. This
avoids changing the running theme, navigation, or keybindings merely by inspecting another
Profile. A new workspace begins with an active `Default` Profile.

Zoom and pan sensitivity are positive finite multipliers with a default of `1.0`. Invalid UI
edits are rejected, while missing or malformed stored values resolve to `1.0`. Changes to the
active Profile apply live; edits to an inactive Profile remain dormant until activation.

## Persistence

Unchanged pattern: edits to a Profile's settings are written back through `snd_file` via a writer glue layer (today's `ProfileWriter`).

## Extension-provided presets

Per `design/app/Extensions.md`, a loadable extension can bundle whole Profile presets as plain RON files matching this storage shape, imported directly — this supplies additional **preset values** for the existing fixed setting fields, not new setting fields. The fixed-list decision above means an extension can't introduce a setting the host doesn't already recognize.

## Identifier type

`WorkspaceActiveProfile` (and Profile record ids generally) are plain UUIDs — the resemblance to `GraphNodeId`-shaped ids in today's code was just an artifact of both happening to be UUID newtypes, not an intentional coupling to graph nodes. No relation to `design/graph/Value.md`/`design/app/SubGraph.md`'s `GraphId`/`GraphNodeId` split.

## Open questions (not yet decided)

- **Future path for per-Graph-Type preferences**, given extensibility was explicitly deferred — no alternative home has been designed.
