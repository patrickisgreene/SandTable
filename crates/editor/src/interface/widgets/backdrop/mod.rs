//! Shared full-screen darkening scrim used by any modal-ish panel that should dim the rest of the
//! app while it demands input (`crate::widgets::context_menu`, `crate::widgets::file_panel`'s
//! dropdown). Each caller spawns its own scrim entity carrying [`DarkenedBackdrop`] and attaches
//! its own dismiss handler (despawn the whole modal, reset some other resource, etc.) -- bsn!'s
//! `on(...)` needs a concrete handler function at each call site, so this module hands out the
//! shared marker/tint/z-index rather than a function that tries to inject a handler generically.
//!
//! Also owns the app's z-tier rules (see [`BACKDROP_Z_INDEX`]), including keeping feather's own
//! floating overlays above this tier (see `plugin`).

mod plugin;

use bevy::prelude::*;
pub use plugin::*;

/// Marks the root of a full-screen darkening scrim. Callers check for this to avoid stacking a
/// second modal on top of one that's already open (see `editor::input::open_node_picker`), and
/// content widgets can walk up to it via `ChildOf` to find the whole modal (see
/// `node_picker::select::pick_node_row`).
#[derive(Component, Clone, Copy, Default)]
pub struct DarkenedBackdrop;

/// The tint every darkened backdrop shares.
pub fn backdrop_tint() -> Color { Color::BLACK.with_alpha(0.6) }

/// `GlobalZIndex` for a backdrop (and whatever modal chrome sits on top of it) to guarantee it
/// renders above node cards, whose own `GlobalZIndex` grows without bound but very slowly (see
/// `widgets::node::drag::NodeStackOrder`) as cards get raised on drag/click -- comfortably out of
/// reach for any realistic session. Chrome layered *on top of* a backdrop within the same modal
/// should use a value greater than this (see `file_panel`'s header, which reuses this exact
/// value, one tier above its own separate backdrop entity). Feather's own floating overlays
/// (`FeathersMenuPopup`) are automatically lifted to just above this tier -- see `plugin`.
pub const BACKDROP_Z_INDEX: i32 = 1_000_000;

/// Stops a click on backdrop content from bubbling past it to the backdrop's own dismiss
/// handler.
pub fn stop_click_propagation(mut click: On<Pointer<Click>>) { click.propagate(false); }
