@group(0) @binding(0) var background: texture_2d<f32>;
@group(0) @binding(1) var foreground: texture_2d<f32>;
struct Parameters { a: vec4<u32>, b: vec4<u32>, c: vec4<u32>, d: vec4<u32> }
@group(0) @binding(2) var<uniform> parameters: Parameters;
@group(0) @binding(3) var target: texture_storage_2d<rgba8unorm, write>;
@compute @workgroup_size(8,8,1) fn main(@builtin(global_invocation_id) id:vec3<u32>){let size=textureDimensions(target);if(any(id.xy>=size)){return;}let p=vec2<i32>(id.xy);let bg=textureLoad(background,p,0);let fg=textureLoad(foreground,vec2<i32>(min(id.xy,textureDimensions(foreground)-1u)),0);let alpha=clamp(fg.a*bitcast<f32>(parameters.a.x),0.0,1.0);textureStore(target,p,vec4<f32>(mix(bg.rgb,fg.rgb,alpha),alpha+bg.a*(1.0-alpha)));}
