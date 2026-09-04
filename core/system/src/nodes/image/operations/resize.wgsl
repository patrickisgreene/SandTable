@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var secondary: texture_2d<f32>;
struct Parameters { a: vec4<u32>, b: vec4<u32>, c: vec4<u32>, d: vec4<u32> }
@group(0) @binding(2) var<uniform> parameters: Parameters;
@group(0) @binding(3) var target: texture_storage_2d<rgba8unorm, write>;
@compute @workgroup_size(8,8,1) fn main(@builtin(global_invocation_id) id:vec3<u32>){let out_size=textureDimensions(target);if(any(id.xy>=out_size)){return;}let in_size=textureDimensions(source);let uv=(vec2<f32>(id.xy)+0.5)/vec2<f32>(out_size);let p=min(vec2<u32>(uv*vec2<f32>(in_size)),in_size-1u);textureStore(target,vec2<i32>(id.xy),textureLoad(source,vec2<i32>(p),0));}
