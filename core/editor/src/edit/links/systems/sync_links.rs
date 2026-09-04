use bevy::{
    ecs::hierarchy::ChildOf, prelude::*, render::storage::ShaderBuffer, window::PrimaryWindow,
};
use snd_graph::{
    ConversionRegistry, NodeProperties, NodeRegistry, NodeTypePath, PortAnchor, PortDirection,
    port_color,
    types::{ConversionResult, ErasedPortType, GraphTypeRegistry},
};

use super::card_screen_rect;
use crate::{
    CanvasViewport,
    edit::links::{GpuLink, Link, LinkCurve, LinkDragState, Links, LinksBackground, LinksMaterial},
};

/// Minimum clearance a routed corner (see [`gpu_link`]'s docs) keeps past a card's edge, in
/// physical px -- enough to clear the card's own border and breathe a little, in line with other
/// spacing constants in this module tree (`SNAP_RADIUS_PX`, `PORT_OVERLAY_WIDTH`).
const CARD_CLEARANCE: f32 = 24.0;

/// Rebuilds the shared `LinksMaterial` storage buffer every frame from: every surviving
/// [`Link`] (dead ones -- endpoints despawned by a property-driven body respawn, or the card
/// itself -- are pruned here) plus, while a drag is active, one extra preview link from the
/// drag's origin port to its current snap candidate or the raw cursor.
///
/// Must run in `PostUpdate`, after `UiSystems::Layout` (see `LinksPlugin`), since it reads this
/// frame's `UiGlobalTransform`, which bevy_ui only finishes computing during that set.
pub fn sync_links_view(
    // `With<LinksBackground>`: other entities (e.g. `widgets::node::NodeLinksOverlay`) now also
    // carry a `MaterialNode<LinksMaterial>` pointing at this same asset (see
    // `systems::attach_overlay_material`), so `MaterialNode<LinksMaterial>` alone no longer
    // uniquely identifies the one entity whose `view`/`links` data this system owns.
    links_q: Query<&MaterialNode<LinksMaterial>, With<LinksBackground>>,
    mut materials: ResMut<Assets<LinksMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut links: ResMut<Links>,
    drag: Res<LinkDragState>,
    ports: Query<(&PortAnchor, &UiGlobalTransform)>,
    parents: Query<&ChildOf>,
    cards: Query<(&NodeTypePath, &NodeProperties)>,
    card_geometry: Query<(&ComputedNode, &UiGlobalTransform)>,
    registry: NodeRegistry,
    conversion_registry: ConversionRegistry,
    window: Query<&Window, With<PrimaryWindow>>,
    viewport: Res<CanvasViewport>,
) {
    links
        .0
        .retain(|link| ports.contains(link.from) && ports.contains(link.to));

    let mut gpu_links: Vec<GpuLink> = links
        .0
        .iter()
        .filter_map(|link| {
            build_gpu_link(
                *link,
                &ports,
                &parents,
                &cards,
                &card_geometry,
                &registry,
                conversion_registry.rules(),
            )
        })
        .collect();

    if let LinkDragState::Dragging {
        origin,
        origin_direction,
        origin_ty,
        cursor,
        candidate,
        candidate_result,
    } = drag.clone()
        && let Ok((_, origin_transform)) = ports.get(origin)
    {
        let origin_card = resolve_card(origin, &parents, &cards);
        let origin_point = origin_transform.translation;

        let (other_point, other_card, start_color, end_color, warn) = match candidate
            .and_then(|c| ports.get(c).ok().map(|p| (c, p)))
        {
            Some((candidate_entity, (candidate_anchor, candidate_transform))) => {
                let (from_ty, to_ty) = if origin_direction == PortDirection::Output {
                    (origin_ty.clone(), candidate_anchor.ty.clone())
                } else {
                    (candidate_anchor.ty.clone(), origin_ty.clone())
                };
                let (start_color, end_color, warn) = colors_for(&from_ty, &to_ty, candidate_result);
                (
                    candidate_transform.translation,
                    resolve_card(candidate_entity, &parents, &cards),
                    start_color,
                    end_color,
                    warn,
                )
            },
            None => {
                let color = port_color(&origin_ty).to_linear();
                (cursor, None, color, color, false)
            },
        };

        // `gpu_link` always extends `start`'s handle rightward and `end`'s leftward (matching
        // where an output/input socket actually sits on a card -- see its docs), so the two
        // points must always be passed (output, input) in that order regardless of which one the
        // drag actually started from -- otherwise starting from an input flips that assumption
        // and the handle points back into the card instead of away from it.
        let (start, end, start_card, end_card) = if origin_direction == PortDirection::Output {
            (origin_point, other_point, origin_card, other_card)
        } else {
            (other_point, origin_point, other_card, origin_card)
        };

        gpu_links.push(gpu_link(
            start,
            end,
            card_rect(start_card, &card_geometry),
            card_rect(end_card, &card_geometry),
            card_index(start_card),
            card_index(end_card),
            start_color,
            end_color,
            warn,
            LinkCurve::default(),
        ));
    }

    // Captured before the zero-links placeholder (below) might get appended, so the shader's
    // loop bound (see `LinksMaterial::view`'s docs) is 0 rather than 1 when there's nothing real
    // to draw.
    let active_count = gpu_links.len();
    if gpu_links.is_empty() {
        // wgpu rejects a zero-sized storage buffer binding.
        gpu_links.push(GpuLink::default());
    }

    let Ok(handle) = links_q.single() else {
        warn!(
            "sync_links_view: expected exactly one LinksMaterial background entity, found {}",
            links_q.iter().count()
        );
        return;
    };
    let Some(mut material) = materials.get_mut(handle.id()) else {
        warn!(
            "sync_links_view: LinksMaterial asset {:?} missing",
            handle.id()
        );
        return;
    };
    // Written unconditionally every frame -- see `LinksMaterial::view`'s docs for why touching
    // only the referenced `ShaderBuffer` (below) isn't enough to keep the render from freezing.
    material.view.w = active_count as f32;
    // The background is always full-window, so its `extent` (see `LinksMaterial::extent`'s
    // docs) tracks the window's physical size directly rather than needing a transform lookup
    // like `systems::sync_overlay_materials` does for `NodeLinksOverlay` instances.
    if let Ok(window) = window.single() {
        material.extent = if viewport.size == Vec2::ZERO {
            window.physical_size().as_vec2()
        } else {
            viewport.size * window.scale_factor()
        };
    }
    let buffer_id = material.links.id();

    let Some(mut buffer) = buffers.get_mut(buffer_id) else {
        warn!("sync_links_view: ShaderBuffer asset {buffer_id:?} missing");
        return;
    };
    buffer.set_data(gpu_links);
}

