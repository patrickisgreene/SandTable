use bevy::{
    ecs::{
        hierarchy::{ChildOf, Children},
        system::SystemParam,
    },
    feathers::controls::{
        FeathersCheckbox, FeathersNumberInput, NumberFormat, NumberInputValue, UpdateNumberInput,
    },
    prelude::*,
    reflect::{
        GetPath, ReflectRef,
        enums::{DynamicEnum, DynamicVariant},
    },
    text::{EditableText, TextEdit},
    ui::Checked,
    ui_widgets::ValueChange,
};
use smol_str::SmolStr;
use snd_app::core::{WorkspaceHandle, WorkspaceViewedGraph};
use snd_controls::UiType;
use snd_file::{
    GraphRef, RawValue,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::{
    NodeGraphId, NodeProperties, NodeRegistry, NodeTypePath, PlainValue, PortAnchor, PortDefaults,
    apply_meta_name, node_meta_string, port_default_key,
};

use super::{NodeBody, NodePropertyMarker, PortDefaultMarker, node_body};
use crate::edit::{
    links::{Link, LinkCurve, Links},
    persistence::GraphWriter,
};

/// Everything [`respawn_card_body`] needs to walk up to a card, update its [`NodeProperties`],
/// and rebuild its body from the resulting [`NodeSpec`](crate::node::NodeSpec).
#[derive(SystemParam)]
pub(super) struct RespawnContext<'w, 's> {
    parents:      Query<'w, 's, &'static ChildOf>,
    cards: Query<
        'w,
        's,
        (
            &'static NodeTypePath,
            &'static NodeGraphId,
            &'static mut NodeProperties,
        ),
    >,
    children_of:  Query<'w, 's, &'static Children>,
    bodies:       Query<'w, 's, (), With<NodeBody>>,
    port_anchors: Query<'w, 's, &'static PortAnchor>,
    registry:     NodeRegistry<'w>,
    links:        ResMut<'w, Links>,
    commands:     Commands<'w, 's>,
    handle:       Res<'w, WorkspaceHandle>,
    viewed_graph: Res<'w, WorkspaceViewedGraph>,
    files:        Res<'w, Assets<snd_file::SndContents>>,
}

/// Rebuilds `card`'s body from its current [`NodeProperties`], reconstructing a fresh
/// [`NodeSpec`](crate::node::NodeSpec) via [`NodeRegistry::get_descriptor`], folding in its
/// card-level display name from `node_meta` (see [`apply_meta_name`] -- most node types don't
/// have a `name` field and this is a no-op for them), and preserving any link whose port still
/// exists (matched by name) on the new body -- a link to a port that no longer exists (e.g. a
/// variable was renamed or removed) is dropped, same as before this preservation existed. The
/// caller is responsible for having already updated `card`'s `NodeProperties`.
pub(super) fn respawn_card_body(ctx: &mut RespawnContext, card: Entity) -> Option<()> {
    let (type_path, graph_id, properties) = ctx.cards.get(card).ok()?;
    let mut node = ctx.registry.get_descriptor(&type_path.0, &properties.0)?;

    let name = ctx
        .viewed_graph
        .0
        .and_then(|viewed| {
            ctx.files
                .get(&ctx.handle.0)?
                .graph
                .current_revision_state(viewed)
                .ok()
        })
        .and_then(|state| node_meta_string(state.node_meta.get(&graph_id.0), "name"));
    apply_meta_name(&mut *node, name.as_deref());

    let old_body = ctx
        .children_of
        .get(card)
        .ok()
        .and_then(|children| children.iter().find(|&child| ctx.bodies.contains(child)));

    // Capture (this port's name, the peer entity it was linked to, the link's curve, whether
    // this port was the link's `from` side) for every link touching a port under the
    // about-to-be-despawned body, before it's gone.
    let mut preserved: Vec<(SmolStr, Entity, LinkCurve, bool)> = Vec::new();
    if let Some(body) = old_body {
        for port in ctx.children_of.iter_descendants(body) {
            let Ok(anchor) = ctx.port_anchors.get(port) else {
                continue;
            };
            for link in ctx.links.0.iter() {
                if link.from == port {
                    preserved.push((anchor.name.clone(), link.to, link.curve, true));
                } else if link.to == port {
                    preserved.push((anchor.name.clone(), link.from, link.curve, false));
                }
            }
        }
        ctx.commands.entity(body).despawn();
    }

    ctx.commands
        .entity(card)
        .queue_spawn_related_scenes::<Children>(bsn_list![node_body(node.style(), node.ports())]);

    // `queue_spawn_related_scenes` fully spawns the new body (and its port sockets) synchronously
    // within its own deferred command, so queuing this relink pass right after it on the same
    // `Commands` guarantees it runs once those new `PortAnchor` entities actually exist -- Bevy
    // applies a `Commands` queue strictly in FIFO order, each entry running to completion before
    // the next starts.
    if !preserved.is_empty() {
        ctx.commands
            .queue(move |world: &mut World| relink_after_respawn(world, card, preserved));
    }

    Some(())
}

/// Depth-first walk collecting every `PortAnchor` under `root` (inclusive).
fn collect_port_anchors(world: &World, root: Entity) -> Vec<(Entity, PortAnchor)> {
    let mut result = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(anchor) = world.get::<PortAnchor>(entity) {
            result.push((entity, anchor.clone()));
        }
        if let Some(children) = world.get::<Children>(entity) {
            stack.extend(children.iter());
        }
    }
    result
}

