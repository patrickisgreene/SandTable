use bevy::{
    color::palettes::tailwind,
    ecs::hierarchy::ChildOf,
    platform::collections::{HashMap, HashSet},
    prelude::*,
};
use snd_exec::{ExecutionState, GraphValidation, NodeExecStatus};
use snd_graph::NodeGraphId;

use super::{
    OUTLINE_OFFSET, OVERLAY_MARGIN, RING_THICKNESS, RUNNING_OUTLINE_OFFSET, RUNNING_OVERLAY_MARGIN,
    TERMINAL_OUTLINE_OFFSET, TERMINAL_OVERLAY_MARGIN, TargetKind, TargetOutlineMaterial,
};
use crate::elements::node::CARD_CORNER_RADIUS;

/// Marks the ring overlay child [`attach_target_ring`] spawns under a targeted node card --
/// [`sync_ring_materials`] uses this (alongside [`RunningRingOverlay`]) to find it and keep its
/// `half_size` current as the card's own size changes (e.g. a resizable card, see
/// `widgets::node::resize`).
#[derive(Component, Clone, Copy, Default)]
pub struct TargetRingOverlay;

/// Marks the yellow "running" ring overlay [`sync_running_status_rings`] spawns under whichever
/// node card(s) [`ExecutionState::node_status`] currently says are [`NodeExecStatus::Running`] --
/// the execution-status counterpart to [`TargetRingOverlay`]'s push/pull rings. Sits concentric
/// with, but just outside, a `TargetRingOverlay` (see [`super::RUNNING_OUTLINE_OFFSET`]) so both
/// can be visible on the same card at once.
#[derive(Component, Clone, Copy, Default)]
pub struct RunningRingOverlay;

/// Marks the red "failed" ring overlay [`sync_failed_status_rings`] spawns under whichever node
/// card(s) [`ExecutionState::node_status`] currently says are [`NodeExecStatus::Failed`] -- the
/// counterpart of [`RunningRingOverlay`] for a node's terminal state instead of its in-flight one.
#[derive(Component, Clone, Copy, Default)]
pub struct FailedRingOverlay;

/// Marks the green "succeeded" ring overlay [`sync_succeeded_status_rings`] spawns under whichever
/// node card(s) [`ExecutionState::node_status`] currently says are [`NodeExecStatus::Done`] -- the
/// counterpart of [`FailedRingOverlay`] for the other terminal outcome. Mutually exclusive with it
/// per node (a node is never both `Done` and `Failed` at once), so the two share the same ring
/// layer (see [`super::TERMINAL_OUTLINE_OFFSET`]) rather than stacking.
#[derive(Component, Clone, Copy, Default)]
pub struct SucceededRingOverlay;

/// Attaches (or replaces) the animated purple target ring on `card`, directioned for `kind` --
/// the actual effect behind a node context menu's "Push target"/"Pull target" rows (see
/// `editor::commands::{PushTarget, PullTarget}`). Also records `kind` as a live [`TargetKind`]
/// component on `card`, so it's queryable without going back through the CRDT's persisted
/// `node_meta["target_kind"]` (see `editor::commands::RunTarget`). Doesn't enforce "only one
/// push/pull target at a time" globally -- it only ever touches `card` itself, replacing whatever
/// ring/component it already had (if any) so repeated clicks don't stack overlays or leave a
/// stale `TargetKind` behind.
/// Despawns all execution-status ring overlays (running, failed, succeeded) when entering
/// [`RunningState::Edit`]. The purple [`TargetRingOverlay`] push/pull rings are intentionally
/// left alone -- they represent the user's explicit target selection, not run progress.
pub(super) fn despawn_status_rings_on_edit(
    mut commands: Commands,
    running: Query<Entity, With<RunningRingOverlay>>,
    failed: Query<Entity, With<FailedRingOverlay>>,
    succeeded: Query<Entity, With<SucceededRingOverlay>>,
) {
    for entity in running.iter().chain(failed.iter()).chain(succeeded.iter()) {
        commands.entity(entity).despawn();
    }
}

