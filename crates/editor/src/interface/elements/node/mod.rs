//! Node-graph card widget: a header (collapse toggle, title, accent dot) over a body (the
//! node's own header/footer content from [`NodeStyle`], then its port list). Ported from
//! `examples/node.rs`, now driven by real [`NodeSpec`] data instead of mock data.
//!
//! `bevy_ui` always renders through a fixed, viewport-sized projection -- a `UiTargetCamera`
//! only picks which viewport a node draws into, it never uses that camera's own
//! `Transform`/`Projection`. So a card's position on the editor canvas is tracked as a plain
//! [`NodeWorldPosition`], and [`sync::sync_card_position`] converts that into screen-space
//! `UiTransform` values every frame based on `EditorCamera`'s current pan/zoom.

mod context_menu_trigger;
mod drag;
mod persistence_sync;
mod plugin;
mod properties;
mod resize;
mod sync;
mod title_sync;

use bevy::{
    app::PropagateOver,
    feathers::{
        constants::{fonts, size},
        controls::FeathersDisclosureToggle,
        cursor::EntityCursor,
        display::label,
        rounded_corners::RoundedCorners,
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor},
        tokens,
    },
    prelude::*,
    text::FontSourceTemplate,
    ui::Checked,
    ui_widgets::checkbox_self_update,
    window::SystemCursorIcon,
};
use context_menu_trigger::open_node_context_menu_on_card;
use drag::collapse_on_toggle;
pub(crate) use drag::{drag_card, flush_position_on_drag_end, raise_card_on_drag_start};
pub use plugin::*;
pub use properties::RespawnNodeBody;
use resize::{RESIZE_HANDLE_BORDER_WIDTH, RESIZE_HANDLE_SIZE, resize_card, start_resize_drag};
use smol_str::SmolStr;
use snd_graph::{
    NodeGraphId, NodeProperties, NodeSpec, NodeStyle, NodeTypePath, PORT_BORDER_RESTING_ALPHA,
    PortAnchor, PortDefaults, PortDescriptor, PortDirection, PortValueSlot, Ports,
    port_border_color, port_color, port_type_label as port_type_string,
    types::{PortType, TypeConstraint},
};
use title_sync::NodeTitleField;

use crate::interface::widgets::{EditableLabelStyle, compact_literal_input, editable_label};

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

/// Tags a port row's inline unlinked-value widget (see [`port_row`], `widgets::compact_literal_input`)
/// with the port name it edits and its declared [`Type`] -- the [`PortDefaults`] counterpart of
/// [`NodePropertyMarker`], kept as a distinct type so the existing `NodePropertyMarker`-keyed
/// observers/seed systems (which reflect into a node's own [`NodeProperties`]) never fire for
/// these, and vice versa. `ty` disambiguates cases a bare `ValueChange<T>` can't: `U32`/`I32` both
/// arrive as `ValueChange<i32>` (there's no unsigned `NumberFormat`), and `Path`/`String`/`Json`/
/// `Ron` all arrive as the same `FeathersTextInput` text -- see
/// `properties::on_port_default_i32_changed`/`properties::sync_port_default_text`.
#[derive(Component, Clone, Default)]
pub struct PortDefaultMarker {
    pub port: SmolStr,
    pub ty:   snd_graph::types::Type,
}

/// A card's position in the editor's world space (the same coordinate space `EditorCamera`
/// pans/zooms through). [`sync::sync_card_position`] converts this into screen-space every
/// frame; dragging the header (see `drag::drag_card`) updates it directly rather than touching
/// screen coordinates.
#[derive(Component, Clone, Copy, Default)]
pub struct NodeWorldPosition(pub Vec2);

/// The card's own corner radius -- shared with [`resize_handle`] so its corner curvature always
/// matches, however this is ever tuned. `pub(crate)` so `widgets::target_status`'s ring overlay
/// (see `attach_target_ring`) can match it too.
pub(crate) const CARD_CORNER_RADIUS: f32 = 10.0;

