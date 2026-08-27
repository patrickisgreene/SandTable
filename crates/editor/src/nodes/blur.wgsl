// `BlurImage`'s bundled compute shader -- a fixed-radius box blur. Binding layout matches the
// fixed contract every `GpuExecute` node in this app shares (see
// `nodes::compute_shader::ComputeShader`'s doc comment): a sampled input texture read with
// `textureLoad` (compute shaders have no implicit derivatives, so `textureSample` isn't an option)
// and a write-only storage output texture, entry point `main`.

@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var output_texture: texture_storage_2d<rgba8unorm, write>;

const RADIUS: i32 = 4;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) invocation_id: vec3<u32>) {
    let size = vec2<i32>(textureDimensions(input_texture));
    let coords = vec2<i32>(invocation_id.xy);
    if coords.x >= size.x || coords.y >= size.y {
        return;
    }

    var sum = vec4<f32>(0.0);
    var count = 0.0;
    for (var dy = -RADIUS; dy <= RADIUS; dy += 1) {
        for (var dx = -RADIUS; dx <= RADIUS; dx += 1) {
            let sample_coords = clamp(coords + vec2<i32>(dx, dy), vec2<i32>(0), size - vec2<i32>(1));
            sum += textureLoad(input_texture, sample_coords, 0);
            count += 1.0;
        }
    }

    textureStore(output_texture, coords, sum / count);
}
