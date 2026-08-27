use bevy::{
    ecs::hierarchy::ChildOf,
    feathers::controls::{FeathersTextInput, FeathersTextInputContainer},
    prelude::*,
    reflect::GetPath,
    text::EditableText,
};
use smol_str::SmolStr;
use snd_graph::{NodeProperties, NodeRegistry, NodeSpec, NodeStyle, NodeTypePath, ReflectNodeSpec};

use crate::elements::{drag_card, raise_card_on_drag_start};

#[derive(Debug, Default, PartialEq, Clone, Hash, Eq)]
#[derive(Reflect)]
#[reflect(Default, NodeSpec)]
pub struct TextNote {
    text: String,
}

impl NodeSpec for TextNote {
    fn category(&self) -> Option<SmolStr> { Some("Utility".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            handle: false,
            resizable: true,
            header: Box::new(body()),
            ..Default::default()
        }
    }
}

/// Marks the note's own freeform text input so [`sync_note_text`] can find it -- see that
/// system's docs for why its value has to be polled rather than observed via an event.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct NoteTextInput;

fn body() -> impl SceneList {
    bsn_list! {
        (
            Node {
                height: percent(100),
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
            }
            Children [
                (
                    Node {
                        width: percent(100),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::FlexEnd,
                    }
                    Children [
                        // Save Button
                    ]
                ),
                (
                    // `FeathersTextInputContainer` is what actually paints a background/border
                    // for the input (see `bevy_feathers::controls::text_input`) -- without it
                    // the input itself is transparent, same gap the wider `node_body` fix
                    // (`widgets::node::node_body`) addresses for the card as a whole.
                    // `align_items: Stretch` (overriding the container's own default `Center`,
                    // meant for a single-line input vertically centered next to an icon) lets
                    // the input fill the container's full height rather than just one line's
                    // worth in the middle of it; `flex_grow: 1.0` on the container itself grows
                    // it to fill whatever's left of the card after the button row above.
                    @FeathersTextInputContainer
                    Node {
                        flex_grow:   1.0,
                        min_height:  px(0),
                        height:      Val::Auto,
                        width:       percent(100),
                        align_items: AlignItems::Stretch,
                    }
                    Children [
                        (
                            // `visible_lines: None` clears the input's own default single-line
                            // height clamp so it's free to fill the container above; `allow_newlines:
                            // true` lets Enter insert a newline instead of doing nothing.
                            // `TextLayout::linebreak` stays at `FeathersTextInput`'s own default
                            // (`LineBreak::NoWrap`) -- no soft-wrapping, but explicit newlines
                            // still break the line, matching an HTML `<textarea>` with
                            // `white-space: pre`.
                            @FeathersTextInput
                            EditableText {
                                allow_newlines: true,
                                visible_lines:  None,
                            }
                            NoteTextInput
                            // `bevy_ui_widgets::text_input`'s own `Pointer<Drag>` handler calls
                            // `propagate(false)` unconditionally (it's how click-drag text
                            // selection works), so a drag starting here would otherwise never
                            // reach `node_body`'s own `on(drag_card)` -- attaching the same
                            // handlers directly here (Control-gated, same as the body) fires them
                            // as a sibling observer on this entity instead, independent of that
                            // stopped propagation. See `widgets::node::drag::drag_card`'s docs.
                            on(drag_card)
                            on(raise_card_on_drag_start)
                        )
                    ]
                )
            ]
        )
    }
}

/// Seeds a freshly-spawned note's [`NoteTextInput`] with its `text` field's current value -- the
/// `@FeathersTextInput` in [`body`] has no initial-value prop, so a fresh spawn (on load, or any
/// respawn) starts empty regardless of what's actually stored. Runs once the marker's spawn
/// commands are applied (`Added<NoteTextInput>`), mirroring
/// `interface::elements::node::properties::seed_text_property`'s identical fix for
/// `NodePropertyMarker`-tagged fields. Must run before [`sync_note_text`] in the same frame -- once
/// seeded, that system's own `if *field != value` check naturally no-ops instead of reading the
/// pre-seed empty buffer as the user having cleared the note.
pub(super) fn seed_note_text(
    inputs: Query<Entity, (Added<NoteTextInput>, With<EditableText>)>,
    parents: Query<&ChildOf>,
    cards: Query<(&NodeTypePath, &NodeProperties)>,
    mut texts: Query<&mut EditableText>,
    registry: NodeRegistry,
) {
    for entity in &inputs {
        let Some(card) = parents
            .iter_ancestors(entity)
            .find(|&ancestor| cards.contains(ancestor))
        else {
            continue;
        };
        let Ok((type_path, properties)) = cards.get(card) else {
            continue;
        };
        let Some(node) = registry.get_descriptor(&type_path.0, &properties.0) else {
            continue;
        };
        let Ok(value) = node.path::<String>("text") else {
            continue;
        };
        if let Ok(mut text) = texts.get_mut(entity) {
            *text = EditableText::new(value.clone());
        }
    }
}

/// Writes a note's live text into its own `text` field, reflect-path-set on the node
/// reconstructed from its card's current [`NodeProperties`] and re-serialized back into it (see
/// `widgets::node::properties::respawn_body` for the same pattern). `FeathersTextInput` fires no
/// `ValueChange<String>` in this bevy version -- typing only mutates the `EditableText` component
/// on the input entity itself -- so there's no event to observe and the buffer is polled instead,
/// mirroring `widgets::variables::sync::sync_variable_text_values`. Deliberately doesn't trigger a
/// body respawn -- unlike a `NodePropertyMarker`-tagged control, this text buffer *is* the body,
/// and respawning it mid-edit would blow away the user's own text-input cursor/selection.
pub(super) fn sync_note_text(
    inputs: Query<(Entity, Ref<EditableText>), With<NoteTextInput>>,
    parents: Query<&ChildOf>,
    mut cards: Query<(&NodeTypePath, &mut NodeProperties)>,
    registry: NodeRegistry,
) {
    for (entity, text) in &inputs {
        if !text.is_changed() {
            continue;
        }
        let Some(card) = parents
            .iter_ancestors(entity)
            .find(|&ancestor| cards.contains(ancestor))
        else {
            continue;
        };
        let Ok((type_path, mut properties)) = cards.get_mut(card) else {
            continue;
        };
        let Some(mut node) = registry.get_descriptor(&type_path.0, &properties.0) else {
            continue;
        };
        if let Ok(field) = node.path_mut::<String>("text") {
            let value: String = text.value().into_iter().collect();
            if *field != value {
                *field = value;
                properties.0 = registry.to_node_data(&*node);
            }
        }
    }
}