pub fn attach_target_ring(world: &mut World, card: Entity, kind: TargetKind) {
    if let Ok(mut card_entity) = world.get_entity_mut(card) {
        card_entity.insert(kind);
    }

    let existing: Vec<Entity> = world
        .query_filtered::<(Entity, &ChildOf), With<TargetRingOverlay>>()
        .iter(world)
        .filter_map(|(entity, child_of)| (child_of.parent() == card).then_some(entity))
        .collect();
    for overlay in existing {
        if let Ok(entity) = world.get_entity_mut(overlay) {
            entity.despawn();
        }
    }

    let half_size = world
        .get::<ComputedNode>(card)
        .map(ComputedNode::size)
        .unwrap_or_default()
        / 2.0;

    let handle = world
        .resource_mut::<Assets<TargetOutlineMaterial>>()
        .add(TargetOutlineMaterial {
            half_size,
            corner_radius: CARD_CORNER_RADIUS,
            outline_offset: OUTLINE_OFFSET,
            ring_thickness: RING_THICKNESS,
            wave_speed: 5.0,
            wave_repeats: 25.0,
            direction: kind.direction(),
            base_color: tailwind::PURPLE_500.into(),
            wave_color: tailwind::PURPLE_900.into(),
        });

    let Ok(mut card_entity) = world.get_entity_mut(card) else {
        return;
    };
    card_entity.with_children(|parent| {
        parent.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(-OVERLAY_MARGIN),
                right: px(-OVERLAY_MARGIN),
                top: px(-OVERLAY_MARGIN),
                bottom: px(-OVERLAY_MARGIN),
                ..default()
            },
            Pickable::IGNORE,
            // Behind this card's own content (default `ZIndex(0)`, including the `NodeLinksOverlay`
            // strips nested in its body -- see `widgets::node::NodeLinksOverlay`'s docs) so a link
            // curve emerging from a port stays visible on top of the ring instead of the ring
            // painting over it. Local `ZIndex`, not `GlobalZIndex`: this should only reorder among
            // this card's own siblings, not against every other card's rings in the whole app.
            ZIndex(-1),
            TargetRingOverlay,
            MaterialNode(handle),
        ));
    });
}

/// Keeps every ring overlay's (a [`TargetRingOverlay`] or a [`RunningRingOverlay`] alike -- both
/// are just a `MaterialNode<TargetOutlineMaterial>` child of the card they decorate) `half_size`
/// current with its own card's actual size -- needed since a resizable card (see
/// `widgets::node::resize`) can change size after [`attach_target_ring`]/[`sync_running_status_rings`]
/// already set it once. Must run after `UiSystems::Layout` to read this frame's `ComputedNode`.
pub(super) fn sync_ring_materials(
    overlays: Query<(&MaterialNode<TargetOutlineMaterial>, &ChildOf)>,
    cards: Query<&ComputedNode>,
    mut materials: ResMut<Assets<TargetOutlineMaterial>>,
) {
    for (handle, child_of) in &overlays {
        let Ok(card) = cards.get(child_of.parent()) else {
            continue;
        };
        let Some(mut material) = materials.get_mut(handle.id()) else {
            continue;
        };
        material.half_size = card.size() / 2.0;
    }
}

