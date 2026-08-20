//! Node-graph card widget: a header (collapse toggle, title, accent dot) over a body (the
//! node's own header/footer content from [`NodeStyle`], then its port list). Ported from
//! `examples/node.rs`, now driven by real [`NodeSpec`] data instead of mock data.
//!
//! `bevy_ui` always renders through a fixed, viewport-sized projection -- a `UiTargetCamera`
//! only picks which viewport a node draws into, it never uses that camera's own
//! `Transform`/`Projection`. So a card's position on the editor canvas is tracked as a plain
//! [`NodeWorldPosition`], and [`sync::sync_card_position`] converts that into screen-space
//! `UiTransform` values every frame based on `EditorCamera`'s current pan/zoom.

mod drag;
mod plugin;
mod properties;
mod sync;

use std::collections::BTreeMap;

use bevy::{
    app::PropagateOver,
    feathers::{
        constants::{fonts, size},
        controls::FeathersDisclosureToggle,
        cursor::EntityCursor,
        display::label,
        palette,
        rounded_corners::RoundedCorners,
        theme::{ThemeBackgroundColor, ThemeBorderColor},
        tokens,
    },
    prelude::*,
    text::FontSourceTemplate,
    ui::Checked,
    ui_widgets::checkbox_self_update,
    window::SystemCursorIcon,
};
use drag::{collapse_on_toggle, drag_card};
pub use plugin::*;
use smol_str::SmolStr;
use sndfile::SndData;

use crate::{
    node::{NodeSpec, NodeStyle, PortDescriptor, PortDirection, Ports},
    types::Type,
};

/// The `SndData` properties a node was created/last updated with, keyed by field name --
/// canonical, serializable source of truth for [`properties::respawn_body`] to reconstruct an
/// updated [`NodeSpec`] from (via [`crate::node::NodeRegistry::get_descriptor`]) whenever a
/// [`NodePropertyMarker`]-tagged control changes.
#[derive(Component, Clone, Default)]
pub struct NodeProperties(pub BTreeMap<SmolStr, SndData>);

/// The reflected type path of the node a card was built from, so its body can be rebuilt from
/// scratch (see [`properties::respawn_body`]) after a property change.
#[derive(Component, Clone, Default)]
pub struct NodeTypePath(pub SmolStr);

/// Tags a UI control inside a node's own [`NodeStyle::header`]/[`NodeStyle::footer`] content as
/// editing the named property, e.g. `NodePropertyMarker("kind".into())` on a `FeathersTextInput`
/// or `FeathersNumberInput`. Placing one is enough: the observers in [`properties`] react to it
/// globally (dispatching on the control's own `ValueChange<T>` -- `String`, `f32`, `f64`, `i32`,
/// or `i64` -- to know how to store the value), updating the card's [`NodeProperties`] and
/// respawning its body. Node authors don't need to wire up their own observers.
///
/// bsn!'s `Type(args)` patch syntax only supports tuple structs (an enum variant reads as a
/// scene-component field patch, not a constructor), which is why this doesn't distinguish
/// "string" vs "slider" properties itself -- the concrete `ValueChange<T>` already does.
#[derive(Component, Clone, Default)]
pub struct NodePropertyMarker(pub SmolStr);

/// A card's position in the editor's world space (the same coordinate space `EditorCamera`
/// pans/zooms through). [`sync::sync_card_position`] converts this into screen-space every
/// frame; dragging the header (see `drag::drag_card`) updates it directly rather than touching
/// screen coordinates.
#[derive(Component, Clone, Copy, Default)]
pub struct NodeWorldPosition(pub Vec2);

/// A single node card: header (collapse toggle, title, accent dot) over a body (the node's own
/// header/footer content, and the port list). `x`/`y` are its initial world-space position on
/// the canvas; from then on, dragging the header moves it.
pub fn node_card(node: &dyn NodeSpec, x: f32, y: f32) -> impl Scene {
    let title = node.label().to_string();
    let style = node.style();
    let accent = style.color;
    let ports = node.ports();
    let type_path: SmolStr = node
        .get_represented_type_info()
        .map(|info| info.type_path().into())
        .unwrap_or_default();

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            width: px(224),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
        }
        NodeWorldPosition({Vec2::new(x, y)})
        UiTransform::default()
        NodeProperties::default()
        NodeTypePath({type_path})
        ThemeBorderColor(tokens::PANE_HEADER_BORDER)
        BorderColor::all(accent.with_alpha(0.55))
        BoxShadow({vec![ShadowStyle {
            color: Color::BLACK.with_alpha(0.5),
            x_offset: px(0),
            y_offset: px(10),
            spread_radius: px(-6),
            blur_radius: px(20),
        }]})
        Children [
            node_header(title, accent),
            node_body(style, ports)
        ]
    }
}

/// The card's body: the node's own header/footer content from [`NodeStyle`], then its port
/// list. Split out from [`node_card`] so [`properties::respawn_body`] can rebuild just this
/// part after a property change, without disturbing the card's position or header.
fn node_body(style: NodeStyle, ports: Ports) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            row_gap: px(6),
            padding: px(10),
            border_radius: {RoundedCorners::Bottom.to_border_radius(9.0)},
        }
        ThemeBackgroundColor(tokens::PANE_BODY_BG)
        Children [
            { style.header },
            port_section(ports),
            { style.footer },
        ]
        NodeBody
    }
}

