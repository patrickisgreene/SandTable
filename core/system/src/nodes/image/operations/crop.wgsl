@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var secondary: texture_2d<f32>;
struct Parameters { a: vec4<u32>, b: vec4<u32>, c: vec4<u32>, d: vec4<u32> }
@group(0) @binding(2) var<uniform> parameters: Parameters;
@group(0) @binding(3) var target: texture_storage_2d<rgba8unorm, write>;
@compute @workgroup_size(8,8,1) fn main(@builtin(global_invocation_id) id:vec3<u32>){let out_size=textureDimensions(target);if(any(id.xy>=out_size)){return;}let p=id.xy+parameters.a.xy;let in_size=textureDimensions(source);let color=select(vec4<f32>(0.0),textureLoad(source,vec2<i32>(min(p,in_size-1u)),0),all(p<in_size));textureStore(target,vec2<i32>(id.xy),color);}
