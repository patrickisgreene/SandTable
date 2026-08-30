# Themes

UI theme colors and the infrastructure that changes/saves them, per CLAUDE.md: "Stores the themes used to bevy_feathers UiTheme resource... a sort of plugin infrastructure" for importing bundles of themes. Like `design/app/Profiles.md`, this is substantially already implemented (`crates/editor/src/interface/elements/theme_panel/`, `crates/app/src/core/themes/`) — primarily a migration document, grounded in the real current code rather than invented.

Note: several current doc comments in the codebase reference a `THEMES.md` design document (e.g. "Theme identity / data model," "Save-to-file switch scope") that doesn't actually exist anywhere in this repo or its git history. The behavior those comments describe is documented below from the code itself, not from that missing file — worth being aware the referenced doc may have been lost at some point.

## Theme identity: `ThemeRef`

Two kinds of theme, both selectable from the same dropdown:

- **`Builtin(BuiltinTheme)`** — a fixed Rust-side list (`FeathersDark`, `FeathersLight`, `EverforestDark`, `EverforestLight`), each dispatching straight to a `create_*_theme()` function. No `file.themes` record at all — identified by a stable string id (e.g. `"everforest_dark"`), persisted as part of the `ThemeRef::Builtin` encoding wherever a theme selection is stored. Renaming a `BuiltinTheme` variant must never change its `id()`.
- **`Custom(RecordId)`** — a user-created or imported theme, stored as a real record in the Themes storage, with per-color-token rows editable via a composite color picker (hue/saturation plane + lightness/alpha sliders + swatch preview, hand-assembled from `bevy_feathers`' low-level color primitives since it ships no composite picker widget itself).

## Storage

Today lives in a `ListMapDatabase` ("themes" store), bounded revision history like Profiles/Graph/Executions. Under `design/file/FileFormat.md`'s redesign, Theme edits become `domain: Themes` operations in the unified append-only log, using the same shared retention-window `Purge` policy as Graph/Profiles/Executions (not Properties' near-immediate purge-eligibility) — identical migration story to `design/app/Profiles.md`.

## Applying colors

Custom theme colors load into `bevy_feathers`' `UiTheme` resource via `ThemeProps`/`ThemeToken` mapping, per CLAUDE.md's stated plan — "load the colors into the UiTheme resource and the other variables elsewhere as needed." Applied during the `Configure` stage of `LoadState` (`design/app/States.md`), same timing as Profile settings.

## System-based selection (new)

Per this round's decision, theme selection gains a second axis alongside picking *which* theme: `ThemeMode::{Manual, FollowSystem}`, a new fixed Profile setting (`design/app/Profiles.md`) sitting next to the existing theme reference(s):

- **`Manual`** — unchanged from today: the Profile's single `Theme: ThemeRef` setting is always applied, exactly as described above.
- **`FollowSystem`** — two new Profile settings, `LightTheme: ThemeRef` and `DarkTheme: ThemeRef` (either can be any `Builtin` or `Custom` theme — no pairing metadata added to Theme records themselves, this lives entirely at the Profile layer), and the app applies whichever one matches the OS's current light/dark preference.

OS preference is read via the window backend's theme-change signal (winit's `WindowEvent::ThemeChanged`, which bevy's windowing plugin surfaces). It's queried once during `Configure` (`design/app/States.md`) the same way other Profile settings apply at boot, and a small system also listens for the live OS event while the app is already running — a user switching their OS between light and dark mode mid-session sees the app follow along immediately, not just on next launch. This live-tracking half is new scope with no current-code precedent (today's `theme_panel` only ever applies a theme on explicit user action or at boot).

Extension-provided themes (below) plug into either slot the same as any other `Custom` theme — no special-casing needed for `FollowSystem`.

## Save-to-file switch (per-profile, not file-wide)

A genuinely nice piece of existing UX worth preserving as-is: whether a color-picker edit actually commits to the file, or stays a live in-memory preview, is controlled by a **per-profile** boolean (`theme_edits_persist`, stored as an attribute on the active Profile — per `design/app/Profiles.md`'s flat settings bag) rather than a file-wide setting. Off by default: picking a color only updates the live preview (`UiTheme` resource) immediately, without writing anything. Toggling it on routes finished color-picker edits through the same writer glue (`ThemeWriter`) that persists other Theme changes. This means two people using the same file under different Profiles can have entirely different "does editing a theme actually save it" behavior, which is the intended per-user flexibility.

## UI

Mostly unchanged in shape from today's `theme_panel`, with one addition for `ThemeMode`: a `Manual`/`FollowSystem` selector at the top, then either today's single dropdown (`Manual`) or two dropdowns labeled Light/Dark (`FollowSystem`) — both draw from the same combined builtin+custom theme list. Below that, unchanged: color rows for a selected Custom theme's tokens (builtins have no editable rows — clicking their swatch does nothing, since they dispatch to a fixed Rust function rather than stored color data), a "Save As" action to create a new Custom theme from the current colors, and the persist switch described above. A live-preview system keeps the actual rendered UI in sync with in-progress edits regardless of the persist switch's state.

## Extension-provided themes

Directly matches CLAUDE.md's own framing ("a sort of plugin infrastructure") and `design/app/Extensions.md`'s general mechanism: a loadable extension can bundle theme RON files matching this storage shape, imported as new `Custom` theme records — no code involved, purely data, same as extension-provided Profile presets.

## Graph-Type theme tokens

By the same reasoning applied in `design/app/Profiles.md` (settings stay a fixed, non-extensible list for v1) — inferred by analogy here, not independently re-confirmed — Graph Type crates' UI panels are expected to draw from the existing shared `ThemeToken` catalog rather than introducing new tokens of their own. Extending `bevy_feathers`' own token set is out of scope regardless.

## Open questions (not yet decided)

- **The missing `THEMES.md`** — confirmed gone, not just misplaced: it has no git history in this repo and isn't on disk (same situation as `EXECUTION.md` and the untracked `REDESIGN.md`, see `design/DirectoryStructure.md`). The reconstruction above, derived from the actual code, is the canonical source going forward.
- **Whether Graph-Type-specific theme tokens are ever actually needed** — assumed not, by analogy to Profiles, but not independently discussed for Themes specifically.
- ~~Whether `FollowSystem` needs a "no OS preference reported" fallback~~ — **resolved**: falls back to a hardcoded default theme (one of the built-in themes, e.g. `FeathersDark`) when the OS reports no light/dark preference at all — not `Manual`'s last-known theme, since `FollowSystem` and `Manual` are independent settings and there's no guarantee `Manual` was ever configured to a meaningful value.