/// A single node card: an optional header (collapse toggle, title, accent dot) over a body (the
/// node's own header/footer content, and the port list), plus an optional corner resize handle.
/// `id` is its stable [`NodeGraphId`] -- a fresh `Uuid::new_v4()` from a caller creating a new
/// card (`AddNode`/`DuplicateNode`), or one read back from storage when the graph load path
/// reconstructs an existing card. `x`/`y` are its initial world-space position on the canvas.
///
/// The header is only spawned when [`NodeStyle::handle`] is `true` -- when it's `false` (e.g.
/// [`crate::nodes::TextNote`]), the card has no title bar at all, and dragging it by the body
/// requires holding Control instead (see [`drag::drag_card`]'s docs) since the body is otherwise
/// where port drag-to-link gestures and ordinary content live. The resize handle is only spawned
/// when [`NodeStyle::resizable`] is `true` (see [`resize_handle`]).
pub fn node_card(node: &dyn NodeSpec, id: snd_file::GraphNodeId, x: f32, y: f32) -> impl Scene {
    let title = node.label().to_string();
    let style = node.style();
    let accent = style.color;
    let show_handle = style.handle;
    let resizable = style.resizable;
    let renamable = style.renamable;
    let ports = node.ports();
    let type_path: SmolStr = node
        .get_represented_type_info()
        .map(|info| info.type_path().into())
        .unwrap_or_default();

    let header: Box<dyn SceneList> = if show_handle {
        Box::new(bsn_list![node_header(title, accent, renamable)])
    } else {
        Box::new(bsn_list![])
    };
    let handle: Box<dyn SceneList> = if resizable {
        Box::new(bsn_list![resize_handle(accent)])
    } else {
        Box::new(bsn_list![])
    };

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(CARD_CORNER_RADIUS)),
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
        }
        NodeWorldPosition({Vec2::new(x, y)})
        NodeGraphId({id})
        UiTransform::default()
        NodeProperties::default()
        PortDefaults::default()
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
        on(open_node_context_menu_on_card)
        Children [
            { header },
            node_body(style, ports),
            { handle }
        ]
    }
}

/// The card's body: the node's own header/footer content from [`NodeStyle`], then its port
/// list. Split out from [`node_card`] so [`properties::respawn_body`] can rebuild just this
/// part after a property change, without disturbing the card's position or header.
fn node_body(style: NodeStyle, ports: Ports) -> impl Scene {
    // `RoundedCorners::Bottom` assumes `node_header` is sitting above this rounding its own top
    // corners to match -- true whenever `NodeStyle::handle` is `true` (see `node_card`), but for
    // a `handle: false` card there's no header at all, so this is the topmost (and only)
    // background-carrying entity in the card and needs its own top corners rounded too. Getting
    // this wrong doesn't just leave the top corners square -- the outer card's own 1px border,
    // rounded to `CARD_CORNER_RADIUS`, curves inward right at those corners while this square
    // background keeps going straight to the edge, so the border reads as if it's been clipped
    // off exactly there.
    let corners = if style.handle {
        RoundedCorners::Bottom
    } else {
        RoundedCorners::All
    };

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            // `flex_grow: 1.0`/`min_height: px(0)`: without these, a resizable card (see
            // `resize::resize_card`, which only ever mutates `Node::width`/`height` on the
            // card's own root) grows its outer box but leaves this -- the only entity actually
            // carrying `ThemeBackgroundColor` -- at its unstretched content height, so the extra
            // resized area shows the canvas through rather than the body's own background.
            flex_grow: 1.0,
            min_height: px(0),
            row_gap: px(6),
            padding: px(10),
            border_radius: {corners.to_border_radius(9.0)},
        }
        ThemeBackgroundColor(tokens::PANE_BODY_BG)
        on(drag_card)
        on(flush_position_on_drag_end)
        on(raise_card_on_drag_start)
        Children [
            { style.header },
            port_section(ports),
            { style.footer },
            // Two narrow strips (one per edge) rather than one overlay spanning the whole card:
            // a `NodeLinksOverlay` exists only so a link's curve is visible where it emerges from
            // a port *through* the card's own opaque body (see `NodeLinksOverlay`'s docs) --
            // ports only ever sit against the left/right edges (see `port_row`/`port_socket`), so
            // a full-card overlay drew that same curve across the entire body, making it visible
            // through header/footer/property content it should stay hidden behind. `PORT_OVERLAY_WIDTH`
            // just needs to comfortably clear the socket itself (10px, `padding: px(10)` in from
            // this edge -- see `port_socket`), which it does with room to spare.
            node_links_overlay_strip(EdgeSide::Left),
            node_links_overlay_strip(EdgeSide::Right)
        ]
        NodeBody
    }
}

