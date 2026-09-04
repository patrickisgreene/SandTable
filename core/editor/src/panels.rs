use bevy::{camera::Viewport, prelude::*, window::PrimaryWindow};
use snd_app::core::EditorCamera;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelRegion {
    Bottom,
    Left,
    Floating,
    /// A chrome-free overlay whose panel scene supplies its own positioning and appearance.
    Overlay,
}

#[derive(Debug, Clone, Copy)]
pub struct PanelSpawnContext {
    /// The private host allocated to this panel inside its chosen region.
    pub region_parent: Entity,
    pub region:        PanelRegion,
    pub order:         usize,
}

pub type PanelSpawnFn = fn(&mut Commands, &PanelSpawnContext);

#[derive(Clone)]
pub struct PanelEntry {
    pub id:     &'static str,
    pub title:  &'static str,
    pub region: PanelRegion,
    pub spawn:  PanelSpawnFn,
}

/// Entity handles for the root interface regions created before workspace presentation.
#[derive(Resource, Debug, Clone, Copy)]
pub struct UserInterfaceRegions {
    pub root:       Entity,
    pub top:        Entity,
    pub canvas:     Entity,
    pub left:       Entity,
    pub bottom:     Entity,
    pub floating:   Entity,
    pub has_left:   bool,
    pub has_bottom: bool,
}

/// The logical-pixel rectangle available to graph rendering and input.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct CanvasViewport {
    pub origin: Vec2,
    pub size:   Vec2,
}

impl CanvasViewport {
    pub fn contains(&self, point: Vec2) -> bool {
        point.cmpge(self.origin).all() && point.cmple(self.origin + self.size).all()
    }

    pub fn center(&self) -> Vec2 { self.origin + self.size / 2.0 }
}

pub fn sync_canvas_viewport(
    regions: Option<Res<UserInterfaceRegions>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<&mut Camera, With<EditorCamera>>,
    mut viewport: ResMut<CanvasViewport>,
) {
    let (Some(regions), Ok(window), Ok(mut camera)) =
        (regions, window.single(), cameras.single_mut())
    else {
        return;
    };
    let left = if regions.has_left { 280.0_f32 } else { 0.0 }.min((window.width() - 1.0).max(0.0));
    let bottom =
        if regions.has_bottom { 220.0_f32 } else { 0.0 }.min((window.height() - 1.0).max(0.0));
    let origin = Vec2::new(left, 0.0);
    let size = Vec2::new(
        (window.width() - origin.x).max(1.0),
        (window.height() - bottom).max(1.0),
    );
    if viewport.origin == origin && viewport.size == size {
        return;
    }
    viewport.origin = origin;
    viewport.size = size;
    let scale = window.scale_factor();
    camera.viewport = Some(Viewport {
        physical_position: (origin * scale).as_uvec2(),
        physical_size:     (size * scale).as_uvec2(),
        depth:             0.0..1.0,
    });
}

#[derive(Resource, Default)]
pub struct PanelRegistry(Vec<PanelEntry>);

impl PanelRegistry {
    pub fn register(&mut self, entry: PanelEntry) {
        assert!(
            self.0.iter().all(|registered| registered.id != entry.id),
            "panel id '{}' is already registered",
            entry.id
        );
        self.0.push(entry);
    }

    pub fn iter(&self) -> impl Iterator<Item = &PanelEntry> { self.0.iter() }
}

pub trait RegisterPanelExt {
    fn register_panel(&mut self, entry: PanelEntry) -> &mut Self;
}

impl RegisterPanelExt for App {
    fn register_panel(&mut self, entry: PanelEntry) -> &mut Self {
        self.init_resource::<PanelRegistry>();
        self.world_mut()
            .resource_mut::<PanelRegistry>()
            .register(entry);
        self
    }
}

pub struct EditorCorePlugin;
impl Plugin for EditorCorePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PanelRegistry>()
            .init_resource::<CanvasViewport>()
            .add_systems(Update, sync_canvas_viewport)
            .add_observer(crate::edit::commands::open_path_picker_request)
            .add_observer(crate::edit::commands::handle_editor_ui_request);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawn_nothing(_: &mut Commands, _: &PanelSpawnContext) {}

    #[test]
    fn registry_preserves_registration_order_and_metadata() {
        let mut registry = PanelRegistry::default();
        registry.register(PanelEntry {
            id:     "first",
            title:  "First",
            region: PanelRegion::Left,
            spawn:  spawn_nothing,
        });
        registry.register(PanelEntry {
            id:     "second",
            title:  "Second",
            region: PanelRegion::Bottom,
            spawn:  spawn_nothing,
        });
        let entries: Vec<_> = registry.iter().collect();
        assert_eq!(
            entries.iter().map(|entry| entry.id).collect::<Vec<_>>(),
            ["first", "second"]
        );
        assert_eq!(entries[0].title, "First");
        assert_eq!(entries[1].region, PanelRegion::Bottom);
    }

    #[test]
    #[should_panic(expected = "panel id 'same' is already registered")]
    fn registry_rejects_duplicate_ids() {
        let mut registry = PanelRegistry::default();
        for title in ["First", "Second"] {
            registry.register(PanelEntry {
                id: "same",
                title,
                region: PanelRegion::Floating,
                spawn: spawn_nothing,
            });
        }
    }

    #[test]
    fn canvas_viewport_contains_only_its_reserved_rectangle() {
        let viewport = CanvasViewport {
            origin: Vec2::new(280.0, 0.0),
            size:   Vec2::new(1000.0, 700.0),
        };
        assert!(!viewport.contains(Vec2::new(279.0, 100.0)));
        assert!(viewport.contains(Vec2::new(280.0, 0.0)));
        assert!(viewport.contains(Vec2::new(1280.0, 700.0)));
        assert!(!viewport.contains(Vec2::new(500.0, 701.0)));
    }
}
