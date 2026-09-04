@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var secondary: texture_2d<f32>;
struct Parameters { a: vec4<u32>, b: vec4<u32>, c: vec4<u32>, d: vec4<u32> }
@group(0) @binding(2) var<uniform> parameters: Parameters;
@group(0) @binding(3) var target: texture_storage_2d<rgba8unorm, write>;
@compute @workgroup_size(8,8,1) fn main(@builtin(global_invocation_id) id:vec3<u32>){let size=textureDimensions(target);if(any(id.xy>=size)){return;}var c=textureLoad(source,vec2<i32>(id.xy),0);c.rgb*=exp2(bitcast<f32>(parameters.a.x));c.rgb=(c.rgb-0.5)*bitcast<f32>(parameters.a.y)+0.5;let l=dot(c.rgb,vec3<f32>(0.2126,0.7152,0.0722));c.rgb=mix(vec3<f32>(l),c.rgb,bitcast<f32>(parameters.a.z));textureStore(target,vec2<i32>(id.xy),c);}