/// Card header: a collapse toggle (pinned left), the node's title, and a small accent dot
/// (pinned right). The title is an [`editable_label`] when [`NodeStyle::renamable`] is `true`;
/// otherwise it's a plain, permanent label styled identically -- same font/size/weight/color --
/// so the only visible difference is the missing rename affordance (the pencil button
/// `editable_label` would otherwise show). Tagged [`NodeTitleField`] so [`title_sync::sync_node_title`]
/// can persist a committed rename into the card's own `NodeProperties["name"]` -- most node types
/// never read that back, but e.g. `nodes::Subgraph`/`SubgraphInput`/`SubgraphOutput` fold it into
/// their own [`crate::node::NodeSpec::label`] (and, for the latter two, their port name).
fn node_header(title: String, accent: Color, renamable: bool) -> impl Scene {
    let title_style = EditableLabelStyle {
        font:      fonts::BOLD,
        font_size: size::SMALL_FONT,
        weight:    FontWeight::BOLD,
    };
    let title_label: Box<dyn SceneList> = if renamable {
        Box::new(bsn_list![(editable_label(title, title_style) NodeTitleField)])
    } else {
        Box::new(bsn_list![(
            Text(title)
            TextFont {
                font: FontSourceTemplate::Handle({title_style.font}),
                font_size: {title_style.font_size},
                weight: {title_style.weight},
            }
            PropagateOver<TextFont>
            ThemeTextColor(tokens::TEXT_INPUT_TEXT)
        )])
    };

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
            padding: UiRect::axes(px(8), px(4)),
            border_radius: {RoundedCorners::Top.to_border_radius(9.0)},
        }
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
        EntityCursor::System(SystemCursorIcon::Grab)
        on(drag_card)
        on(flush_position_on_drag_end)
        on(raise_card_on_drag_start)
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
                Children [ { title_label } ]
            ),
            (
                Node {
                    width: px(9),
                    height: px(9),
                    flex_shrink: 0.0,
                    border_radius: BorderRadius::all(px(5)),
                }
                BackgroundColor({accent})
            ),
            (
                // Empty while expanded; `drag::collapse_on_toggle` moves this card's input
                // ports here while collapsed, so they stay visible and connectable instead of
                // disappearing along with the (now `Display::None`) body. `position_type:
                // Absolute` takes it out of the row above entirely (so it never competes with
                // the title for space) and anchors it to the header's own left edge, straddling
                // it (`left: px(-5)`, half the socket's own width) the same way an expanded
                // port's socket sits right at its row's edge -- stacked vertically
                // (`flex_direction: Column`) and centered top-to-bottom in case there's more
                // than one.
                Node {
                    position_type: PositionType::Absolute,
                    left:    px(-5),
                    top:     px(0),
                    bottom:  px(0),
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    row_gap: px(4),
                }
                NodeHeaderInputs
            ),
            (
                // Symmetric with the inputs slot above, but anchored to the header's right edge
                // for this card's output ports.
                Node {
                    position_type: PositionType::Absolute,
                    right:   px(-5),
                    top:     px(0),
                    bottom:  px(0),
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    row_gap: px(4),
                }
                NodeHeaderOutputs
            )
        ]
        NodeHeader
    }
}

/// An invisible, slightly-larger-than-it-looks grab handle hugging the card's bottom-right
/// corner -- only spawned for cards whose [`NodeStyle::resizable`] is `true` (see [`node_card`]).
/// Only its right/bottom edges get a border (colored to match the card's own), rounded to match
/// the card's own corner ([`CARD_CORNER_RADIUS`]) so it reads as a natural continuation of the
/// card's edge rather than a separate shape. `position_type: Absolute` keeps it out of layout
/// entirely -- it never changes how big the card looks, or takes up space that would otherwise
/// go to its content -- while [`resize::RESIZE_HANDLE_SIZE`] being bigger than the visible
/// border gives it a grabbable area past just that thin sliver. Dragging it is handled by
/// [`resize::start_resize_drag`]/[`resize::resize_card`].
fn resize_handle(accent: Color) -> impl Scene {
    let offset = px(-RESIZE_HANDLE_SIZE / 2.0);

    bsn! {
        Node {
            position_type: PositionType::Absolute,
            right:  {offset},
            bottom: {offset},
            width:  px(RESIZE_HANDLE_SIZE),
            height: px(RESIZE_HANDLE_SIZE),
            border: UiRect {
                left:   px(0),
                top:    px(0),
                right:  px(RESIZE_HANDLE_BORDER_WIDTH),
                bottom: px(RESIZE_HANDLE_BORDER_WIDTH),
            },
            border_radius: BorderRadius {
                top_left:     px(0),
                top_right:    px(0),
                bottom_left:  px(0),
                bottom_right: px(CARD_CORNER_RADIUS),
            },
        }
        BorderColor::all(accent.with_alpha(0.55))
        EntityCursor::System(SystemCursorIcon::NwseResize)
        on(start_resize_drag)
        on(resize_card)
    }
}