/// Reconciles every [`RunningRingOverlay`] against [`ExecutionState::node_status`] each time it
/// changes: spawns one on a card that just started running and doesn't have one yet, despawns one
/// on a card that's no longer running. Unlike [`attach_target_ring`] (a one-off action triggered by
/// a context-menu click), this runs continuously while a run is in progress -- a node's
/// running/not-running state changes on its own as the Phase 2 scheduler works through a run, not
/// from user input.
///
/// Uses `&mut World` (exclusive system) rather than deferred `Commands` so ring entities are
/// created **immediately** in the hierarchy. This is critical: `attach_target_ring` works because
/// it also uses `&mut World` synchronously, meaning its ring entities exist before
/// `UiSystems::Stack` builds the render stack and `ComputedStackIndex` is assigned. Deferred
/// `Commands` cannot guarantee this -- even explicit `ApplyDeferred` scheduling may not flush
/// before the stack system, leaving rings without a proper `ComputedStackIndex` and causing them
/// to render above link overlays despite carrying `ZIndex(-1)`.
pub(super) fn sync_running_status_rings(world: &mut World) {
    let node_status = world.resource::<ExecutionState>().node_status.clone();

    let running =
        |entity: Entity| matches!(node_status.get(&entity), Some(NodeExecStatus::Running));

    let existing: Vec<(Entity, Entity)> = world
        .query_filtered::<(Entity, &ChildOf), With<RunningRingOverlay>>()
        .iter(world)
        .map(|(entity, child_of)| (entity, child_of.parent()))
        .collect();

    let mut already_ringed: HashSet<Entity> = HashSet::default();
    for (overlay, card) in existing {
        if running(card) {
            already_ringed.insert(card);
        } else if let Ok(entity) = world.get_entity_mut(overlay) {
            entity.despawn();
        }
    }

    let newly_running: Vec<Entity> = node_status
        .iter()
        .filter_map(|(&entity, status)| {
            (matches!(status, NodeExecStatus::Running) && !already_ringed.contains(&entity))
                .then_some(entity)
        })
        .collect();

    for card in newly_running {
        let half_size = world
            .get::<ComputedNode>(card)
            .map(ComputedNode::size)
            .unwrap_or_default()
            / 2.0;
        let handle =
            world
                .resource_mut::<Assets<TargetOutlineMaterial>>()
                .add(TargetOutlineMaterial {
                    half_size,
                    corner_radius: CARD_CORNER_RADIUS,
                    outline_offset: RUNNING_OUTLINE_OFFSET,
                    ring_thickness: RING_THICKNESS,
                    wave_speed: 5.0,
                    wave_repeats: 25.0,
                    direction: 1.0,
                    base_color: tailwind::YELLOW_400.into(),
                    wave_color: tailwind::YELLOW_700.into(),
                });

        let Ok(mut card_entity) = world.get_entity_mut(card) else {
            continue;
        };
        card_entity.with_children(|parent| {
            parent.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-RUNNING_OVERLAY_MARGIN),
                    right: px(-RUNNING_OVERLAY_MARGIN),
                    top: px(-RUNNING_OVERLAY_MARGIN),
                    bottom: px(-RUNNING_OVERLAY_MARGIN),
                    ..default()
                },
                Pickable::IGNORE,
                // See `attach_target_ring`'s matching `ZIndex(-1)` for why -- keeps this ring
                // behind the card's own content (link overlay strips included) instead of
                // painting over a link curve at the port it's attached to.
                ZIndex(-1),
                RunningRingOverlay,
                MaterialNode(handle),
            ));
        });
    }
}

