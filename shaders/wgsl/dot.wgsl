// Portable WGSL pointer click dot shader (Metal / DX12 / Vulkan via wgpu).

struct DotParams {
    mvp: mat4x4<f32>,
    radius: f32,
    alpha: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> params: DotParams;

struct VsIn {
    @location(0) position: vec2<f32>,
    @location(1) texcoord: vec2<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) v_px: vec2<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.v_px = in.texcoord;
    out.clip_pos = params.mvp * vec4<f32>(in.position, 0.0, 1.0);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let d = length(in.v_px);
    let aa = max(length(fwidth(in.v_px)) * 0.7, 0.7);
    let shadow = 0.30 * smoothstep(params.radius + 2.4, params.radius - 0.4, d);
    let ring = clamp(0.5 - (d - params.radius) / aa, 0.0, 1.0);
    let inner = clamp(0.5 - (d - (params.radius - 1.5)) / aa, 0.0, 1.0);

    var c = vec4<f32>(0.0, 0.0, 0.0, shadow);
    c = c * (1.0 - ring) + vec4<f32>(1.0, 1.0, 1.0, 1.0) * ring;
    c = c * (1.0 - inner) + vec4<f32>(0.25, 0.25, 0.25, 0.95) * inner;
    return c * params.alpha;
}
