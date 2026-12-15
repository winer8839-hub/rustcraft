struct U { vp: mat4x4<f32>, cam: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;

struct VIn { @location(0) pos: vec3<f32>, @location(1) color: vec3<f32> };
struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) dist: f32,
};

@vertex
fn vs_main(v: VIn) -> VOut {
    var o: VOut;
    o.clip = u.vp * vec4<f32>(v.pos, 1.0);
    o.color = v.color;
    o.dist = distance(v.pos, u.cam.xyz);
    return o;
}

@fragment
fn fs_main(i: VOut) -> @location(0) vec4<f32> {
    let fog = clamp((i.dist - 40.0) / 60.0, 0.0, 1.0);
    let sky = vec3<f32>(0.53, 0.75, 0.95);
    return vec4<f32>(mix(i.color, sky, fog), 1.0);
}