/// The nearest ancestor of `entity` that's a node card (has `NodeTypePath`/`NodeProperties`).
fn resolve_card(
    entity: Entity,
    parents: &Query<&ChildOf>,
    cards: &Query<(&NodeTypePath, &NodeProperties)>,
) -> Option<Entity> {
    parents
        .iter_ancestors(entity)
        .find(|&card| cards.contains(card))
}

/// `GpuLink.owner_cards`' per-end encoding: a card's `Entity::index()`, or `-1.0` for "no card"
/// (e.g. the drag preview's cursor end, before it has a candidate).
fn card_index(card: Option<Entity>) -> f32 { card.map_or(-1.0, |card| card.index().index() as f32) }

/// `card`'s on-screen bounding rect, if it has one -- used by [`gpu_link`] to keep a Bezier
/// link's routing clear of the cards it actually connects. `None` for a drag preview's cursor
/// end (no card yet) or, defensively, if the card's own `ComputedNode`/`UiGlobalTransform` isn't
/// available the same frame (shouldn't happen for a real card, but `gpu_link` degrades to
/// today's plain single-cubic behavior for that side rather than panicking).
fn card_rect(
    card: Option<Entity>,
    card_geometry: &Query<(&ComputedNode, &UiGlobalTransform)>,
) -> Option<Rect> {
    let (node, transform) = card_geometry.get(card?).ok()?;
    Some(card_screen_rect(transform, node))
}

