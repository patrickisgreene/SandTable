use bevy::{
    feathers::{
        controls::ButtonVariant,
        theme::{ThemeBackgroundColor, ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};
use snd_app::AppState;
use snd_editor::{PanelEntry, PanelRegion, PanelSpawnContext, RegisterPanelExt};
use snd_system::panels::exec_panel::ExecPanelPill;
use snd_widgets::IconButton;

use crate::AgentSessions;

const AI_ICON: &str = "\u{ec20}";

#[derive(Component, Default, Clone)]
struct AiStatusText;

#[derive(Component, Default, Clone)]
struct AiPanel;

#[derive(Component, Default, Clone)]
struct AiPanelButton;

pub struct AiPanelPlugin;

impl Plugin for AiPanelPlugin {
    fn build(&self, app: &mut App) {
        app.register_panel(PanelEntry {
            id:     "ai",
            title:  "AI",
            region: PanelRegion::Overlay,
            spawn:  spawn_ai_panel,
        })
        .add_systems(Update, attach_ai_button.run_if(in_state(AppState::Running)))
        .add_systems(Update, sync_status.run_if(in_state(AppState::Running)))
        .add_observer(toggle_ai_panel);
    }
}

fn spawn_ai_panel(commands: &mut Commands, context: &PanelSpawnContext) {
    let panel = commands
        .spawn((
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: percent(100),
                bottom: px(72),
                justify_content: JustifyContent::Center,
                ..default()
            },
            AiPanel,
            Pickable::IGNORE,
        ))
        .with_child((
            Node {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                width: px(360),
                min_height: px(120),
                max_height: px(420),
                padding: UiRect::all(px(12)),
                row_gap: px(8),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            ThemeBackgroundColor(tokens::PANE_HEADER_BG),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.15)),
            BoxShadow(vec![ShadowStyle {
                color:         Color::BLACK.with_alpha(0.5),
                x_offset:      px(0),
                y_offset:      px(6),
                spread_radius: px(-4),
                blur_radius:   px(16),
            }]),
            children![
                (
                    Text::new("AI Conversations"),
                    ThemedText,
                    ThemeTextColor(tokens::TEXT_MAIN),
                ),
                (
                    Text::new("Create an agent profile to begin."),
                    ThemedText,
                    ThemeTextColor(tokens::TEXT_DIM),
                    AiStatusText,
                )
            ],
        ))
        .id();
    commands.entity(context.region_parent).add_child(panel);
}

fn attach_ai_button(pills: Query<Entity, Added<ExecPanelPill>>, mut commands: Commands) {
    for pill in &pills {
        commands.spawn_scene(bsn! {
            #AI
            ChildOf(pill)
            AiPanelButton
            @IconButton {
                @icon: AI_ICON,
                @variant: ButtonVariant::Normal,
                @font_size: FontSize::Px(28.0)
            }
        });
    }
}

fn toggle_ai_panel(
    activate: On<Activate>,
    buttons: Query<(), With<AiPanelButton>>,
    mut panels: Query<&mut Node, With<AiPanel>>,
) {
    if !buttons.contains(activate.entity) {
        return;
    }
    for mut node in &mut panels {
        node.display = if node.display == Display::None {
            Display::Flex
        } else {
            Display::None
        };
    }
}

fn sync_status(sessions: Res<AgentSessions>, mut labels: Query<&mut Text, With<AiStatusText>>) {
    if !sessions.is_changed() {
        return;
    }
    let summary = if sessions.turns.is_empty() {
        "No active agent sessions".to_owned()
    } else {
        sessions
            .turns
            .values()
            .map(|turn| format!("{:?}: {}", turn.status, turn.text))
            .collect::<Vec<_>>()
            .join("\n")
    };
    for mut label in &mut labels {
        label.0.clone_from(&summary);
    }
}