/// Card header: a collapse toggle (pinned left), the node's title, and a small accent dot
/// (pinned right).
fn node_header(title: String, accent: Color) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
            padding: UiRect::axes(px(10), px(8)),
            border_radius: {RoundedCorners::Top.to_border_radius(9.0)},
        }
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
        EntityCursor::System(SystemCursorIcon::Grab)
        on(drag_card)
        Children [
            (
                @FeathersDisclosureToggle
                Checked
                on(checkbox_self_update)
                on(collapse_on_toggle)
            ),
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::End,
                    flex_grow: 1.0,
                }
                Children [
                    (
                        Text(title)
                        TextFont {
                            font: FontSourceTemplate::Handle(fonts::BOLD),
                            font_size: size::MEDIUM_FONT,
                            weight: FontWeight::BOLD,
                        }
                        PropagateOver<TextFont>
                        TextColor(palette::WHITE)
                    )
                ]
            ),
            (
                Node {
                    width: px(9),
                    height: px(9),
                    flex_shrink: 0.0,
                    border_radius: BorderRadius::all(px(5)),
                }
                BackgroundColor({accent})
            )
        ]
        NodeHeader
    }
}

/// Marks the header container so the collapse toggle can re-round its corners when the body
/// is hidden (otherwise the header's square bottom corners poke out past the card's rounded
/// border once it's the last thing visible). Also the entity `drag_card` is attached to, so
/// `editor::camera::pan_camera` checks for this (or a descendant of it) being hovered to know
/// whether a drag is aimed at a card instead of the canvas.
#[derive(Component, Clone, Copy, Default)]
pub struct NodeHeader;

/// Marks the body container so the collapse toggle can find and hide it.
#[derive(Component, Clone, Copy, Default)]
struct NodeBody;

// ---------------------------------------------------------------------------------------
// Port section. This is intentionally its own component/function: the port row is the unit
// that will later be queried (via `PortAnchor`) to find socket positions for drawing links.
// ---------------------------------------------------------------------------------------

/// Marker + data for a port's connector socket. `GlobalTransform` on this entity is where a
/// future link-rendering system would anchor a wire.
#[derive(Component, Clone, Default)]
struct PortAnchor {
    name:      SmolStr,
    direction: PortDirection,
}

/// The list of port rows for a node.
fn port_section(ports: Ports) -> impl Scene {
    let rows: Vec<_> = ports
        .into_iter()
        .map(|(name, port)| port_row(name, port))
        .collect();

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            row_gap: px(6),
        }
        Children [ { rows } ]
    }
}

/// A single port: a connector socket plus its name and superscript type label. Inputs hug
/// the left edge (socket first, then name, then type); outputs hug the right edge (socket
/// last, with type before name) so the name label always ends up right next to the socket.
fn port_row(name: SmolStr, port: PortDescriptor) -> impl Scene {
    let PortDescriptor { ty, direction } = port;
    let color = port_color(&ty);
    let type_label = ty.to_string();
    let reversed = direction == PortDirection::Output;
    let name_label = name.to_string();

    let name_and_type: Box<dyn SceneList> = if reversed {
        Box::new(bsn_list![
            port_type_label(type_label, color),
            label(name_label)
        ])
    } else {
        Box::new(bsn_list![
            label(name_label),
            port_type_label(type_label, color)
        ])
    };

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: {if reversed { FlexDirection::RowReverse } else { FlexDirection::Row }},
            align_items: AlignItems::Center,
            column_gap: px(6),
        }
        Children [
            port_socket(name, direction, color),
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Start,
                    column_gap: px(2),
                }
                Children [ { name_and_type } ]
            )
        ]
    }
}

/// The connector dot. Colored by type, tagged with `PortAnchor` for future linking.
fn port_socket(name: SmolStr, direction: PortDirection, color: Color) -> impl Scene {
    bsn! {
        Node {
            width: px(10),
            height: px(10),
            flex_shrink: 0.0,
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(5)),
        }
        BackgroundColor({color})
        BorderColor::all(color.darker(0.12))
        PortAnchor { name: name, direction: direction }
    }
}

/// The small, dim, type-colored label shown next to a port's name -- a superscript-style
/// type annotation, e.g. `frequency` `f32`.
fn port_type_label(type_label: String, color: Color) -> impl Scene {
    bsn! {
        Text(type_label)
        TextFont {
            font: FontSourceTemplate::Handle(fonts::MONO),
            font_size: size::EXTRA_SMALL_FONT,
            weight: FontWeight::MEDIUM,
        }
        PropagateOver<TextFont>
        TextColor({color.with_alpha(0.9)})
        Node {
            margin: UiRect::top(px(-1)),
        }
    }
}

/// A port's color dot comes from its underlying primitive type, whether or not it's wrapped
/// in an array.
fn port_color(ty: &Type) -> Color {
    match ty {
        Type::Array(primitive) | Type::Primitive(primitive) => primitive.color(),
    }
}
