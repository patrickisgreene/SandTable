use bevy::{
    ecs::hierarchy::ChildOf, prelude::*, render::storage::ShaderBuffer, window::PrimaryWindow,
};
use snd_graph::{
    ConversionRegistry, NodeProperties, NodeRegistry, NodeTypePath, PortAnchor, PortDirection,
    port_color,
    types::{ConversionResult, ConversionRules, PortType},
};

use crate::edit::links::{
    GpuLink, Link, LinkCurve, LinkDragState, Links, LinksBackground, LinksMaterial,
};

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
    registry: NodeRegistry,
    conversion_registry: ConversionRegistry,
    window: Query<&Window, With<PrimaryWindow>>,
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
    } = *drag
        && let Ok((_, origin_transform)) = ports.get(origin)
    {
        let origin_card = resolve_card(origin, &parents, &cards);
        let origin_point = origin_transform.translation;

        let (other_point, other_card, start_color, end_color, warn) = match candidate
            .and_then(|c| ports.get(c).ok().map(|p| (c, p)))
        {
            Some((candidate_entity, (candidate_anchor, candidate_transform))) => {
                let (from_ty, to_ty) = if origin_direction == PortDirection::Output {
                    (origin_ty, candidate_anchor.ty)
                } else {
                    (candidate_anchor.ty, origin_ty)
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
        material.extent = window.physical_size().as_vec2();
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

fn build_gpu_link(
    link: Link,
    ports: &Query<(&PortAnchor, &UiGlobalTransform)>,
    parents: &Query<&ChildOf>,
    cards: &Query<(&NodeTypePath, &NodeProperties)>,
    registry: &NodeRegistry,
    conversion: &ConversionRules,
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
    let Some(result) = node.negotiate_type(from_anchor.ty, to_anchor.ty, conversion) else {
        warn!(
            "build_gpu_link: negotiate_type returned None for {:?} -> {:?}",
            from_anchor.ty, to_anchor.ty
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
    from_ty: &PortType,
    to_ty: &PortType,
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

/// `start`/`end` must always be (output socket, input socket) in that order -- for
/// [`LinkCurve::Bezier`], `start`'s handle always extends rightward and `end`'s always leftward,
/// matching where an output/input socket actually sits on a card (see `port_row`/`port_socket`)
/// regardless of the two points' actual relative screen position. Both call sites (a completed
/// [`Link`], already normalized this way at creation; the in-progress drag preview, normalized
/// against `origin_direction` right before calling this) rely on that ordering.
fn gpu_link(
    start: Vec2,
    end: Vec2,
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
    // `params.x` (this same `curve`, encoded below).
    let (control_a, control_b) = match curve {
        LinkCurve::Bezier => {
            let offset = ((end.x - start.x).abs() * 0.5).clamp(40.0, 200.0);
            (start + Vec2::new(offset, 0.0), end - Vec2::new(offset, 0.0))
        },
        LinkCurve::Subway => {
            let mid_x = (start.x + end.x) * 0.5;
            (Vec2::new(mid_x, start.y), Vec2::new(mid_x, end.y))
        },
    };
    GpuLink {
        start,
        end,
        control_a,
        control_b,
        owner_cards: Vec2::new(from_card, to_card),
        start_color,
        end_color,
        params: Vec4::new(curve as u8 as f32, if warn { 1.0 } else { 0.0 }, 3.0, 0.0),
    }
}
