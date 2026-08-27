use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct TargetOutlineMaterial {
    #[uniform(0)]
    pub half_size:      Vec2,
    #[uniform(0)]
    pub corner_radius:  f32,
    #[uniform(0)]
    pub outline_offset: f32,
    #[uniform(0)]
    pub ring_thickness: f32,
    #[uniform(0)]
    pub wave_speed:     f32,
    #[uniform(0)]
    pub wave_repeats:   f32,
    /// +1.0 for a push target, -1.0 for a pull target -- flips which way the wave travels
    /// around the ring.
    #[uniform(0)]
    pub direction:      f32,
    #[uniform(0)]
    pub base_color:     LinearRgba,
    #[uniform(0)]
    pub wave_color:     LinearRgba,
}

impl UiMaterial for TargetOutlineMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://snd_editor/interface/widgets/target_status/shader.wgsl".into()
    }
}