/// Reconciles every [`FailedRingOverlay`] against [`ExecutionState::node_status`] each time it
/// changes -- same shape as [`sync_running_status_rings`], but for [`NodeExecStatus::Failed`]
/// instead of `Running`. A failed node's ring stays up after the run ends (nothing clears
/// `node_status` until the next `RunTarget`), so it keeps marking the broken node until you run
/// again.
pub(super) fn sync_failed_status_rings(world: &mut World) {
    let node_status = world.resource::<ExecutionState>().node_status.clone();

    let failed =
        |entity: Entity| matches!(node_status.get(&entity), Some(NodeExecStatus::Failed(_)));

    let existing: Vec<(Entity, Entity)> = world
        .query_filtered::<(Entity, &ChildOf), With<FailedRingOverlay>>()
        .iter(world)
        .map(|(entity, child_of)| (entity, child_of.parent()))
        .collect();

    let mut already_ringed: HashSet<Entity> = HashSet::default();
    for (overlay, card) in existing {
        if failed(card) {
            already_ringed.insert(card);
        } else if let Ok(entity) = world.get_entity_mut(overlay) {
            entity.despawn();
        }
    }

    let newly_failed: Vec<Entity> = node_status
        .iter()
        .filter_map(|(&entity, status)| {
            (matches!(status, NodeExecStatus::Failed(_)) && !already_ringed.contains(&entity))
                .then_some(entity)
        })
        .collect();

    for card in newly_failed {
        let half_size = world
            .get::<ComputedNode>(card)
            .map(ComputedNode::size)
            .unwrap_or_default()
            / 2.0;
        let handle =
            world
                .resource_mut::<Assets<TargetOutlineMaterial>>()
                .add(TargetOutlineMaterial {
                    half_size,
                    corner_radius: CARD_CORNER_RADIUS,
                    outline_offset: TERMINAL_OUTLINE_OFFSET,
                    ring_thickness: RING_THICKNESS,
                    wave_speed: 5.0,
                    wave_repeats: 25.0,
                    direction: 1.0,
                    base_color: tailwind::RED_500.into(),
                    wave_color: tailwind::RED_900.into(),
                });

        let Ok(mut card_entity) = world.get_entity_mut(card) else {
            continue;
        };
        card_entity.with_children(|parent| {
            parent.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-TERMINAL_OVERLAY_MARGIN),
                    right: px(-TERMINAL_OVERLAY_MARGIN),
                    top: px(-TERMINAL_OVERLAY_MARGIN),
                    bottom: px(-TERMINAL_OVERLAY_MARGIN),
                    ..default()
                },
                Pickable::IGNORE,
                // See `attach_target_ring`'s matching `ZIndex(-1)` for why.
                ZIndex(-1),
                FailedRingOverlay,
                MaterialNode(handle),
            ));
        });
    }
}

/// Marks the amber "problem" ring overlay [`sync_problem_rings`] spawns under whichever node
/// card(s) [`GraphValidation::failures`] currently implicates -- the live-editing counterpart of
/// [`FailedRingOverlay`]/[`SucceededRingOverlay`], but driven by static verification instead of an
/// actual run's outcome, and only ever shown during [`RunningState::Edit`] (see
/// [`despawn_problem_rings_on_exit_edit`]), the opposite gating from the execution-status rings.
/// Reuses the running ring's concentric layer (see [`RUNNING_OUTLINE_OFFSET`]) rather than adding
/// a new one -- the two are never visible at the same time (`RunningState::Edit` vs. not), so
/// there's no risk of them visually colliding on the same card.
#[derive(Component, Clone, Copy, Default)]
pub struct ProblemRingOverlay;

/// Carried on a [`ProblemRingOverlay`] entity so [`show_problem_tooltip`] can read the specific
/// failure message(s) for its card without re-deriving them from [`GraphValidation`] on every
/// hover.
#[derive(Component, Clone, Default)]
struct ProblemMessages(Vec<String>);

/// Marks a [`ProblemRingOverlay`]'s hover tooltip, so [`hide_problem_tooltip`] can find and
/// despawn it again once the pointer leaves.
#[derive(Component, Clone, Copy, Default)]
struct ProblemTooltip;

/// Despawns every [`ProblemRingOverlay`] on leaving [`RunningState::Edit`] -- the graph can't
/// change outside `Edit`, so [`sync_problem_rings`] (which only runs during `Edit`) would
/// otherwise leave stale rings up through an `Executing`/`Trace`/`Dialog` excursion.
pub(super) fn despawn_problem_rings_on_exit_edit(
    mut commands: Commands,
    problems: Query<Entity, With<ProblemRingOverlay>>,
) {
    for entity in &problems {
        commands.entity(entity).despawn();
    }
}