/// Re-links `card`'s newly-respawned ports to whatever they were connected to before, by name.
/// If two linked cards both happen to respawn in the same frame, a link between them can be
/// dropped (the peer's own port may not exist yet when this runs for the first of the two) --
/// an accepted edge case rather than something worth cross-frame bookkeeping for.
fn relink_after_respawn(
    world: &mut World,
    card: Entity,
    preserved: Vec<(SmolStr, Entity, LinkCurve, bool)>,
) {
    let new_ports = collect_port_anchors(world, card);

    let mut new_links = Vec::new();
    for (name, peer, curve, this_was_from) in preserved {
        let Some(&(new_port, _)) = new_ports.iter().find(|(_, a)| a.name == name) else {
            continue;
        };
        if world.get::<PortAnchor>(peer).is_none() {
            continue;
        }
        let (from, to) = if this_was_from {
            (new_port, peer)
        } else {
            (peer, new_port)
        };
        new_links.push(Link { from, to, curve });
    }

    if !new_links.is_empty() {
        world.resource_mut::<Links>().0.extend(new_links);
    }
}

/// Walks up from `source` (the control whose value changed) to the nearest ancestor with
/// [`NodeProperties`], reflect-path-sets its `name` field to `value` on the node reconstructed
/// from its current data, re-serializes that back into [`NodeProperties`], and respawns its body
/// (see [`respawn_card_body`]). A `name` with no matching field on this node type is silently
/// dropped -- `path_mut` failing is the only signal available, and every call site below only
/// ever fires for a control this node's own `style()` chose to render in the first place.
fn respawn_body<T: Reflect>(ctx: &mut RespawnContext, source: Entity, name: SmolStr, value: T) {
    let Some(card) = std::iter::once(source)
        .chain(ctx.parents.iter_ancestors(source))
        .find(|&entity| ctx.cards.contains(entity))
    else {
        return;
    };
    let Ok((type_path, _, mut properties)) = ctx.cards.get_mut(card) else {
        return;
    };

    let Some(mut node) = ctx.registry.get_descriptor(&type_path.0, &properties.0) else {
        return;
    };
    match node.path_mut::<T>(name.as_str()) {
        Ok(field) => *field = value,
        Err(err) => {
            warn!("respawn_body: {name:?} has no matching field on this node: {err:?}");
            return;
        },
    }
    properties.0 = ctx.registry.to_node_data(&*node);

    respawn_card_body(ctx, card);
}

/// Same reflect-path-set/re-serialize as [`respawn_body`], but skips the respawn: a numeric
/// field's value never changes a node's own shape (unlike an `enum_select`'s chosen variant), and
/// unlike `FeathersTextInput`, `FeathersNumberInput` emits a `ValueChange` on *every keystroke*
/// (bevy_feathers' `number_input_on_text_change`), not just on commit -- respawning on each one
/// would despawn the very input being typed into and drop focus after each character, the same
/// trap [`sync_text_property`]'s doc comment already covers for plain text fields.
fn update_numeric_property<T: Reflect>(
    ctx: &mut RespawnContext,
    source: Entity,
    name: SmolStr,
    value: T,
) {
    let Some(card) = std::iter::once(source)
        .chain(ctx.parents.iter_ancestors(source))
        .find(|&entity| ctx.cards.contains(entity))
    else {
        return;
    };
    let Ok((type_path, _, mut properties)) = ctx.cards.get_mut(card) else {
        return;
    };

    let Some(mut node) = ctx.registry.get_descriptor(&type_path.0, &properties.0) else {
        return;
    };
    match node.path_mut::<T>(name.as_str()) {
        Ok(field) => *field = value,
        Err(err) => {
            warn!("update_numeric_property: {name:?} has no matching field on this node: {err:?}");
            return;
        },
    }
    properties.0 = ctx.registry.to_node_data(&*node);
}

