// Native Metal Shading Language (MSL) shaders for Cat Cursor on macOS.
// Translated 1-to-1 from `shaders/wgsl/{cat,spark,dot,tex}.wgsl`.
// Matches `catcursor_core::rig::Uniforms` (256 B), `Prim` (80 B), and `powers::Spark` (48 B).

#include <metal_stdlib>
using namespace metal;

struct VertexIn {
    float2 position;
    float2 texcoord;
};

// ---------------------------------------------------------------------------
// 1. Cat SDF Companion Shader
// ---------------------------------------------------------------------------

struct FrameParams {
    float4x4 mvp;
    float4 bounds; // (minX, minY, maxX, maxY) in rig canvas coords
    float alpha;
    float _pad0;
    float _pad1;
    float _pad2;
};

struct CatUniforms {
    float4 view;
    float4 head_c;
    float4 head_f;
    float4 head_l;
    float4 head_u;
    float4 fur;
    float4 fur2;
    float4 eye;
    float4 pupil;
    float4 outline;
    float4 line;
    float4 inner;
    float4 acc;
    float4 p1;
    float4 p2;
    float4 p3;
};

struct Prim {
    float4 a;
    float4 b;
    float4 sh;
    float4 up;
    float4 info;
};

struct CatVsOut {
    float4 clip_pos [[position]];
    float2 v_px;
};

vertex CatVsOut cat_vs(
    uint vid [[vertex_id]],
    constant VertexIn *verts [[buffer(0)]],
    constant FrameParams &frame [[buffer(1)]]
) {
    CatVsOut out;
    VertexIn v = verts[vid];
    out.v_px = v.texcoord;
    out.clip_pos = frame.mvp * float4(v.position, 0.0, 1.0);
    return out;
}

static inline float cross2(float2 a, float2 b) {
    return a.x * b.y - a.y * b.x;
}

static inline float cone(float2 p, float2 a, float2 b, float ra, float rb) {
    float2 ba = b - a;
    float l2 = dot(ba, ba);
    float dr = ra - rb;
    if (l2 <= dr * dr + 1e-4) {
        return min(length(p - a) - ra, length(p - b) - rb);
    }
    float l = sqrt(l2);
    float2 d = ba / l;
    float2 q = p - a;
    float2 w = float2(abs(cross2(d, q)), dot(d, q));
    float s = dr / l;
    float c = sqrt(max(1.0 - s * s, 0.0));
    float k = dot(w, float2(-s, c));
    if (k < 0.0) { return length(w) - ra; }
    if (k > c * l) { return length(w - float2(0.0, l)) - rb; }
    return dot(w, float2(c, s)) - ra;
}