/// Reconciles every [`ProblemRingOverlay`] against [`GraphValidation::failures`] each time it
/// changes -- same reconcile-by-diff shape as [`sync_failed_status_rings`], but keyed by
/// [`NodeGraphId`] (`GraphValidation` is derived from persisted graph state, not live `Entity`
/// ids) rather than by `Entity` directly, and only ever touches cards belonging to the currently
/// spawned (viewed) graph, matching `GraphValidation`'s own scope.
pub(super) fn sync_problem_rings(world: &mut World) {
    let mut by_node: HashMap<snd_file::GraphNodeId, Vec<String>> = HashMap::default();
    for failure in &world.resource::<GraphValidation>().failures {
        by_node
            .entry(failure.node)
            .or_default()
            .push(failure.describe());
    }

    let card_of: HashMap<Entity, snd_file::GraphNodeId> = world
        .query::<(Entity, &NodeGraphId)>()
        .iter(world)
        .map(|(entity, id)| (entity, id.0))
        .collect();
    let has_problem = |card: Entity| {
        card_of
            .get(&card)
            .is_some_and(|id| by_node.contains_key(id))
    };

    let existing: Vec<(Entity, Entity)> = world
        .query_filtered::<(Entity, &ChildOf), With<ProblemRingOverlay>>()
        .iter(world)
        .map(|(entity, child_of)| (entity, child_of.parent()))
        .collect();

    let mut already_ringed: HashSet<Entity> = HashSet::default();
    for (overlay, card) in existing {
        if has_problem(card) {
            already_ringed.insert(card);
        } else if let Ok(entity) = world.get_entity_mut(overlay) {
            entity.despawn();
        }
    }

    let newly_flagged: Vec<Entity> = card_of
        .keys()
        .copied()
        .filter(|&card| has_problem(card) && !already_ringed.contains(&card))
        .collect();

    for card in newly_flagged {
        let Some(messages) = card_of.get(&card).and_then(|id| by_node.get(id)) else {
            continue;
        };
        let messages = messages.clone();

        let half_size = world
            .get::<ComputedNode>(card)
            .map(ComputedNode::size)
            .unwrap_or_default()
            / 2.0;
        let handle =
            world
                .resource_mut::<Assets<TargetOutlineMaterial>>()
                .add(TargetOutlineMaterial {
                    half_size,
                    corner_radius: CARD_CORNER_RADIUS,
                    outline_offset: RUNNING_OUTLINE_OFFSET,
                    ring_thickness: RING_THICKNESS,
                    wave_speed: 5.0,
                    wave_repeats: 25.0,
                    direction: 1.0,
                    base_color: tailwind::AMBER_500.into(),
                    wave_color: tailwind::AMBER_900.into(),
                });

        let Ok(mut card_entity) = world.get_entity_mut(card) else {
            continue;
        };
        card_entity.with_children(|parent| {
            parent
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-RUNNING_OVERLAY_MARGIN),
                        right: px(-RUNNING_OVERLAY_MARGIN),
                        top: px(-RUNNING_OVERLAY_MARGIN),
                        bottom: px(-RUNNING_OVERLAY_MARGIN),
                        ..default()
                    },
                    // Unlike its sibling rings, deliberately left pickable (no `Pickable::IGNORE`)
                    // so `show_problem_tooltip`/`hide_problem_tooltip` can fire on it -- only the
                    // thin margin strip beyond the card's own bounds is actually reachable, since
                    // `ZIndex(-1)` still keeps it behind the card's own content everywhere else.
                    ZIndex(-1),
                    ProblemRingOverlay,
                    ProblemMessages(messages),
                    MaterialNode(handle),
                ))
                .observe(show_problem_tooltip)
                .observe(hide_problem_tooltip);
        });
    }
}