/// Marks the header container so the collapse toggle can re-round its corners when the body
/// is hidden (otherwise the header's square bottom corners poke out past the card's rounded
/// border once it's the last thing visible). Also one of the two entities `drag_card`/
/// `raise_card_on_drag_start` are attached to (see their docs) -- `editor::camera::pan_camera`
/// blocks canvas panning whenever a drag starts on any picked UI element, so it doesn't need to
/// check for this specifically.
#[derive(Component, Clone, Copy, Default)]
pub struct NodeHeader;

/// Holds this card's input port sockets while its body is collapsed (see
/// `drag::collapse_on_toggle`). Empty, and invisible by virtue of having no children, otherwise.
#[derive(Component, Clone, Copy, Default)]
pub struct NodeHeaderInputs;

/// Holds this card's output port sockets while its body is collapsed. See [`NodeHeaderInputs`].
#[derive(Component, Clone, Copy, Default)]
pub struct NodeHeaderOutputs;

/// Marks the body container so the collapse toggle can find and hide it. Also read by
/// `editor::links::systems::sync_links_view`, since collapsing a card (`Node.display =
/// Display::None`) takes its whole subtree -- including every `PortAnchor` -- out of layout, so
/// a link's endpoint has to fall back to the card's `NodeHeader` (the only part still laid out)
/// rather than the port's own now-stale `UiGlobalTransform`.
#[derive(Component, Clone, Copy, Default)]
pub struct NodeBody;

/// Marks one of a card's invisible edge-strip overlays (see [`node_links_overlay_strip`]) --
/// exists purely as a canvas for `editor::links::systems::attach_overlay_material` to attach the
/// shared `LinksMaterial` to (see its docs), so a connected link's curve stays visible where it
/// emerges from a port through the card's own opaque body, via the same shader that draws the
/// links themselves.
#[derive(Component, Clone, Copy, Default)]
pub struct NodeLinksOverlay;

/// Which edge of the card a [`node_links_overlay_strip`] hugs.
#[derive(Clone, Copy)]
enum EdgeSide {
    Left,
    Right,
}

/// How far in from the card's edge a [`node_links_overlay_strip`] reaches -- just needs to
/// comfortably clear a port socket (10px wide, `padding: px(10)` in from this same edge -- see
/// `port_socket`/`node_body`), not the card's full width.
const PORT_OVERLAY_WIDTH: f32 = 40.0;

/// A narrow, invisible strip hugging one edge of the card, from the port column out past the
/// card's own border -- see [`NodeLinksOverlay`]'s docs for why this exists at all, and
/// [`node_body`] for why it's two of these (one per edge) rather than one overlay spanning the
/// whole card.
fn node_links_overlay_strip(side: EdgeSide) -> impl Scene {
    let (left, right) = match side {
        EdgeSide::Left => (px(-11), Val::Auto),
        EdgeSide::Right => (Val::Auto, px(-11)),
    };

    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left:    {left},
            right:   {right},
            width:   px(PORT_OVERLAY_WIDTH),
            top:     px(-10),
            bottom:  px(-11),
        }
        Pickable::IGNORE
        NodeLinksOverlay
    }
}

// ---------------------------------------------------------------------------------------
// Port section. This is intentionally its own component/function: the port row is the unit
// that will later be queried (via `PortAnchor`) to find socket positions for drawing links.
// ---------------------------------------------------------------------------------------

/// Gap between a node's input and output columns (see [`port_section`]).
const PORT_COLUMN_GAP: f32 = 4.0;