/// Rebuilds `event.entity`'s card body from whatever its [`NodeProperties`] currently say.
/// Deliberately an event rather than an exported [`RespawnContext`] -- a caller that mutates a
/// card's `NodeProperties` directly (such as reflected variable-node synchronization)
/// already holds `&mut NodeProperties` itself and couldn't also take `RespawnContext`'s own
/// conflicting mutable query on the same component.
#[derive(Clone, EntityEvent)]
pub struct RespawnNodeBody {
    pub entity: Entity,
}

pub(super) fn on_respawn_node_body(event: On<RespawnNodeBody>, mut ctx: RespawnContext) {
    respawn_card_body(&mut ctx, event.entity);
}

/// Reacts to any [`FeathersTextInput`](bevy::feathers::controls::FeathersTextInput) (or other
/// `ValueChange<String>` source) tagged [`NodePropertyMarker`] -- this is also how
/// [`crate::widgets::enum_select`] reports a chosen variant, so the target field might be a
/// genuine `String` or a unit-variant enum addressed by its variant name; see
/// [`respawn_string_body`] for why that needs its own path rather than [`respawn_body`]'s.
pub(super) fn on_string_property_changed(
    change: On<ValueChange<String>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    respawn_string_body(
        &mut ctx,
        change.source,
        marker.0.clone(),
        change.value.clone(),
    );
}

/// Same card lookup/reconstruct/reserialize/respawn flow as [`respawn_body`], but for a
/// `ValueChange<String>`: unlike [`respawn_body`]'s remaining caller (a `Checkbox`, always
/// backed by a genuinely-boolean field), a `String` value can't be reflect-path-set directly onto
/// an enum field (an `enum_select` control reports its chosen variant this way, e.g.
/// `nodes::Constant::kind` or `nodes::SubgraphInput::ty`) -- `path_mut::<String>` would find the
/// field but fail to downcast it. So this checks the field's own reflected shape first: an enum
/// field gets a [`DynamicEnum`] naming the chosen unit variant applied onto it (the same
/// mechanism `bevy_reflect`'s own scene/serde deserialization uses to construct enum values
/// generically); anything else is assumed to be a genuine `String` field and set directly.
fn respawn_string_body(ctx: &mut RespawnContext, source: Entity, name: SmolStr, value: String) {
    let Some(card) = std::iter::once(source)
        .chain(ctx.parents.iter_ancestors(source))
        .find(|&entity| ctx.cards.contains(entity))
    else {
        return;
    };
    let Ok((type_path, _, mut properties)) = ctx.cards.get_mut(card) else {
        return;
    };

    let Some(mut node) = ctx.registry.get_descriptor(&type_path.0, &properties.0) else {
        return;
    };
    let field = match node.reflect_path_mut(name.as_str()) {
        Ok(field) => field,
        Err(err) => {
            warn!("respawn_string_body: {name:?} has no matching field on this node: {err:?}");
            return;
        },
    };
    let applied = if matches!(field.reflect_ref(), ReflectRef::Enum(_)) {
        field.try_apply(&DynamicEnum::new(value, DynamicVariant::Unit))
    } else {
        field.try_apply(&value)
    };
    if let Err(err) = applied {
        warn!("respawn_string_body: failed to apply {name:?}: {err:?}");
        return;
    }
    properties.0 = ctx.registry.to_node_data(&*node);

    respawn_card_body(ctx, card);
}

/// Reacts to a [`FeathersNumberInput`](bevy::feathers::controls::FeathersNumberInput) with
/// `NumberFormat::F32`, tagged [`NodePropertyMarker`].
pub(super) fn on_f32_property_changed(
    change: On<ValueChange<f32>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    update_numeric_property(&mut ctx, change.source, marker.0.clone(), change.value);
}

