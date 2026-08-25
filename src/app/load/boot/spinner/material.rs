use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

/// Embedded source path of the GraphSpinner's custom fragment shader.
pub const GRAPH_SPINNER_FRAGMENT_SHADER: &str =
    "embedded://sandtable/app/load/boot/spinner/shader.wgsl";

/// The spinner's own background, pulled out so callers that need to cover
/// the screen with an instant, plain-pipeline node *before* this material's
/// own (much slower to first-compile) custom shader pipeline is ready can
/// match it exactly — see `app::boot::begin_boot`.
///
/// This is `bevy_feathers`'s dark theme `tokens::WINDOW_BG` (`palette::GRAY_0`, `#1F1F24`),
/// converted to linear space, so the spinner hands off to the real UI without a background
/// color flash. This crate doesn't depend on `bevy_feathers` (it's meant to stay light and
/// standalone), so the value is precomputed rather than referencing the token directly --
/// if the theme's `GRAY_0` ever changes, re-derive this from its sRGB hex.
pub const SPINNER_BACKGROUND_COLOR: LinearRgba = LinearRgba::new(0.0137, 0.0137, 0.0176, 1.0);

/// Spinner settings sent to the UI-material shader.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct GraphSpinner {
    #[uniform(0)]
    pub uv_scale:         f32,
    #[uniform(0)]
    pub node_count:       f32,
    #[uniform(0)]
    pub edge_count:       f32,
    #[uniform(0)]
    pub node_size_scale:  f32,
    #[uniform(0)]
    pub edge_color:       LinearRgba,
    #[uniform(0)]
    pub background_color: LinearRgba,
    #[uniform(0)]
    pub alpha:            f32,
}

impl Default for GraphSpinner {
    fn default() -> Self {
        Self {
            uv_scale:         5.0,
            node_count:       6.0,
            edge_count:       6.0,
            node_size_scale:  2.0,
            // `bevy_feathers::palette::ACCENT` (`#206EC9`), converted to linear space.
            edge_color:       LinearRgba::new(0.0144, 0.1559, 0.5841, 1.0),
            background_color: SPINNER_BACKGROUND_COLOR,
            alpha:            1.0,
        }
    }
}

impl UiMaterial for GraphSpinner {
    fn fragment_shader() -> ShaderRef { GRAPH_SPINNER_FRAGMENT_SHADER.into() }
}
