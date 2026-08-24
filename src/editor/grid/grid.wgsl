
// Draws an anti-aliased line/dot grid, panned and zoomed via `view`.
#import bevy_ui::ui_vertex_output::UiVertexOutput

struct GridMaterial {
    minor_line_color: vec4<f32>,
    major_line_color: vec4<f32>,
    background_color: vec4<f32>,
    // x: cell_size, y: cells_per_major, z: thickness_px, w: style (0 = dot, 1 = line)
    params: vec4<f32>,
    // x: pan_x, y: pan_y, z: zoom, w: unused
    view: vec4<f32>,
}

@group(1) @binding(0) var<uniform> grid: GridMaterial;

// distance, in screen pixels, from `world_coord` to the nearest multiple of `cell`
fn axis_pixel_dist(world_coord: f32, cell: f32) -> f32 {
    let c = world_coord / cell;
    let d = abs(fract(c + 0.5) - 0.5);
    return d / max(fwidth(c), 1e-6);
}

fn line_mask(world_pos: vec2<f32>, cell: f32, thickness_px: f32) -> f32 {
    let d = min(axis_pixel_dist(world_pos.x, cell), axis_pixel_dist(world_pos.y, cell));
    let half_thickness = thickness_px * 0.5;
    return 1.0 - smoothstep(half_thickness - 0.75, half_thickness + 0.75, d);
}

fn dot_mask(world_pos: vec2<f32>, cell: f32, radius_px: f32) -> f32 {
    let d = length(vec2(axis_pixel_dist(world_pos.x, cell), axis_pixel_dist(world_pos.y, cell)));
    return 1.0 - smoothstep(radius_px - 0.75, radius_px + 0.75, d);
}

// on-screen spacing (in px) below which a tier is considered too dense to draw.
// must stay <= DENSITY_FADE_MAX_PX so a tier is fully faded out before it gets
// stepped over by `lod_multiplier`, otherwise the swap would visibly pop.
const MIN_SPACING_PX: f32 = 12.0;
// spacing (in px) at which a tier is considered fully opaque
const DENSITY_FADE_MAX_PX: f32 = 28.0;

// fades a grid tier out once its on-screen cell spacing gets too small to read cleanly
fn density_fade(cell: f32, zoom: f32) -> f32 {
    let cell_px = cell * zoom;
    return smoothstep(MIN_SPACING_PX, DENSITY_FADE_MAX_PX, cell_px);
}

// steps the whole grid up in whole multiples of `cells_per_major` until the
// finest tier's on-screen spacing clears `MIN_SPACING_PX`. This keeps the
// dot/line count bounded when zoomed out instead of collapsing into a dense
// mush, mirroring how the grid stays sparse when zoomed in.
fn lod_multiplier(cell: f32, cells_per_major: f32, zoom: f32) -> f32 {
    let spacing_px = cell * zoom;
    if spacing_px >= MIN_SPACING_PX {
        return 1.0;
    }
    return pow(cells_per_major, ceil(log(MIN_SPACING_PX / spacing_px) / log(cells_per_major)));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    // bevy_ui's uv.y runs top (0) to bottom (1); flip it so it matches world-space
    // y-up before subtracting `view.xy`, which is computed in that same convention.
    let screen_px = vec2<f32>(in.uv.x, 1.0 - in.uv.y) * in.size;
    let world_pos = (screen_px - grid.view.xy) / grid.view.z;

    let cells_per_major = max(grid.params.y, 1.0);
    let lod = lod_multiplier(grid.params.x, cells_per_major, grid.view.z);
    let cell = grid.params.x * lod;
    let major_cell = cell * cells_per_major;
    let thickness = grid.params.z;

    var color = grid.background_color;

    if grid.params.w > 0.5 {
        color = mix(color, grid.minor_line_color, line_mask(world_pos, cell, thickness) * density_fade(cell, grid.view.z));
        color = mix(color, grid.major_line_color, line_mask(world_pos, major_cell, thickness * 1.5) * density_fade(major_cell, grid.view.z));
    } else {
        color = mix(color, grid.minor_line_color, dot_mask(world_pos, cell, thickness) * density_fade(cell, grid.view.z));
        color = mix(color, grid.major_line_color, dot_mask(world_pos, major_cell, thickness * 3.0) * density_fade(major_cell, grid.view.z));
    }

    return color;
}