/// The node's ports, split into an input column (hugging the left edge, top-aligned) and an
/// output column (hugging the right edge, top-aligned), laid out side by side rather than one
/// shared list of rows. Splitting them keeps each column's width driven only by its own side's
/// content -- previously every row lived in one `Stretch`-aligned column, so e.g. a short input
/// row got padded out to match the widest *output* row (or vice versa), wasting horizontal space
/// on every row for a blank area that mirrored the opposite side. A side with no ports at all
/// contributes no column (and no unused [`PORT_COLUMN_GAP`]), so the populated column still hugs
/// its edge instead of drifting toward the middle.
fn port_section(ports: Ports) -> impl Scene {
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    for (name, port) in ports {
        match port.direction {
            PortDirection::Input => inputs.push(port_row(name, port)),
            PortDirection::Output => outputs.push(port_row(name, port)),
        }
    }
    let has_inputs = !inputs.is_empty();
    let has_outputs = !outputs.is_empty();

    let justify_content = match (has_inputs, has_outputs) {
        (true, true) => JustifyContent::SpaceBetween,
        (true, false) => JustifyContent::Start,
        (false, true) => JustifyContent::End,
        (false, false) => JustifyContent::Start,
    };

    let input_column: Box<dyn SceneList> = if has_inputs {
        Box::new(bsn_list![port_column(inputs, AlignItems::Start)])
    } else {
        Box::new(bsn_list![])
    };
    let output_column: Box<dyn SceneList> = if has_outputs {
        Box::new(bsn_list![port_column(outputs, AlignItems::End)])
    } else {
        Box::new(bsn_list![])
    };

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Start,
            justify_content: {justify_content},
            column_gap: px(PORT_COLUMN_GAP),
        }
        Children [ { input_column }, { output_column } ]
    }
}

/// One side (all inputs, or all outputs) of a node's [`port_section`] -- a top-aligned vertical
/// stack of [`port_row`]s, hugging its own edge of the card (`align` is
/// [`AlignItems::Start`]/[`AlignItems::End`] for the input/output column respectively).
fn port_column(rows: Vec<impl Scene>, align: AlignItems) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: {align},
            row_gap: px(6),
        }
        Children [ { rows } ]
    }
}

/// A single port: a connector socket plus its name and superscript type label, plus (for an
/// unlinked `Input` port whose type is [`Type::is_literal`]) an inline compact value editor
/// (`widgets::compact_literal_input`), wrapped in a [`PortValueSlot`] entity so
/// `editor::links::systems::port_value_visibility` can hide it once the port is linked. Inputs hug
/// the left edge (socket first, then name, then type, then the value editor); outputs hug the
/// right edge (socket last, with type before name) so the name label always ends up right next to
/// the socket -- outputs never carry a value editor.
fn port_row(name: SmolStr, port: PortDescriptor) -> impl Scene {
    let PortDescriptor { ty, direction } = port;
    let color = port_color(&ty);
    let type_label = port_type_string(&ty);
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

    let literal = match ty.constraint {
        TypeConstraint::Exact(concrete) if !ty.array && concrete.is_literal() => Some(concrete),
        _ => None,
    };
    let value_slot: Box<dyn SceneList> = match (direction, literal) {
        (PortDirection::Input, Some(concrete)) => Box::new(bsn_list![
            (
                Node { display: Display::Flex }
                PortValueSlot
                Children [ { compact_literal_input(concrete, name.clone()) } ]
            )
        ]),
        _ => Box::new(bsn_list![]),
    };

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: {if reversed { FlexDirection::RowReverse } else { FlexDirection::Row }},
            align_items: AlignItems::Center,
            column_gap: px(6),
        }
        Children [
            port_socket(name, direction, ty),
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Start,
                    column_gap: px(2),
                }
                Children [ { name_and_type } ]
            ),
            { value_slot }
        ]
    }
}

/// The connector dot. Colored by type, tagged with `PortAnchor` so `editor::links` can find it
/// as a wire's anchor point and drag-connect target.
fn port_socket(name: SmolStr, direction: PortDirection, ty: PortType) -> impl Scene {
    let color = port_color(&ty);
    bsn! {
        Node {
            width: px(10),
            height: px(10),
            flex_shrink: 0.0,
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(5)),
        }
        BackgroundColor({color})
        BorderColor::all(port_border_color(&ty, PORT_BORDER_RESTING_ALPHA))
        PortAnchor { name: name, direction: direction, ty: ty }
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