/// Reacts to a [`FeathersNumberInput`](bevy::feathers::controls::FeathersNumberInput) with
/// `NumberFormat::F64`, tagged [`NodePropertyMarker`].
pub(super) fn on_f64_property_changed(
    change: On<ValueChange<f64>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    update_numeric_property(&mut ctx, change.source, marker.0.clone(), change.value);
}

/// Reacts to a [`FeathersNumberInput`](bevy::feathers::controls::FeathersNumberInput) with
/// `NumberFormat::I32`, tagged [`NodePropertyMarker`].
pub(super) fn on_i32_property_changed(
    change: On<ValueChange<i32>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    update_numeric_property(&mut ctx, change.source, marker.0.clone(), change.value);
}

/// Reacts to a [`FeathersNumberInput`](bevy::feathers::controls::FeathersNumberInput) with
/// `NumberFormat::I64`, tagged [`NodePropertyMarker`].
pub(super) fn on_i64_property_changed(
    change: On<ValueChange<i64>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    update_numeric_property(&mut ctx, change.source, marker.0.clone(), change.value);
}

/// Reacts to a [`FeathersCheckbox`](bevy::feathers::controls::FeathersCheckbox), tagged
/// [`NodePropertyMarker`].
pub(super) fn on_bool_property_changed(
    change: On<ValueChange<bool>>,
    markers: Query<&NodePropertyMarker>,
    mut ctx: RespawnContext,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    respawn_body(&mut ctx, change.source, marker.0.clone(), change.value);
}

/// Seeds a freshly-spawned [`NodePropertyMarker`]-tagged text input with its field's current
/// value -- `type_input_marked`'s `FeathersTextInput` has no initial-value prop (see
/// `widgets::types::text_input`), so a fresh spawn (on load, or any [`respawn_card_body`]) starts
/// empty regardless of what's actually stored. Runs once the marker's spawn commands are applied
/// (`Added<NodePropertyMarker>`). Queues a select-all-then-insert edit on the descendant's
/// existing `EditableText` rather than replacing the component outright -- replacing it rebuilds
/// the inner `parley::PlainEditor` from scratch, resetting its layout generation counter, which
/// can collide with the already-recorded `EditableTextGeneration` and cause `bevy_ui`'s
/// `update_editable_text_layout` to skip rebuilding `TextLayoutInfo.glyphs` for the seeded text.
/// Must run before [`sync_text_property`] in the same frame -- once seeded, that system's own
/// `if *field == value` check naturally no-ops instead of reading the pre-seed empty buffer as a
/// user edit.
pub(super) fn seed_text_property(
    inputs: Query<(Entity, &NodePropertyMarker), (Added<NodePropertyMarker>, With<EditableText>)>,
    parents: Query<&ChildOf>,
    cards: Query<(&NodeTypePath, &NodeProperties)>,
    mut texts: Query<&mut EditableText>,
    registry: NodeRegistry,
) {
    for (entity, marker) in &inputs {
        let Some(card) = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find(|&candidate| cards.contains(candidate))
        else {
            continue;
        };
        let Ok((type_path, properties)) = cards.get(card) else {
            continue;
        };
        let Some(node) = registry.get_descriptor(&type_path.0, &properties.0) else {
            continue;
        };
        let Ok(value) = node.path::<String>(marker.0.as_str()) else {
            continue;
        };
        if let Ok(mut text) = texts.get_mut(entity) {
            text.queue_edit(TextEdit::SelectAll);
            text.queue_edit(TextEdit::Insert(value.clone().into()));
        }
    }
}