static inline float smin_cat(float a, float b, float k) {
    if (k < 0.01) { return min(a, b); }
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

static inline float cover_aa(float d, float aa) {
    return clamp(0.5 - d / aa, 0.0, 1.0);
}

static inline float hash2(float2 p) {
    return fract(sin(dot(p, float2(41.3, 289.1))) * 43758.5);
}

static float4 shade_cat(float2 at, constant CatUniforms &u, constant Prim *prims) {
    float s = u.view.x;
    float aa = 1.3 / s;
    float2 p = float2(at.x, u.view.y - at.y) / s;
    int n = min(int(u.view.z + 0.5), 96);

    float D = 1e3;
    float best = -1e4;
    float nearest = 1e3;
    float S = 1e3;
    float dh = 1e3;
    float headZ = -1e4;
    float dl = 1e3;
    float legZ = -1e4;
    float dEar = 1e3;
    float dEar2 = 1e3;
    float contact = 1e3;
    int win = 0;
    int nearIdx = 0;
    float wt = 0.0;
    float nt = 0.0;
    float3 nrm = float3(0.0, 0.0, 1.0);

    for (int i = 0; i < n; i++) {
        Prim q = prims[i];
        float d = cone(p, q.a.xy, q.b.xy, q.a.w, q.b.w);
        D = smin_cat(D, d, q.up.w);
        float2 ba = q.b.xy - q.a.xy;
        float t = clamp(dot(p - q.a.xy, ba) / max(dot(ba, ba), 1e-3), 0.0, 1.0);
        float r = mix(q.a.w, q.b.w, t);
        float z = mix(q.a.z, q.b.z, t);
        int part = int(q.info.x + 0.5);
        if (d < nearest) { nearest = d; nearIdx = i; nt = t; }
        if (d < 0.0) {
            float2 off = p - mix(q.a.xy, q.b.xy, t);
            float h = sqrt(max(r * r - dot(off, off), 0.0));
            float zz = z + h;
            if (zz > best) {
                best = zz;
                win = i;
                wt = t;
                nrm = float3(off, h) / max(r, 1e-4);
            }
        }
        if (part == 2) { if (d < dh) { dh = d; headZ = z; } }
        if ((part == 4 || part == 6) && d > 0.0 && d < dl) { dl = d; legZ = z; }
        if (part == 8) { if (q.info.w > 0.0) { dEar = min(dEar, d); } else { dEar2 = min(dEar2, d); } }
        if (p.y < 110.0) {
            float2 gy = float2(1.0, 2.1);
            float ds = cone(p * gy, q.sh.xy * gy, q.sh.zw * gy, q.a.w * 0.85, q.b.w * 0.85);
            S = smin_cat(S, ds, 6.0);
            if (part == 7) { contact = min(contact, ds); }
        }
    }

    if (best < -9e3) { win = nearIdx; wt = nt; }
    Prim w = prims[win];
    int part = int(w.info.x + 0.5);
    int pat = int(u.p1.x + 0.5);
    int animal = int(u.p3.z + 0.5);
    float T = mix(w.info.y, w.info.z, wt);
    float dorsal = dot(nrm, w.up.xyz);

    float3 vF = u.head_f.xyz;
    float3 vL = u.head_l.xyz;
    float3 vU = u.head_u.xyz;
    float2 hq = (p - u.head_c.xy) / u.head_c.w;
    float hh = 1.0 - dot(hq, hq);
    float3 hv = float3(hq, sqrt(max(hh, 0.0)));
    float f = dot(hv, vF);
    float l = dot(hv, vL);
    float uu = dot(hv, vU);
    bool isHead = (part == 2 || part == 12);

    float3 col = u.fur.rgb;
    float m = 0.0;
    if (part <= 9 || part == 12) {
        if (pat == 1) {
            float wv = 0.04 * sin(dorsal * 5.0);
            if (part == 0 || part == 1) {
                float off_p = (part == 1) ? 0.1 : 0.0;
                float b = abs(fract((T + off_p + wv) * 3.4) - 0.5) * 2.0;
                m = smoothstep(0.0, 0.12, b - mix(1.02, 0.60, clamp(dorsal * 0.75 + 0.55, 0.0, 1.0)));
            } else if (part == 9) {
                float b = abs(fract(T * 5.5) - 0.5) * 2.0;
                m = smoothstep(0.0, 0.15, b - 0.5);
            } else if (part >= 3 && part <= 6) {
                float b = abs(fract(T * 4.0 + 0.2) - 0.5) * 2.0;
                m = smoothstep(0.0, 0.15, b - 0.72) * step(0.2, T);
            } else if (part == 2 && hh > 0.0) {
                for (int k = -1; k <= 1; k++) {
                    float len_k = (k == 0) ? 0.30 : 0.42;
                    m = max(m, (1.0 - smoothstep(0.03, 0.065, abs(l - float(k) * 0.2))) * smoothstep(len_k, len_k + 0.08, uu));
                }
                if (abs(l) > 0.72) {
                    m = max(m, 1.0 - smoothstep(0.03, 0.06, min(abs(uu - 0.02), abs(uu + 0.24))));
                }
            }
        } else if (pat == 2) {
            if (part == 0) { m = smoothstep(0.12, 0.2, -dorsal - 0.1); }
            if (part == 1) { m = smoothstep(0.0, 0.1, -dorsal - 0.15); }
            if (part == 7) { m = 1.0; }
            if (part == 4 || part == 6) { m = smoothstep(0.72, 0.76, T); }
            if (part == 9) { m = smoothstep(0.74, 0.76, T); }
            if (part == 2 && hh > 0.0 && f > 0.0) {
                float fox_mask = (animal == 1) ? 0.0 : 1.0;
                m = max(
                    smoothstep(0.0, 0.06, 0.50 - length(float2(l * 0.95, uu + 0.52))),
                    smoothstep(0.0, 0.03, 0.10 - abs(l) - max(0.0, uu) * 0.12) * step(uu, 0.7) * step(-0.5, uu) * fox_mask
                );
            }
            if (part == 12) { m = step(dorsal, 0.25); }
        } else if (pat == 3) {
            if (part == 0) { m = step(0.42, sin(T * 6.5 + 1.2) * 0.7 + dorsal * 0.75); }
            if (part == 2 && hh > 0.0) { m = step(0.0, l * 1.1 + uu * 0.55 - 0.28 + 0.06 * sin(uu * 9.0)); }
            if (part == 8) { m = (w.info.w > 0.0) ? 1.0 : 0.0; }
            if (part == 9) { m = step(0.35, T); }
            if (part == 5) { m = step(T, 0.3); }
            if (animal == 4 && part == 8) { m = 1.0; }
        } else if (pat == 4) {
            if (part >= 7 && part <= 9) { m = 1.0; }
            if (part == 4 || part == 6) { m = smoothstep(0.45, 1.0, T); }
            if (part == 2 && hh > 0.0) {
                float back_pen = (f < 0.0) ? 1.0 : 0.0;
                m = 1.0 - smoothstep(0.45, 0.95, length(float2(l, uu + 0.22)) + back_pen);
            }
            if (part == 12) { m = 1.0; }
        } else if (pat == 5) {
            float2 g = (part == 2)
                ? float2(l, uu) * 2.6 + 7.0
                : float2(T * 4.0 + float(part) * 3.1, dorsal * 2.1 + 9.0);
            float2 c = floor(g);
            float2 o = fract(g) - 0.5;
            float r = hash2(c);
            m = (r > 0.3) ? (1.0 - smoothstep(0.2, 0.28, length(o - (r - 0.5) * 0.3))) : 0.0;
            if (part == 2 && f > 0.3 && uu < 0.25) { m = 0.0; }
            if (part == 7) { m = 0.0; }
        } else if (pat >= 6) {
            if (part <= 1 || (part >= 3 && part <= 7)) { m = 1.0; }
            if (part == 2 && hh > 0.0 && f > 0.0) {
                float se = aa / u.head_c.w;
                if (pat == 6) {
                    m = cover_aa(max(abs(uu - 0.03) - 0.27 + 0.10 * abs(l) - 0.05 * smoothstep(0.12, 0.0, abs(l)), abs(l) - 0.93), se * 1.5);
                } else {
                    m = 1.0 - cover_aa(length(float2(l * 0.92, uu + 0.62)) - 0.46, se * 1.5);
                }
            } else if (part == 2 && pat == 7) {
                m = 1.0;
            }
            if (part == 2 && pat == 6 && hh > 0.0 && f <= 0.0) {
                m = 1.0 - smoothstep(0.08, 0.12, abs(uu - 0.03));
            }
            if (part == 8 && pat == 7) { m = 1.0; }
        }

        col = mix(col, u.fur2.rgb, clamp(m, 0.0, 1.0));
        if (pat >= 6) {
            float ac = 0.0;
            if (part == 7) { ac = 1.0; }
            else if (part == 4 || part == 6) { ac = smoothstep(0.70, 0.74, T); }
            else if (part == 0) { ac = 1.0 - smoothstep(0.055, 0.075, abs(T - 0.30)); }
            col = mix(col, u.acc.rgb, ac);
        }
        if (animal == 1 && part == 7 && pat < 6) { col = u.inner.rgb; }
        if (animal == 3 && part == 12) { col = u.fur2.rgb; }
        if (animal == 8 && pat < 6) {
            if (part == 7) { col = u.inner.rgb; }
            if (part == 9) { col = mix(u.inner.rgb, u.line.rgb, smoothstep(0.86, 0.94, fract(T * 7.5)) * 0.45); }
        }
        if (animal == 6 && pat == 0) {
            if (part == 2 && hh > 0.0 && f > 0.0) {
                float se = aa / u.head_c.w;
                float cheek = cover_aa(length(float2(l * 0.88, uu + 0.52)) - 0.52, se * 1.8);
                float brow = cover_aa(length(float2((abs(l) - 0.36) * 0.85, (uu - 0.25) * 1.9)) - 0.24, se * 1.8);
                float mask = max(
                    cover_aa(length(float2((abs(l) - 0.42) * 0.82, (uu + 0.02) * 1.45)) - 0.36, se * 1.6),
                    cover_aa(max(abs(l) - 0.095, abs(uu - 0.16) - 0.34), se * 1.6)
                );
                col = mix(mix(col, u.inner.rgb, max(cheek, brow)), u.fur2.rgb, mask);
            }
            if (part == 12) { col = mix(u.inner.rgb, u.fur2.rgb, smoothstep(0.25, 0.65, dorsal) * 0.7); }
            if (part == 7) { col = u.fur2.rgb; }
            if (part == 8) {
                float d_e = (w.info.w > 0.0) ? dEar : dEar2;
                col = mix(u.fur2.rgb, u.inner.rgb, clamp(1.0 - cover_aa(d_e + 2.4, aa * 1.8), 0.0, 1.0));
            }
            if (part == 9) { col = mix(col, u.fur2.rgb, clamp(smoothstep(0.44, 0.52, fract(T * 4.2)) + smoothstep(0.84, 0.90, T), 0.0, 1.0)); }
        }
        if (part == 8 && animal != 4 && !(animal == 6 && pat == 0)) {
            float d = (w.info.w > 0.0) ? dEar : dEar2;
            float low = (animal == 3) ? 1.0 : smoothstep(0.12, 0.5, T);
            float inset = (animal == 8) ? 1.5 : 2.9;
            col = mix(col, u.inner.rgb, cover_aa(d + inset, aa * 2.0) * smoothstep(0.15, 0.4, vF.z) * low);
        }
    } else if (part == 10) {
        col = u.acc.rgb * mix(0.86, 1.0, clamp(nrm.y + 0.7, 0.0, 1.0));
    } else if (part == 11) {
        col = float3(0.985, 0.98, 0.96) * mix(0.9, 1.0, clamp(nrm.y + 0.8, 0.0, 1.0));
    }
    if (part == 11 && u.p2.z < 5.0 && u.p3.w == 1.0) {
        col = float3(0.95, 0.75, 0.25) * mix(0.8, 1.05, clamp(nrm.y + 0.7, 0.0, 1.0));
    }

    col = col * mix(float3(0.945, 0.925, 0.90), float3(1.0), smoothstep(-3.0, -0.6, (p.y - u.head_c.y) / u.head_c.w));

    if (!isHead && part != 8 && part < 10 && headZ > best && dh > 0.0) {
        float2 dp = p - u.head_c.xy;
        float2 ndp = dp / max(length(dp), 1e-4);
        col = mix(col, u.line.rgb, cover_aa(abs(dh - 0.5) - 0.3, aa) * 0.85 * smoothstep(0.12, 0.4, vF.z) * smoothstep(-0.35, 0.75, dot(ndp, normalize(float2(-vF.x, -0.45)))));
    }
    if (part < 8 && !isHead && legZ + 2.0 > best && dl < 2.0) {
        col = mix(col, u.line.rgb, cover_aa(abs(dl - 0.4) - 0.25, aa) * 0.55);
    }

    if (isHead && hh > 0.0 && f > 0.0) {
        float es = 0.245 * u.p2.w;
        float ex = 0.43;
        float2 e = float2(abs(l) - ex, uu - 0.03) / es;
        float fw = max(aa / u.head_c.w / es * 1.1 / max(0.3, abs(f)), 0.02);
        if (abs(l) < 1.0) {
            int mode = int(u.p1.z + 0.5);
            float open = u.p1.w;
            if (mode == 0 && open < 0.25) { mode = 2; }
            if (mode == 0) {
                float2 g = float2(e.x, e.y / mix(0.4, 1.0, open));
                float r = length(g);
                col = mix(col, u.eye.rgb, cover_aa(r - 1.0, fw));
                col = mix(col, u.pupil.rgb, cover_aa(r - u.p3.y, fw));
                float gl = (u.p3.y > 0.8) ? 0.24 : 0.15;
                col = mix(col, float3(1.0), cover_aa(length(g - float2(-0.24, 0.30)) - gl, fw));
            } else if (mode == 3) {
                float r = length(e);
                float dir_l = (l > 0.0) ? 1.0 : -1.0;
                float a = atan2(e.y, e.x) / 6.28318 * dir_l;
                float sp = abs(fract(r * 2.1 - a - u.view.w * 1.5) - 0.5) * 2.0;
                col = mix(col, u.eye.rgb, cover_aa(r - 1.05, fw) * smoothstep(0.35, 0.6, sp));
            } else {
                float sg = (mode == 1) ? 1.0 : -1.0;
                float2 g = float2(e.x, e.y * sg + 0.45);
                float arc = max(abs(length(g) - 1.0) - 0.17, -(g.y - 0.25));
                float3 ec = (dot(abs(u.eye.rgb - u.fur.rgb), float3(1.0)) > 0.5 && u.p3.y < 0.8)
                    ? u.eye.rgb : u.pupil.rgb;
                if (dot(abs(ec - u.fur.rgb), float3(1.0)) < 0.3) { ec = u.eye.rgb; }
                col = mix(col, ec, cover_aa(arc, fw));
            }
        }
        float fa = aa / u.head_c.w * 1.2;
        if (u.p2.x > 0.03) {
            float k = u.p2.x;
            float2 g = float2(l, uu + 0.42);
            float mth = max(length(g / float2(0.20, 0.30 * k)) - 1.0, (g.y - 0.12 * k) / 0.2) * 0.2;
            col = mix(col, float3(0.66, 0.13, 0.18), cover_aa(mth, fa));
            col = mix(col, float3(0.95, 0.50, 0.52), cover_aa(max(mth, (length((g + float2(0.0, 0.22 * k)) / float2(0.13, 0.12)) - 1.0) * 0.12), fa));
            float tooth = max(abs(abs(l) - 0.09) - 0.035 * clamp((g.y + 0.02) / (0.12 * k), 0.0, 1.0), -g.y - 0.02);
            col = mix(col, float3(1.0), cover_aa(max(tooth, mth), fa) * step(0.4, k));
        }
        if (u.p2.y >= 0.0) {
            float2 g = float2(l, uu - 0.52);
            float r = length(g);
            float a = atan2(g.x, g.y) / 6.28318;
            float cell = floor(a * 8.0 + 0.5);
            float ca = cell / 8.0 * 6.28318;
            float2 c = float2(sin(ca), cos(ca)) * 0.155;
            float on = fract(cell / 8.0 - u.p2.y);
            float3 sc = (dot(u.fur.rgb, float3(0.33)) > 0.5) ? float3(0.1) : float3(1.0);
            col = mix(col, sc, cover_aa(length(g - c) - 0.036, fa) * mix(0.15, 1.0, on * on) * step(r, 0.3));
        }
    }

    if ((u.p2.z > 0.0 || animal == 1 || animal == 4 || animal == 6 || animal == 8) && isHead && vF.z > -0.25) {
        float reach = 0.97;
        if (animal == 8) { reach = 1.40; }
        else if (animal == 1) { reach = 1.34; }
        else if (animal == 4) { reach = 1.36; }
        else if (animal == 6) { reach = 1.18; }
        else if (animal == 3) { reach = 1.12; }
        float ny = (reach > 1.05) ? 0.24 : 0.26;
        float2 c = u.head_c.xy + (vF.xy * reach - vU.xy * ny) * u.head_c.w;
        float2 g = (p - c) / u.head_c.w;
        float3 nc = (animal == 8) ? u.inner.rgb
            : ((reach > 1.05) ? float3(0.1, 0.07, 0.07) : float3(0.93, 0.50, 0.55));
        float w2 = ((animal == 8) ? 0.21 : ((reach > 1.05) ? 0.15 : 0.085)) * max(0.55, abs(vF.z));
        float h2 = (animal == 8) ? 0.16 : ((reach > 1.05) ? 0.11 : 0.06);
        col = mix(col, nc, cover_aa((length(g / float2(w2, h2)) - 1.0) * h2, aa / u.head_c.w));
    }

    float inside = cover_aa(D, aa);
    float ow = u.p1.y;
    float rim = cover_aa(D - ow, aa);
    float shadow = u.p3.x * (0.85 * smoothstep(9.0, -12.0, S) + 0.75 * smoothstep(8.0, -5.0, contact));
    float halo = 0.10 * smoothstep(ow + 3.5, ow, D);
    float4 c = float4(0.0, 0.0, 0.0, max(shadow, halo));
    c = c * (1.0 - rim) + float4(u.outline.rgb, 1.0) * rim;
    c = c * (1.0 - inside) + float4(col, 1.0) * inside;
    return c;
}

fragment float4 cat_fs(
    CatVsOut in [[stage_in]],
    constant FrameParams &frame [[buffer(1)]],
    constant CatUniforms &u [[buffer(2)]],
    constant Prim *prims [[buffer(3)]]
) {
    float2 p0 = float2(in.v_px.x, u.view.y - in.v_px.y) / u.view.x;
    if (p0.x < frame.bounds.x || p0.x > frame.bounds.z || p0.y < frame.bounds.y || p0.y > frame.bounds.w) {
        discard_fragment();
    }
    float4 c = shade_cat(in.v_px, u, prims);
    float3 e = fwidth(c.rgb);
    if (max(e.x, max(e.y, e.z)) >= 0.06) {
        c = (shade_cat(in.v_px + float2(-0.125, -0.375), u, prims)
           + shade_cat(in.v_px + float2( 0.375, -0.125), u, prims)
           + shade_cat(in.v_px + float2(-0.375,  0.125), u, prims)
           + shade_cat(in.v_px + float2( 0.125,  0.375), u, prims)) * 0.25;
    }
    if (c.a <= 0.002) {
        discard_fragment();
    }
    return c * frame.alpha;
}

// ---------------------------------------------------------------------------
// 2. Batched Superhero Spark Shader
// ---------------------------------------------------------------------------

struct SparkParams {
    float4x4 mvp;
    float alpha;
    float _pad0;
    float _pad1;
    float _pad2;
};

struct Spark {
    float4 ab;
    float4 color;
    float4 shape;
};

struct SparkVsOut {
    float4 clip_pos [[position]];
    float2 v_world;
    float4 v_ab [[flat]];
    float4 v_color [[flat]];
    float4 v_shape [[flat]];
};

vertex SparkVsOut spark_vs(
    uint vid [[vertex_id]],
    constant VertexIn *verts [[buffer(0)]],
    constant SparkParams &params [[buffer(1)]],
    constant Spark *sparks [[buffer(2)]]
) {
    VertexIn v = verts[vid];
    uint idx = min(uint(v.texcoord.x + 0.5), 191u);
    Spark sp = sparks[idx];
    SparkVsOut out;
    out.v_world = v.position;
    out.v_ab = sp.ab;
    out.v_color = sp.color;
    out.v_shape = sp.shape;
    out.clip_pos = params.mvp * float4(v.position, 0.0, 1.0);
    return out;
}

fragment float4 spark_fs(
    SparkVsOut in [[stage_in]],
    constant SparkParams &params [[buffer(1)]]
) {
    float2 a = in.v_ab.xy;
    float2 b = in.v_ab.zw;
    float2 p = in.v_world;
    float aa = max(length(fwidth(p)) * 0.7, 0.7);
    float r = in.v_shape.x;
    float A = in.v_color.a * params.alpha;
    float3 col = in.v_color.rgb;
    int kind = int(in.v_shape.z + 0.5);

    if (kind == 0) {
        float2 ba = b - a;
        float t = clamp(dot(p - a, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
        float w = mix(in.v_shape.x, in.v_shape.y, t);
        float d = length(p - a - ba * t);
        float edge = clamp(0.5 - (d - w * 1.25 - 0.5) / aa, 0.0, 1.0);
        float glow = 0.34 * exp(-d * d / (w * w * 5.0 + 2.0)) * step(0.05, w);
        float al = max(edge, glow) * A;
        return float4(col * al, al);
    }
    if (kind == 7) {
        float2 ba = b - a;
        float t = clamp(dot(p - a, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
        float al = clamp(0.5 - (length(p - a - ba * t) - mix(in.v_shape.x, in.v_shape.y, t) * 0.55) / aa, 0.0, 1.0) * A;
        return float4(al);
    }

    float2 q = float2(p.x - a.x, -(p.y - a.y)) / max(r, 0.01);
    float e = aa / max(r, 0.01);
    float cs = cos(in.v_shape.w);
    float sn = sin(in.v_shape.w);
    float2 g = float2(q.x * cs + q.y * sn, -q.x * sn + q.y * cs);

    if (kind == 1) {
        float d = length(float2(q.x * (1.0 + max(0.0, q.y) * 0.55), q.y * ((q.y > 0.0) ? 0.78 : 1.0)));
        float al = smoothstep(1.0, 0.72, d) * A;
        return float4(mix(col, float3(1.0, 0.96, 0.72), smoothstep(0.62, 0.1, length(q + float2(0.0, 0.22)))) * al, al);
    }
    if (kind == 2) {
        float an = atan2(g.y, g.x);
        float s6 = 3.14159 / 3.0;
        an = abs(fract(an / s6 + 0.5) - 0.5) * s6;
        float2 h = length(g) * float2(cos(an), sin(an));
        float d = max(h.y - 0.09, h.x - 1.0);
        float2 n = h - float2(0.52, 0.0);
        d = min(d, max(abs(n.y - n.x) - 0.09, max(n.x - 0.26, -n.x)));
        float in1 = clamp(0.5 - d / e, 0.0, 1.0);
        float rim = clamp(0.5 - (d - 0.13) / e, 0.0, 1.0) * 0.85;
        float al = max(in1, rim) * A;
        return float4(mix(col, float3(1.0), in1) * al, al);
    }
    if (kind == 3) {
        float2 h = abs(g);
        float d = (sqrt(h.x) + sqrt(h.y)) - 1.0;
        float al = clamp(0.5 - d / (e * 1.5 + 0.02), 0.0, 1.0);
        float glow = 0.25 * exp(-dot(g, g) * 5.0);
        float k = max(al, glow) * A;
        return float4(mix(col, float3(1.0), smoothstep(-0.35, -0.75, d)) * k, k);
    }
    if (kind == 4) {
        float2 h = float2(q.x, q.y / 0.5);
        float d = abs(length(h) - 0.86) - 0.09;
        float al = clamp(0.5 - d / (e * 1.6), 0.0, 1.0) * A * 0.9;
        return float4(col * al, al);
    }
    if (kind == 5) {
        float d = min(length(g - float2(0.25, 0.1)) / 0.72,
                  min(length(g + float2(0.32, -0.08)) / 0.62,
                      length(g + float2(0.0, 0.28)) / 0.66));
        float al = smoothstep(1.0, 0.55, d) * A;
        return float4(col * al, al);
    }
    float d = max(max(abs(g.x), abs(g.y)), (abs(g.x) + abs(g.y)) * 0.72) - 0.8;
    float inn = clamp(0.5 - (d + 0.16) / e, 0.0, 1.0);
    float all_a = clamp(0.5 - d / e, 0.0, 1.0) * A;
    float3 shade_c = col * ((q.y > 0.0) ? 1.12 : 0.85);
    return float4(mix(float3(0.98, 0.97, 0.95), shade_c, inn) * all_a, all_a);
}

// ---------------------------------------------------------------------------
// 3. Pointer Click Dot Shader
// ---------------------------------------------------------------------------

struct DotParams {
    float4x4 mvp;
    float radius;
    float alpha;
    float _pad0;
    float _pad1;
};

struct DotVsOut {
    float4 clip_pos [[position]];
    float2 v_px;
};

vertex DotVsOut dot_vs(
    uint vid [[vertex_id]],
    constant VertexIn *verts [[buffer(0)]],
    constant DotParams &params [[buffer(1)]]
) {
    VertexIn v = verts[vid];
    DotVsOut out;
    out.v_px = v.texcoord;
    out.clip_pos = params.mvp * float4(v.position, 0.0, 1.0);
    return out;
}

fragment float4 dot_fs(
    DotVsOut in [[stage_in]],
    constant DotParams &params [[buffer(1)]]
) {
    float d = length(in.v_px);
    float aa = max(length(fwidth(in.v_px)) * 0.7, 0.7);
    float shadow = 0.30 * smoothstep(params.radius + 2.4, params.radius - 0.4, d);
    float ring = clamp(0.5 - (d - params.radius) / aa, 0.0, 1.0);
    float inner = clamp(0.5 - (d - (params.radius - 1.5)) / aa, 0.0, 1.0);

    float4 c = float4(0.0, 0.0, 0.0, shadow);
    c = c * (1.0 - ring) + float4(1.0, 1.0, 1.0, 1.0) * ring;
    c = c * (1.0 - inner) + float4(0.25, 0.25, 0.25, 0.95) * inner;
    return c * params.alpha;
}

// ---------------------------------------------------------------------------
// 4. Premultiplied RGBA8 Texture Blit Shader (2D FX, Toys, Stickers, Yarn)
// ---------------------------------------------------------------------------

struct TexParams {
    float4x4 mvp;
    float alpha;
    float _pad0;
    float _pad1;
    float _pad2;
};

struct TexVsOut {
    float4 clip_pos [[position]];
    float2 v_uv;
};

vertex TexVsOut tex_vs(
    uint vid [[vertex_id]],
    constant VertexIn *verts [[buffer(0)]],
    constant TexParams &params [[buffer(1)]]
) {
    VertexIn v = verts[vid];
    TexVsOut out;
    out.v_uv = v.texcoord;
    out.clip_pos = params.mvp * float4(v.position, 0.0, 1.0);
    return out;
}

fragment float4 tex_fs(
    TexVsOut in [[stage_in]],
    constant TexParams &params [[buffer(1)]],
    texture2d<float> u_tex [[texture(0)]],
    sampler u_sampler [[sampler(0)]]
) {
    return u_tex.sample(u_sampler, in.v_uv) * params.alpha;
}
