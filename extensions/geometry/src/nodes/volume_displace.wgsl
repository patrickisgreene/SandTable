struct Parameters {
    values: array<vec4<u32>, 4>,
}

@group(0) @binding(0) var<storage, read> input_samples: array<f32>;
@group(0) @binding(1) var<uniform> parameters: Parameters;
@group(0) @binding(2) var<storage, read_write> output_samples: array<f32>;

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) invocation: vec3<u32>) {
    let index = invocation.x;
    let sample_count = parameters.values[0].y;
    if index < sample_count {
        output_samples[index] = input_samples[index] - bitcast<f32>(parameters.values[0].x);
    }
}