/// Seeds a freshly-spawned [`NodePropertyMarker`]-tagged [`FeathersNumberInput`] with its field's
/// current value -- `FeathersNumberInput` has no initial-value scene prop; per its own doc
/// comment, the app is responsible for synchronizing the displayed value by triggering an
/// [`UpdateNumberInput`] entity event, and nothing in this codebase ever did, so a fresh spawn (on
/// load, or any [`respawn_card_body`]) started blank regardless of what's actually stored. Runs
/// once the marker's spawn commands are applied (`Added<NodePropertyMarker>`); dispatches on the
/// control's own [`NumberFormat`] component (set from `type_input`/`inline_field`'s
/// `number_format` prop) to know which reflected numeric type to read.
pub(super) fn seed_numeric_property(
    inputs: Query<
        (Entity, &NodePropertyMarker, &NumberFormat),
        (Added<NodePropertyMarker>, With<FeathersNumberInput>),
    >,
    parents: Query<&ChildOf>,
    cards: Query<(&NodeTypePath, &NodeProperties)>,
    registry: NodeRegistry,
    mut commands: Commands,
) {
    for (entity, marker, format) in &inputs {
        let Some(card) = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find(|&candidate| cards.contains(candidate))
        else {
            continue;
        };
        let Ok((type_path, properties)) = cards.get(card) else {
            continue;
        };
        let Some(node) = registry.get_descriptor(&type_path.0, &properties.0) else {
            continue;
        };
        let value = match format {
            NumberFormat::F32 => node
                .path::<f32>(marker.0.as_str())
                .ok()
                .map(|v| NumberInputValue::F32(*v)),
            NumberFormat::F64 => node
                .path::<f64>(marker.0.as_str())
                .ok()
                .map(|v| NumberInputValue::F64(*v)),
            NumberFormat::I32 => node
                .path::<i32>(marker.0.as_str())
                .ok()
                .map(|v| NumberInputValue::I32(*v)),
            NumberFormat::I64 => node
                .path::<i64>(marker.0.as_str())
                .ok()
                .map(|v| NumberInputValue::I64(*v)),
        };
        let Some(value) = value else {
            continue;
        };
        commands.trigger(UpdateNumberInput { entity, value });
    }
}

/// Walks up from `entity` to the nearest ancestor card and reads its [`PortDefaults`] -- shared by
/// every `seed_port_default_*`/`on_port_default_*_changed` below, none of which need anything else
/// about the card (unlike the `NodePropertyMarker` observers, which reflect into `NodeProperties`
/// and so need the card's `NodeTypePath` too).
fn ancestor_port_defaults<'a>(
    entity: Entity,
    parents: &Query<&ChildOf>,
    cards: &'a Query<&PortDefaults>,
) -> Option<(Entity, &'a PortDefaults)> {
    let card = std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find(|&candidate| cards.contains(candidate))?;
    Some((card, cards.get(card).ok()?))
}

/// Seeds a freshly-spawned [`PortDefaultMarker`]-tagged text input with its port's stored literal
/// -- same "no initial-value scene prop" gap [`seed_text_property`] works around, just sourced
/// from the card's [`PortDefaults`] instead of reflecting [`NodeProperties`]. A `Path`-typed
/// default renders via its `Display` impl (lossy for non-UTF-8 paths, same as every other path
/// display in this app); nothing else is text-representable here since `Type::is_literal`'s other
/// members either can't reach a `FeathersTextInput` at all or aren't stored as `String`/`Path`.
pub(super) fn seed_port_default_text(
    inputs: Query<(Entity, &PortDefaultMarker), (Added<PortDefaultMarker>, With<EditableText>)>,
    parents: Query<&ChildOf>,
    cards: Query<&PortDefaults>,
    mut texts: Query<&mut EditableText>,
) {
    for (entity, marker) in &inputs {
        let Some((_, defaults)) = ancestor_port_defaults(entity, &parents, &cards) else {
            continue;
        };
        let Some(value) =
            defaults.0.get(marker.port.as_str()).and_then(
                |value| match PlainValue::from_raw_value(value) {
                    Some(PlainValue::String(text)) => Some(text),
                    Some(PlainValue::Path(path)) => Some(path.display().to_string()),
                    _ => value
                        .as_str()
                        .map(str::to_string)
                        .or_else(|| value.as_path().map(|p| p.display().to_string()))
                        .or_else(|| {
                            GraphRef::from_raw_value(value).map(|reference| reference.0.to_string())
                        }),
                },
            )
        else {
            continue;
        };
        if let Ok(mut text) = texts.get_mut(entity) {
            text.queue_edit(TextEdit::SelectAll);
            text.queue_edit(TextEdit::Insert(value.into()));
        }
    }
}