fn build_gpu_link(
    link: Link,
    ports: &Query<(&PortAnchor, &UiGlobalTransform)>,
    parents: &Query<&ChildOf>,
    cards: &Query<(&NodeTypePath, &NodeProperties)>,
    card_geometry: &Query<(&ComputedNode, &UiGlobalTransform)>,
    registry: &NodeRegistry,
    conversion: &GraphTypeRegistry,
) -> Option<GpuLink> {
    let Ok((from_anchor, from_transform)) = ports.get(link.from) else {
        warn!(
            "build_gpu_link: from port {:?} missing (should have been pruned)",
            link.from
        );
        return None;
    };
    let Ok((to_anchor, to_transform)) = ports.get(link.to) else {
        warn!(
            "build_gpu_link: to port {:?} missing (should have been pruned)",
            link.to
        );
        return None;
    };

    let Some(from_card) = resolve_card(link.from, parents, cards) else {
        warn!(
            "build_gpu_link: from port {:?} has no ancestor card",
            link.from
        );
        return None;
    };
    let Some(dest_card) = resolve_card(link.to, parents, cards) else {
        warn!("build_gpu_link: to port {:?} has no ancestor card", link.to);
        return None;
    };
    let Ok((type_path, properties)) = cards.get(dest_card) else {
        warn!("build_gpu_link: card {dest_card:?} missing NodeTypePath/NodeProperties");
        return None;
    };
    let Some(node) = registry.get_descriptor(&type_path.0, &properties.0) else {
        warn!("build_gpu_link: get_descriptor failed for {}", type_path.0);
        return None;
    };
    let Some(result) =
        node.negotiate_type(from_anchor.ty.clone(), to_anchor.ty.clone(), conversion)
    else {
        warn!(
            "build_gpu_link: negotiate_type returned None for {:?} -> {:?}",
            from_anchor.ty.label(),
            to_anchor.ty.label()
        );
        return None;
    };
    if result == ConversionResult::WithNode {
        return None;
    }

    let (start_color, end_color, warn) = colors_for(&from_anchor.ty, &to_anchor.ty, Some(result));
    Some(gpu_link(
        from_transform.translation,
        to_transform.translation,
        card_rect(Some(from_card), card_geometry),
        card_rect(Some(dest_card), card_geometry),
        card_index(Some(from_card)),
        card_index(Some(dest_card)),
        start_color,
        end_color,
        warn,
        link.curve,
    ))
}

/// Maps a (possibly still-negotiating, hence `Option`) [`ConversionResult`] to the gradient
/// endpoints and warn flag the shader should draw: `None`/no result yet -> solid `from` color,
/// `Cast` -> plain gradient between the two port colors, `Risky` -> same gradient, warn-tinted.
fn colors_for(
    from_ty: &ErasedPortType,
    to_ty: &ErasedPortType,
    result: Option<ConversionResult>,
) -> (LinearRgba, LinearRgba, bool) {
    match result {
        Some(ConversionResult::Cast) => (
            port_color(from_ty).to_linear(),
            port_color(to_ty).to_linear(),
            false,
        ),
        Some(ConversionResult::Risky) => (
            port_color(from_ty).to_linear(),
            port_color(to_ty).to_linear(),
            true,
        ),
        _ => {
            let color = port_color(from_ty).to_linear();
            (color, color, false)
        },
    }
}

/// Where a [`LinkCurve::Bezier`] link's curved middle segment should begin on the *output* side:
/// `start` itself when `other` (the input end) is already clear to this card's right, matching
/// today's plain single-cubic case, or a point on `start`'s own row, just past `own_card`'s right
/// edge, when `other`'s x hasn't cleared `own_card` -- so [`gpu_link`] can add a short straight
/// stub from `start` out to this point (a clean "leave the card, then curve" exit) instead of
/// letting the curve itself try to thread past the card's own header/body to reach `other`.
///
/// Deliberately stays on `start`'s row rather than also detouring past `own_card`'s top/bottom
/// edge -- that guaranteed clearance for any card size, but produced a visibly janky double-bend
/// (a diagonal cut across the canvas, then a sharp corner right at the card) for anything but the
/// simplest geometry. Staying on-row keeps the exit stub short and the curve smooth; it's a
/// practical improvement over the plain single-cubic case rather than an ironclad guarantee for
/// every possible card size/aspect ratio.
fn start_side_corner(start: Vec2, other: Vec2, own_card: Option<Rect>) -> Vec2 {
    let Some(rect) = own_card else { return start };
    if other.x > rect.max.x {
        return start;
    }
    Vec2::new(rect.max.x + CARD_CLEARANCE, start.y)
}

