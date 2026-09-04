use bevy::{prelude::*, render::storage::ShaderBuffer, window::PrimaryWindow};
use snd_app::core::EditorCamera;
use snd_editor::{
    CanvasViewport,
    edit::links::{GpuLink, LinksBackground, LinksMaterial},
};

use crate::load::present::PresentTask;

pub fn spawn_links_background(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<PresentTask>,
    mut materials: ResMut<Assets<LinksMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    window: Query<&Window, With<PrimaryWindow>>,
    editor_camera: Query<Entity, With<EditorCamera>>,
    viewport: Res<CanvasViewport>,
) {
    if *done {
        return;
    }
    let Ok(editor_camera) = editor_camera.single() else {
        return;
    };
    let extent = if viewport.size == Vec2::ZERO {
        window
            .single()
            .map(|w| w.physical_size().as_vec2())
            .unwrap_or_default()
    } else {
        viewport.size * window.single().map(Window::scale_factor).unwrap_or(1.0)
    };
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            position_type: PositionType::Absolute,
            ..default()
        },
        GlobalZIndex(-1),
        Pickable::IGNORE,
        UiTargetCamera(editor_camera),
        LinksBackground,
        MaterialNode(materials.add(LinksMaterial {
            // z = -1.0: "no card, no filter" -- the background draws every link regardless of
            // which cards it touches (see LinksMaterial's docs). w = 0: no real links yet, so
            // the shader's loop bound starts at zero regardless of this placeholder-only
            // buffer's contents.
            view: Vec4::new(0.0, 0.0, -1.0, 0.0),
            extent,
            // A single invisible placeholder, just to keep the buffer non-empty -- wgpu rejects
            // a zero-sized storage buffer binding.
            links: buffers.add(ShaderBuffer::from(vec![GpuLink::default()])),
        })),
    ));
    tasks.remove(PresentTask::LINKS);
    *done = true;
}