/// Seeds a freshly-spawned [`PortDefaultMarker`]-tagged [`FeathersNumberInput`] with its port's
/// stored literal, or `0`/`0.0` if it's never been set -- same reasoning as
/// [`seed_numeric_property`], sourced from [`PortDefaults`] instead of reflection. `U64`-typed
/// ports share `I64`'s `NumberFormat` (there's no unsigned format -- see `number_format_for`).
pub(super) fn seed_port_default_numeric(
    inputs: Query<
        (Entity, &PortDefaultMarker, &NumberFormat),
        (Added<PortDefaultMarker>, With<FeathersNumberInput>),
    >,
    parents: Query<&ChildOf>,
    cards: Query<&PortDefaults>,
    mut commands: Commands,
) {
    for (entity, marker, format) in &inputs {
        let stored = ancestor_port_defaults(entity, &parents, &cards)
            .and_then(|(_, defaults)| defaults.0.get(marker.port.as_str()));
        let value = match format {
            NumberFormat::F32 => NumberInputValue::F32(
                stored
                    .and_then(|raw| match PlainValue::from_raw_value(raw) {
                        Some(PlainValue::Float(value)) => Some(value),
                        _ => raw.as_f32(),
                    })
                    .unwrap_or(0.0),
            ),
            NumberFormat::F64 => NumberInputValue::F64(
                stored
                    .and_then(|raw| match PlainValue::from_raw_value(raw) {
                        Some(PlainValue::Double(value)) => Some(value),
                        _ => raw.as_f64(),
                    })
                    .unwrap_or(0.0),
            ),
            NumberFormat::I32 => NumberInputValue::I32(
                stored
                    .and_then(|raw| match PlainValue::from_raw_value(raw) {
                        Some(PlainValue::Int(value)) => Some(value),
                        Some(PlainValue::Uint(value)) => Some(value as i32),
                        _ => raw
                            .as_i32()
                            .or_else(|| raw.as_u32().map(|value| value as i32)),
                    })
                    .unwrap_or(0),
            ),
            NumberFormat::I64 => NumberInputValue::I64(
                stored
                    .and_then(|raw| match PlainValue::from_raw_value(raw) {
                        Some(PlainValue::Int64(value)) => Some(value),
                        Some(PlainValue::Uint64(value)) => Some(value as i64),
                        _ => raw.as_i64(),
                    })
                    .unwrap_or(0),
            ),
        };
        commands.trigger(UpdateNumberInput { entity, value });
    }
}

/// Seeds a freshly-spawned [`PortDefaultMarker`]-tagged [`FeathersCheckbox`] with its port's
/// stored literal -- unlike text/numeric, a checkbox's `Checked` state has no "no scene prop"
/// gap to work around; this exists purely because `widgets::compact_checkbox` can't know the
/// stored value at scene-build time the way e.g. `nodes::shape_constant::is_3d_checkbox` can
/// (that one reads `self.is_3d` directly off the already-reconstructed node; a port default lives
/// outside any node's own reflected struct -- see [`PortDefaults`]'s docs).
pub(super) fn seed_port_default_bool(
    inputs: Query<(Entity, &PortDefaultMarker), (Added<PortDefaultMarker>, With<FeathersCheckbox>)>,
    parents: Query<&ChildOf>,
    cards: Query<&PortDefaults>,
    mut commands: Commands,
) {
    for (entity, marker) in &inputs {
        let checked = ancestor_port_defaults(entity, &parents, &cards)
            .and_then(|(_, defaults)| defaults.0.get(marker.port.as_str()))
            .and_then(|raw| match PlainValue::from_raw_value(raw) {
                Some(PlainValue::Bool(value)) => Some(value),
                _ => raw.as_bool(),
            })
            .unwrap_or(false);
        if checked {
            commands.entity(entity).insert(Checked);
        }
    }
}