/// The input-side mirror of [`start_side_corner`]: a point on `end`'s own row, just past
/// `own_card`'s *left* edge, used when `other` (the output end) hasn't already cleared this card
/// to its left. See [`start_side_corner`]'s docs for why this stays on-row rather than also
/// detouring past the card's top/bottom edge.
fn end_side_corner(end: Vec2, other: Vec2, own_card: Option<Rect>) -> Vec2 {
    let Some(rect) = own_card else { return end };
    if other.x < rect.min.x {
        return end;
    }
    Vec2::new(rect.min.x - CARD_CLEARANCE, end.y)
}

/// `start`/`end` must always be (output socket, input socket) in that order -- for
/// [`LinkCurve::Bezier`], `start`'s handle always extends rightward and `end`'s always leftward,
/// matching where an output/input socket actually sits on a card (see `port_row`/`port_socket`)
/// regardless of the two points' actual relative screen position. Both call sites (a completed
/// [`Link`], already normalized this way at creation; the in-progress drag preview, normalized
/// against `origin_direction` right before calling this) rely on that ordering.
///
/// `start_card_rect`/`end_card_rect` are each end's *own* owning card's on-screen bounds (`None`
/// if unknown, e.g. the drag preview's cursor end before it has a candidate) -- used only for
/// `LinkCurve::Bezier`, to route `corner_a`/`corner_b` (see [`start_side_corner`]/
/// [`end_side_corner`]) around whichever of the two cards the direct path would otherwise cut
/// through. `LinkCurve::Subway` ignores them; its rectilinear step is unrelated to this routing
/// (see [`LinkCurve`]'s docs -- it's still unaware of any card it might cross).
fn gpu_link(
    start: Vec2,
    end: Vec2,
    start_card_rect: Option<Rect>,
    end_card_rect: Option<Rect>,
    from_card: f32,
    to_card: f32,
    start_color: LinearRgba,
    end_color: LinearRgba,
    warn: bool,
    curve: LinkCurve,
) -> GpuLink {
    // `control_a`/`control_b` mean different things depending on `curve` (see its docs): cubic
    // bezier handles for `Bezier`, or the two corners of a horizontal/vertical/horizontal
    // "subway" step for `Subway` -- the shader picks which interpretation to use from
    // `params.x` (this same `curve`, encoded below). `corner_a`/`corner_b` (see `GpuLink`'s docs)
    // default to `start`/`end` -- a no-op for the shader's routed-path sampling -- for `Subway`
    // and for a `Bezier` link that doesn't need routing.
    let (control_a, control_b, corner_a, corner_b) = match curve {
        LinkCurve::Bezier => {
            let corner_a = start_side_corner(start, end, start_card_rect);
            let corner_b = end_side_corner(end, start, end_card_rect);
            let offset = ((corner_b.x - corner_a.x).abs() * 0.5).clamp(40.0, 200.0);
            (
                corner_a + Vec2::new(offset, 0.0),
                corner_b - Vec2::new(offset, 0.0),
                corner_a,
                corner_b,
            )
        },
        LinkCurve::Subway => {
            let mid_x = (start.x + end.x) * 0.5;
            (
                Vec2::new(mid_x, start.y),
                Vec2::new(mid_x, end.y),
                start,
                end,
            )
        },
    };
    GpuLink {
        start,
        end,
        control_a,
        control_b,
        corner_a,
        corner_b,
        owner_cards: Vec2::new(from_card, to_card),
        start_color,
        end_color,
        params: Vec4::new(curve as u8 as f32, if warn { 1.0 } else { 0.0 }, 3.0, 0.0),
    }
}