/// Spawns a small floating label listing the hovered [`ProblemRingOverlay`]'s
/// [`ProblemMessages`] -- no existing tooltip widget to reuse, so this is deliberately minimal
/// (plain text on a dark backing, no arrow/positioning smarts beyond sitting just above the ring).
fn show_problem_tooltip(
    over: On<Pointer<Over>>,
    messages: Query<&ProblemMessages>,
    mut commands: Commands,
) {
    let Ok(messages) = messages.get(over.entity) else {
        return;
    };
    let text = messages.0.join("\n");
    commands.entity(over.entity).with_children(|parent| {
        parent.spawn((
            ProblemTooltip,
            Node {
                position_type: PositionType::Absolute,
                bottom: percent(100),
                left: px(0),
                padding: UiRect::axes(px(6), px(4)),
                max_width: px(220),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            Pickable::IGNORE,
            ZIndex(10),
            BackgroundColor(Color::BLACK.with_alpha(0.85)),
            Text(text),
            TextColor(Color::WHITE),
            TextFont {
                font_size: FontSize::Px(12.0),
                ..default()
            },
        ));
    });
}

/// Despawns the [`ProblemTooltip`] [`show_problem_tooltip`] spawned on `over.entity`, once the
/// pointer leaves it.
fn hide_problem_tooltip(
    out: On<Pointer<Out>>,
    tooltips: Query<(Entity, &ChildOf), With<ProblemTooltip>>,
    mut commands: Commands,
) {
    for (entity, child_of) in &tooltips {
        if child_of.parent() == out.entity {
            commands.entity(entity).despawn();
        }
    }
}

/// Reconciles every [`SucceededRingOverlay`] against [`ExecutionState::node_status`] each time it
/// changes -- same shape as [`sync_failed_status_rings`], but green, for [`NodeExecStatus::Done`]
/// instead of `Failed`. Persists after the run ends the same way the failed ring does, so you can
/// see which nodes last completed successfully, not just while it's in flight.
pub(super) fn sync_succeeded_status_rings(world: &mut World) {
    let node_status = world.resource::<ExecutionState>().node_status.clone();

    let succeeded = |entity: Entity| matches!(node_status.get(&entity), Some(NodeExecStatus::Done));

    let existing: Vec<(Entity, Entity)> = world
        .query_filtered::<(Entity, &ChildOf), With<SucceededRingOverlay>>()
        .iter(world)
        .map(|(entity, child_of)| (entity, child_of.parent()))
        .collect();

    let mut already_ringed: HashSet<Entity> = HashSet::default();
    for (overlay, card) in existing {
        if succeeded(card) {
            already_ringed.insert(card);
        } else if let Ok(entity) = world.get_entity_mut(overlay) {
            entity.despawn();
        }
    }

    let newly_succeeded: Vec<Entity> = node_status
        .iter()
        .filter_map(|(&entity, status)| {
            (matches!(status, NodeExecStatus::Done) && !already_ringed.contains(&entity))
                .then_some(entity)
        })
        .collect();

    for card in newly_succeeded {
        let half_size = world
            .get::<ComputedNode>(card)
            .map(ComputedNode::size)
            .unwrap_or_default()
            / 2.0;
        let handle =
            world
                .resource_mut::<Assets<TargetOutlineMaterial>>()
                .add(TargetOutlineMaterial {
                    half_size,
                    corner_radius: CARD_CORNER_RADIUS,
                    outline_offset: TERMINAL_OUTLINE_OFFSET,
                    ring_thickness: RING_THICKNESS,
                    wave_speed: 5.0,
                    wave_repeats: 25.0,
                    direction: 1.0,
                    base_color: tailwind::GREEN_500.into(),
                    wave_color: tailwind::GREEN_900.into(),
                });

        let Ok(mut card_entity) = world.get_entity_mut(card) else {
            continue;
        };
        card_entity.with_children(|parent| {
            parent.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-TERMINAL_OVERLAY_MARGIN),
                    right: px(-TERMINAL_OVERLAY_MARGIN),
                    top: px(-TERMINAL_OVERLAY_MARGIN),
                    bottom: px(-TERMINAL_OVERLAY_MARGIN),
                    ..default()
                },
                Pickable::IGNORE,
                // See `attach_target_ring`'s matching `ZIndex(-1)` for why.
                ZIndex(-1),
                SucceededRingOverlay,
                MaterialNode(handle),
            ));
        });
    }
}
