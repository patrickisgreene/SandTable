// Animated "target" outline: an SDF ring drawn `outline_offset` px outside a node card, with a
// color wave traveling around its perimeter. `direction` (+1/-1) is what distinguishes a push
// target from a pull target -- see `examples/target_status.rs`.
#import bevy_render::globals::Globals
#import bevy_ui::ui_vertex_output::UiVertexOutput

struct TargetOutline {
    half_size: vec2<f32>,
    corner_radius: f32,
    outline_offset: f32,
    ring_thickness: f32,
    wave_speed: f32,
    wave_repeats: f32,
    direction: f32,
    base_color: vec4<f32>,
    wave_color: vec4<f32>,
}

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> settings: TargetOutline;

const PI: f32 = 3.14159265;

// Same helper as `load/boot/spinner/shader.wgsl`'s `sd_round_box`.
fn sd_round_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - vec2<f32>(0.5)) * in.size;

    // Subtracting a constant from a rounded box's SDF grows the shape uniformly in every
    // direction, corners included -- gives the "N px bigger" outline without hand-adjusting
    // `half_size`/`corner_radius` themselves.
    let d = sd_round_box(p, settings.half_size, settings.corner_radius) - settings.outline_offset;
    let ring = 1.0 - smoothstep(
        settings.ring_thickness * 0.5 - 1.0,
        settings.ring_thickness * 0.5 + 1.0,
        abs(d)
    );
    if ring <= 0.0 {
        discard;
    }

    // Angle around the box as a cheap perimeter parameter for the traveling wave -- not
    // constant-speed around the corners of a rectangular box, but reads fine visually at this
    // scale, and far simpler than a true arc-length parameterization of a rounded rect.
    let angle = atan2(p.y, p.x) / (2.0 * PI);
    let wave = sin(angle * settings.wave_repeats * 2.0 * PI
        - globals.time * settings.wave_speed * settings.direction) * 0.5 + 0.5;

    let color = mix(settings.base_color, settings.wave_color, wave);
    return vec4<f32>(color.rgb, color.a * ring);
}
