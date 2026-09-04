use bevy::{
    ecs::hierarchy::ChildOf,
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        display::{label, label_dim},
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};
use snd_file::oplog::TargetId;

use crate::edit::commands::RestoreRevision;

#[derive(Component, Clone, Default)]
struct ExpandRevision;

#[derive(Component, Clone)]
struct ConfirmRestore {
    target:     TargetId,
    marker_seq: u64,
}

impl Default for ConfirmRestore {
    fn default() -> Self {
        Self {
            target:     TargetId::Variables,
            marker_seq: 0,
        }
    }
}

#[derive(Component, Clone, Default)]
struct RevisionDetails;

pub(crate) fn revision_row(
    target: TargetId,
    marker_seq: u64,
    header: String,
    summary: String,
    can_restore: bool,
) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            padding: UiRect::vertical(px(4)),
        }
        Children [
            label(header),
            label_dim(summary.clone()),
            (
                @FeathersButton {
                    @caption: bsn! { Text("Details") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                    @variant: ButtonVariant::Plain,
                }
                ExpandRevision
                on(expand_revision)
            ),
            (
                Node {
                    display: Display::None,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                }
                RevisionDetails
                Children [
                    label_dim(format!("Grouped operations: {summary}")),
                    (
                        @FeathersButton {
                            @caption: bsn! { Text("Confirm Restore") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                            @variant: ButtonVariant::Normal,
                        }
                        ConfirmRestore { target, marker_seq }
                        Node { display: {if can_restore { Display::Flex } else { Display::None }} }
                        on(confirm_restore)
                    )
                ]
            )
        ]
    }
}

fn expand_revision(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut details: Query<&mut Node, With<RevisionDetails>>,
) {
    let Ok(parent) = parents.get(activate.entity) else {
        return;
    };
    let Ok(siblings) = children.get(parent.parent()) else {
        return;
    };
    for sibling in siblings.iter() {
        if let Ok(mut node) = details.get_mut(sibling) {
            node.display = if node.display == Display::None {
                Display::Flex
            } else {
                Display::None
            };
        }
    }
}

fn confirm_restore(
    activate: On<Activate>,
    buttons: Query<&ConfirmRestore>,
    mut commands: Commands,
) {
    let Ok(request) = buttons.get(activate.entity) else {
        return;
    };
    commands.queue(RestoreRevision {
        target:     request.target.clone(),
        marker_seq: request.marker_seq,
    });
}