/// Keeps a plain text field's reflected string property in sync with what's actually typed.
/// `FeathersTextInput` emits no `ValueChange<String>` in this Bevy version -- typing only mutates
/// its own `EditableText` buffer directly (see `widgets::variables::sync::sync_variable_text_values`
/// for the identical constraint on variable rows) -- so this polls that buffer every frame instead
/// of reacting to an event, the way every other `NodePropertyMarker`-tagged control here does.
///
/// Deliberately does **not** respawn the card body the way [`respawn_body`]'s other callers do: a
/// text field's own shape never changes when its text does, and respawning on every keystroke
/// would despawn the very input the user is typing into, dropping focus after each character.
pub(super) fn sync_text_property(
    inputs: Query<(Entity, Ref<EditableText>)>,
    markers: Query<&NodePropertyMarker>,
    parents: Query<&ChildOf>,
    mut cards: Query<(&NodeTypePath, &mut NodeProperties)>,
    registry: NodeRegistry,
) {
    for (entity, text) in &inputs {
        if !text.is_changed() {
            continue;
        }
        let Ok(marker) = markers.get(entity) else {
            continue;
        };
        let Some(card) = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find(|&candidate| cards.contains(candidate))
        else {
            continue;
        };
        let Ok((type_path, mut properties)) = cards.get_mut(card) else {
            continue;
        };
        let Some(mut node) = registry.get_descriptor(&type_path.0, &properties.0) else {
            continue;
        };

        let value: String = text.value().into_iter().collect();
        match node.path_mut::<String>(marker.0.as_str()) {
            Ok(field) => {
                if *field == value {
                    continue;
                }
                *field = value;
            },
            Err(err) => {
                warn!(
                    "sync_text_property: {:?} has no matching field on this node: {err:?}",
                    marker.0
                );
                continue;
            },
        }
        properties.0 = registry.to_node_data(&*node);
    }
}

/// Walks up from `entity` to the nearest ancestor card, writes `value` into its [`PortDefaults`]
/// under `port`, and persists the same key/value into `node_meta` (see
/// [`snd_graph::port_default_key`]) via `writer` -- shared by every `on_port_default_*_changed`/
/// [`sync_port_default_text`] below. Never respawns: unlike a `NodePropertyMarker` edit, a port
/// default can't change a node's own shape (it lives entirely outside the node's own reflected
/// struct -- see [`PortDefaults`]'s docs), so there's no card body to rebuild.
fn write_port_default(
    entity: Entity,
    parents: &Query<&ChildOf>,
    cards: &mut Query<(&NodeGraphId, &mut PortDefaults)>,
    writer: &mut GraphWriter,
    port: &str,
    value: RawValue,
) {
    let Some(card) = std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find(|&candidate| cards.contains(candidate))
    else {
        return;
    };
    let Ok((graph_id, mut defaults)) = cards.get_mut(card) else {
        return;
    };
    defaults.0.insert(port.into(), value.clone());

    let mut ops = GraphEditOperations::new();
    ops.push(GraphEdit::UpdateNodeMeta(
        graph_id.0,
        port_default_key(port),
        value,
    ));
    writer.revise(ops);
}

/// Reacts to a [`FeathersNumberInput`] with `NumberFormat::F32`, tagged [`PortDefaultMarker`] --
/// the [`PortDefaults`] counterpart of [`on_f32_property_changed`]. `F32` is the only literal type
/// mapped to this `NumberFormat` (see `number_format_for`), so `marker.ty` never needs consulting.
pub(super) fn on_port_default_f32_changed(
    change: On<ValueChange<f32>>,
    markers: Query<&PortDefaultMarker>,
    parents: Query<&ChildOf>,
    mut cards: Query<(&NodeGraphId, &mut PortDefaults)>,
    mut writer: GraphWriter,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    write_port_default(
        change.source,
        &parents,
        &mut cards,
        &mut writer,
        marker.port.as_str(),
        PlainValue::Float(change.value).to_raw_value(),
    );
}

/// The `NumberFormat::F64` counterpart of [`on_port_default_f32_changed`] -- `F64` is likewise the
/// only literal type mapped to this format.
pub(super) fn on_port_default_f64_changed(
    change: On<ValueChange<f64>>,
    markers: Query<&PortDefaultMarker>,
    parents: Query<&ChildOf>,
    mut cards: Query<(&NodeGraphId, &mut PortDefaults)>,
    mut writer: GraphWriter,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    write_port_default(
        change.source,
        &parents,
        &mut cards,
        &mut writer,
        marker.port.as_str(),
        PlainValue::Double(change.value).to_raw_value(),
    );
}

/// The `NumberFormat::I32` counterpart of [`on_port_default_f32_changed`] -- unlike `F32`/`F64`,
/// both `U32` and `I32` share this format (there's no unsigned `NumberFormat`), so `marker.ty`
/// picks the right `RawValue` constructor, mirroring `nodes::constant::ConstantKind::U32`'s own
/// `int_value as u32` cast.
pub(super) fn on_port_default_i32_changed(
    change: On<ValueChange<i32>>,
    markers: Query<&PortDefaultMarker>,
    parents: Query<&ChildOf>,
    mut cards: Query<(&NodeGraphId, &mut PortDefaults)>,
    mut writer: GraphWriter,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    let value = if marker.ty == UiType::U32 {
        PlainValue::Uint(change.value as u32).to_raw_value()
    } else {
        PlainValue::Int(change.value).to_raw_value()
    };
    write_port_default(
        change.source,
        &parents,
        &mut cards,
        &mut writer,
        marker.port.as_str(),
        value,
    );
}

