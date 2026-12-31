// Portable WGSL batched superhero spark shader (Metal / DX12 / Vulkan via wgpu).
// Matches `catcursor_core::powers::Spark` (48 B) std430 storage buffer layout.

struct SparkParams {
    mvp: mat4x4<f32>,
    alpha: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

struct Spark {
    ab: vec4<f32>,
    color: vec4<f32>,
    shape: vec4<f32>,
};

struct SparkBuffer {
    data: array<Spark, 192>,
};

@group(0) @binding(0) var<uniform> params: SparkParams;
@group(0) @binding(1) var<uniform> sparks: SparkBuffer;

struct VsIn {
    @location(0) position: vec2<f32>,
    @location(1) texcoord: vec2<f32>, // texcoord.x = spark index
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) v_world: vec2<f32>,
    @location(1) @interpolate(flat) v_ab: vec4<f32>,
    @location(2) @interpolate(flat) v_color: vec4<f32>,
    @location(3) @interpolate(flat) v_shape: vec4<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let idx = min(u32(in.texcoord.x + 0.5), 191u);
    let sp = sparks.data[idx];
    var out: VsOut;
    out.v_world = in.position;
    out.v_ab = sp.ab;
    out.v_color = sp.color;
    out.v_shape = sp.shape;
    out.clip_pos = params.mvp * vec4<f32>(in.position, 0.0, 1.0);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let a = in.v_ab.xy;
    let b = in.v_ab.zw;
    let p = in.v_world;
    let aa = max(length(fwidth(p)) * 0.7, 0.7);
    let r = in.v_shape.x;
    let A = in.v_color.a * params.alpha;
    let col = in.v_color.rgb;
    let kind = i32(in.v_shape.z + 0.5);

    if (kind == 0) {
        let ba = b - a;
        let t = clamp(dot(p - a, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
        let w = mix(in.v_shape.x, in.v_shape.y, t);
        let d = length(p - a - ba * t);
        let edge = clamp(0.5 - (d - w * 1.25 - 0.5) / aa, 0.0, 1.0);
        let glow = 0.34 * exp(-d * d / (w * w * 5.0 + 2.0)) * step(0.05, w);
        let al = max(edge, glow) * A;
        return vec4<f32>(col * al, al);
    }
    if (kind == 7) {
        let ba = b - a;
        let t = clamp(dot(p - a, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
        let al = clamp(0.5 - (length(p - a - ba * t) - mix(in.v_shape.x, in.v_shape.y, t) * 0.55) / aa, 0.0, 1.0) * A;
        return vec4<f32>(al);
    }

    let q = vec2<f32>(p.x - a.x, -(p.y - a.y)) / max(r, 0.01);
    let e = aa / max(r, 0.01);
    let cs = cos(in.v_shape.w);
    let sn = sin(in.v_shape.w);
    let g = vec2<f32>(q.x * cs + q.y * sn, -q.x * sn + q.y * cs);

    if (kind == 1) {
        let d = length(vec2<f32>(q.x * (1.0 + max(0.0, q.y) * 0.55), q.y * select(1.0, 0.78, q.y > 0.0)));
        let al = smoothstep(1.0, 0.72, d) * A;
        return vec4<f32>(mix(col, vec3<f32>(1.0, 0.96, 0.72), smoothstep(0.62, 0.1, length(q + vec2<f32>(0.0, 0.22)))) * al, al);
    }
    if (kind == 2) {
        var an = atan2(g.y, g.x);
        let s6 = 3.14159 / 3.0;
        an = abs(fract(an / s6 + 0.5) - 0.5) * s6;
        let h = length(g) * vec2<f32>(cos(an), sin(an));
        var d = max(h.y - 0.09, h.x - 1.0);
        let n = h - vec2<f32>(0.52, 0.0);
        d = min(d, max(abs(n.y - n.x) - 0.09, max(n.x - 0.26, -n.x)));
        let in1 = clamp(0.5 - d / e, 0.0, 1.0);
        let rim = clamp(0.5 - (d - 0.13) / e, 0.0, 1.0) * 0.85;
        let al = max(in1, rim) * A;
        return vec4<f32>(mix(col, vec3<f32>(1.0), in1) * al, al);
    }
    if (kind == 3) {
        let h = abs(g);
        let d = (sqrt(h.x) + sqrt(h.y)) - 1.0;
        let al = clamp(0.5 - d / (e * 1.5 + 0.02), 0.0, 1.0);
        let glow = 0.25 * exp(-dot(g, g) * 5.0);
        let k = max(al, glow) * A;
        return vec4<f32>(mix(col, vec3<f32>(1.0), smoothstep(-0.35, -0.75, d)) * k, k);
    }
    if (kind == 4) {
        let h = vec2<f32>(q.x, q.y / 0.5);
        let d = abs(length(h) - 0.86) - 0.09;
        let al = clamp(0.5 - d / (e * 1.6), 0.0, 1.0) * A * 0.9;
        return vec4<f32>(col * al, al);
    }
    if (kind == 5) {
        let d = min(length(g - vec2<f32>(0.25, 0.1)) / 0.72, min(length(g + vec2<f32>(0.32, -0.08)) / 0.62, length(g + vec2<f32>(0.0, 0.28)) / 0.66));
        let al = smoothstep(1.0, 0.55, d) * A;
        return vec4<f32>(col * al, al);
    }
    let d = max(max(abs(g.x), abs(g.y)), (abs(g.x) + abs(g.y)) * 0.72) - 0.8;
    let inn = clamp(0.5 - (d + 0.16) / e, 0.0, 1.0);
    let all_a = clamp(0.5 - d / e, 0.0, 1.0) * A;
    let shade_c = col * select(0.85, 1.12, q.y > 0.0);
    return vec4<f32>(mix(vec3<f32>(0.98, 0.97, 0.95), shade_c, inn) * all_a, all_a);
}
