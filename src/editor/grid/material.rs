use bevy::{
    feathers::palette, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef,
};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum GridStyle {
    Dot = 0,
    Line = 1,
}

#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct GridMaterial {
    #[uniform(0)]
    pub minor_line_color: LinearRgba,
    #[uniform(0)]
    pub major_line_color: LinearRgba,
    #[uniform(0)]
    pub background_color: LinearRgba,
    /// x: cell_size, y: cells_per_major, z: thickness_px, w: style (0 = dot, 1 = line)
    #[uniform(0)]
    pub params:           Vec4,
    /// x: pan_x, y: pan_y, z: zoom, w: unused
    #[uniform(0)]
    pub view:             Vec4,
}

impl Default for GridMaterial {
    fn default() -> Self {
        Self {
            // Feathers dark theme grays, ramped from pane background up to dim
            // label text so the grid stays subtle without inventing new colors.
            minor_line_color: palette::GRAY_3.into(),
            major_line_color: palette::LIGHT_GRAY_2.into(),
            background_color: palette::GRAY_1.into(),
            params:           Vec4::new(32.0, 10.0, 1.0, GridStyle::Dot as u8 as f32),
            view:             Vec4::new(0.0, 0.0, 1.0, 0.0),
        }
    }
}

impl UiMaterial for GridMaterial {
    fn fragment_shader() -> ShaderRef {
        // Must match the path `embedded_asset!` derives in `GridPlugin::build`:
        // crate name + the path from `src/` to the .wgsl file. A bare
        // `"embedded:///grid.wgsl"` has a leading `/` after the source,
        // which `AssetPath::is_unapproved` treats as an absolute root
        // component and rejects outright.
        "embedded://sandtable/editor/grid/grid.wgsl".into()
    }
}