/// The `NumberFormat::I64` counterpart of [`on_port_default_f32_changed`] -- `U64` and `I64` both
/// share this signed editor format, so `marker.ty` selects the corresponding runtime value. The UI
/// still cannot enter a `U64` value above `i64::MAX` because the underlying control is signed.
pub(super) fn on_port_default_i64_changed(
    change: On<ValueChange<i64>>,
    markers: Query<&PortDefaultMarker>,
    parents: Query<&ChildOf>,
    mut cards: Query<(&NodeGraphId, &mut PortDefaults)>,
    mut writer: GraphWriter,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    write_port_default(
        change.source,
        &parents,
        &mut cards,
        &mut writer,
        marker.port.as_str(),
        if marker.ty == UiType::U64 {
            PlainValue::Uint64(change.value as u64).to_raw_value()
        } else {
            PlainValue::Int64(change.value).to_raw_value()
        },
    );
}

/// Reacts to a [`FeathersCheckbox`], tagged [`PortDefaultMarker`] -- the [`PortDefaults`]
/// counterpart of [`on_bool_property_changed`]. Doesn't touch `Checked` itself: `checkbox_self_update`
/// (attached alongside this observer in `widgets::compact_checkbox`) already toggled it before this
/// runs, and a port default never needs the body-respawn `on_bool_property_changed` uses to keep
/// its own `Checked` in sync after a reflected-field change.
pub(super) fn on_port_default_bool_changed(
    change: On<ValueChange<bool>>,
    markers: Query<&PortDefaultMarker>,
    parents: Query<&ChildOf>,
    mut cards: Query<(&NodeGraphId, &mut PortDefaults)>,
    mut writer: GraphWriter,
) {
    let Ok(marker) = markers.get(change.source) else {
        return;
    };
    write_port_default(
        change.source,
        &parents,
        &mut cards,
        &mut writer,
        marker.port.as_str(),
        PlainValue::Bool(change.value).to_raw_value(),
    );
}

/// The [`PortDefaults`] counterpart of [`sync_text_property`] -- same "`FeathersTextInput` emits
/// no `ValueChange<String>`" polling constraint, keyed on [`PortDefaultMarker`] instead of
/// [`NodePropertyMarker`]. `marker.ty` picks `PlainValue::Path` vs `PlainValue::String` --
/// `String`/`Json`/`Ron` all share the same plain-text runtime representation.
pub(super) fn sync_port_default_text(
    inputs: Query<(Entity, Ref<EditableText>)>,
    markers: Query<&PortDefaultMarker>,
    parents: Query<&ChildOf>,
    mut cards: Query<(&NodeGraphId, &mut PortDefaults)>,
    mut writer: GraphWriter,
) {
    for (entity, text) in &inputs {
        if !text.is_changed() {
            continue;
        }
        let Ok(marker) = markers.get(entity) else {
            continue;
        };
        let text_value: String = text.value().into_iter().collect();
        let value = match marker.ty {
            UiType::Path => PlainValue::Path(text_value.into()).to_raw_value(),
            UiType::GraphRef => {
                let Ok(id) = uuid::Uuid::parse_str(&text_value) else {
                    continue;
                };
                GraphRef(id).to_raw_value()
            },
            _ => PlainValue::String(text_value).to_raw_value(),
        };

        // Skip the write if nothing actually changed -- mirrors `sync_text_property`'s own
        // `if *field == value` guard, avoiding a `GraphWriter::revise` on every frame a card with
        // an unlinked text port simply exists.
        let already_current = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find_map(|candidate| cards.get(candidate).ok())
            .is_some_and(|(_, defaults)| defaults.0.get(marker.port.as_str()) == Some(&value));
        if already_current {
            continue;
        }

        write_port_default(
            entity,
            &parents,
            &mut cards,
            &mut writer,
            marker.port.as_str(),
            value,
        );
    }
}
