// Prepended with #version 330 core or #version 300 es by CatCursorEffect
// 1-to-1 GLSL port of brocketdesign/cat-cursor Metal/HLSL SDF character shader.

in vec2 vPx;
out vec4 fragColor;

uniform vec4 u[16];
uniform vec4 uBounds; // Tight canvas AABB (minX, minY, maxX, maxY) for instant empty-pixel discard
uniform sampler2D uPrimsTex; // 5 x MAX_PRIMS RGBA32F: col 0=a, 1=b, 2=sh, 3=up, 4=info
uniform float uAlpha;

struct Prim {
    vec4 a;
    vec4 b;
    vec4 sh;
    vec4 up;
    vec4 info;
};

Prim fetchPrim(int i) {
    Prim q;
    q.a    = texelFetch(uPrimsTex, ivec2(0, i), 0);
    q.b    = texelFetch(uPrimsTex, ivec2(1, i), 0);
    q.sh   = texelFetch(uPrimsTex, ivec2(2, i), 0);
    q.up   = texelFetch(uPrimsTex, ivec2(3, i), 0);
    q.info = texelFetch(uPrimsTex, ivec2(4, i), 0);
    return q;
}

float cross2(vec2 a, vec2 b) { return a.x * b.y - a.y * b.x; }

// Exact distance to a capsule whose ends have different radii.
float cone(vec2 p, vec2 a, vec2 b, float ra, float rb) {
    vec2 ba = b - a;
    float l2 = dot(ba, ba);
    float dr = ra - rb;
    if (l2 <= dr * dr + 1e-4) {
        return min(length(p - a) - ra, length(p - b) - rb);
    }
    float l = sqrt(l2);
    vec2 d = ba / l;
    vec2 q = p - a;
    vec2 w = vec2(abs(cross2(d, q)), dot(d, q));
    float s = dr / l;
    float c = sqrt(max(1.0 - s * s, 0.0));
    float k = dot(w, vec2(-s, c));
    if (k < 0.0) return length(w) - ra;
    if (k > c * l) return length(w - vec2(0.0, l)) - rb;
    return dot(w, vec2(c, s)) - ra;
}

float smin(float a, float b, float k) {
    if (k < 0.01) return min(a, b);
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

float cover(float d, float aa) { return clamp(0.5 - d / aa, 0.0, 1.0); }

float hash2(vec2 p) { return fract(sin(dot(p, vec2(41.3, 289.1))) * 43758.5); }

vec4 shade(vec2 at) {
    vec4 uView    = u[0];
    vec4 uHeadC   = u[1];
    vec4 uHeadF   = u[2];
    vec4 uHeadL   = u[3];
    vec4 uHeadU   = u[4];
    vec4 uFur     = u[5];
    vec4 uFur2    = u[6];
    vec4 uEye     = u[7];
    vec4 uPupil   = u[8];
    vec4 uOutline = u[9];
    vec4 uLine    = u[10];
    vec4 uInner   = u[11];
    vec4 uAcc     = u[12];
    vec4 uP1      = u[13];
    vec4 uP2      = u[14];
    vec4 uP3      = u[15];

    float s = uView.x;
    float aa = 1.3 / s;
    vec2 p = vec2(at.x, uView.y - at.y) / s;
    int n = int(uView.z + 0.5);

    float D = 1e3, best = -1e4, nearest = 1e3, S = 1e3, dh = 1e3, headZ = -1e4, dl = 1e3, legZ = -1e4;
    float dEar = 1e3, dEar2 = 1e3, contact = 1e3;
    int win = 0, nearIdx = 0;
    float wt = 0.0, nt = 0.0;
    vec3 nrm = vec3(0.0, 0.0, 1.0);

    for (int i = 0; i < 96; i++) {
        if (i >= n) break;
        Prim q = fetchPrim(i);
        float d = cone(p, q.a.xy, q.b.xy, q.a.w, q.b.w);
        D = smin(D, d, q.up.w);
        vec2 ba = q.b.xy - q.a.xy;
        float t = clamp(dot(p - q.a.xy, ba) / max(dot(ba, ba), 1e-3), 0.0, 1.0);
        float r = mix(q.a.w, q.b.w, t);
        float z = mix(q.a.z, q.b.z, t);
        int part = int(q.info.x + 0.5);
        if (d < nearest) { nearest = d; nearIdx = i; nt = t; }
        if (d < 0.0) {
            vec2 off = p - mix(q.a.xy, q.b.xy, t);
            float h = sqrt(max(r * r - dot(off, off), 0.0));
            float zz = z + h;
            if (zz > best) { best = zz; win = i; wt = t; nrm = vec3(off, h) / max(r, 1e-4); }
        }
        if (part == 2) { if (d < dh) { dh = d; headZ = z; } }
        if ((part == 4 || part == 6) && d > 0.0 && d < dl) { dl = d; legZ = z; }
        if (part == 8) { if (q.info.w > 0.0) dEar = min(dEar, d); else dEar2 = min(dEar2, d); }
        if (p.y < 110.0) {
            vec2 gy = vec2(1.0, 2.1);
            float ds = cone(p * gy, q.sh.xy * gy, q.sh.zw * gy, q.a.w * 0.85, q.b.w * 0.85);
            S = smin(S, ds, 6.0);
            if (part == 7) contact = min(contact, ds);
        }
    }

    if (best < -9e3) { win = nearIdx; wt = nt; }
    Prim w = fetchPrim(win);
    int part = int(w.info.x + 0.5);
    int pat = int(uP1.x + 0.5);
    int animal = int(uP3.z + 0.5);
    float T = mix(w.info.y, w.info.z, wt);
    float dorsal = dot(nrm, w.up.xyz);

    vec3 vF = uHeadF.xyz;
    vec3 vL = uHeadL.xyz;
    vec3 vU = uHeadU.xyz;
    vec2 hq = (p - uHeadC.xy) / uHeadC.w;
    float hh = 1.0 - dot(hq, hq);
    vec3 hv = vec3(hq, sqrt(max(hh, 0.0)));
    float f = dot(hv, vF);
    float l = dot(hv, vL);
    float uu = dot(hv, vU);
    bool isHead = (part == 2 || part == 12);

    vec3 col = uFur.rgb;
    float m = 0.0;
    if (part <= 9 || part == 12) {
        if (pat == 1) {
            float wv = 0.04 * sin(dorsal * 5.0);
            if (part == 0 || part == 1) {
                float b = abs(fract((T + (part == 1 ? 0.1 : 0.0) + wv) * 3.4) - 0.5) * 2.0;
                m = smoothstep(0.0, 0.12, b - mix(1.02, 0.60, clamp(dorsal * 0.75 + 0.55, 0.0, 1.0)));
            } else if (part == 9) {
                float b = abs(fract(T * 5.5) - 0.5) * 2.0;
                m = smoothstep(0.0, 0.15, b - 0.5);
            } else if (part >= 3 && part <= 6) {
                float b = abs(fract(T * 4.0 + 0.2) - 0.5) * 2.0;
                m = smoothstep(0.0, 0.15, b - 0.72) * step(0.2, T);
            } else if (part == 2 && hh > 0.0) {
                for (int k = -1; k <= 1; k++) {
                    float len = (k == 0) ? 0.30 : 0.42;
                    m = max(m, (1.0 - smoothstep(0.03, 0.065, abs(l - float(k) * 0.2))) * smoothstep(len, len + 0.08, uu));
                }
                if (abs(l) > 0.72) {
                    m = max(m, 1.0 - smoothstep(0.03, 0.06, min(abs(uu - 0.02), abs(uu + 0.24))));
                }
            }
        } else if (pat == 2) {
            if (part == 0) m = smoothstep(0.12, 0.2, -dorsal - 0.1);
            if (part == 1) m = smoothstep(0.0, 0.1, -dorsal - 0.15);
            if (part == 7) m = 1.0;
            if (part == 4 || part == 6) m = smoothstep(0.72, 0.76, T);
            if (part == 9) m = smoothstep(0.74, 0.76, T);
            if (part == 2 && hh > 0.0 && f > 0.0) {
                m = max(
                    smoothstep(0.0, 0.06, 0.50 - length(vec2(l * 0.95, uu + 0.52))),
                    smoothstep(0.0, 0.03, 0.10 - abs(l) - max(0.0, uu) * 0.12) * step(uu, 0.7) * step(-0.5, uu) * (animal == 1 ? 0.0 : 1.0)
                );
            }
            if (part == 12) m = step(dorsal, 0.25);
        } else if (pat == 3) {
            if (part == 0) m = step(0.42, sin(T * 6.5 + 1.2) * 0.7 + dorsal * 0.75);
            if (part == 2 && hh > 0.0) m = step(0.0, l * 1.1 + uu * 0.55 - 0.28 + 0.06 * sin(uu * 9.0));
            if (part == 8) m = (w.info.w > 0.0) ? 1.0 : 0.0;
            if (part == 9) m = step(0.35, T);
            if (part == 5) m = step(T, 0.3);
            if (animal == 4 && part == 8) m = 1.0;
        } else if (pat == 4) {
            if (part >= 7 && part <= 9) m = 1.0;
            if (part == 4 || part == 6) m = smoothstep(0.45, 1.0, T);
            if (part == 2 && hh > 0.0) m = 1.0 - smoothstep(0.45, 0.95, length(vec2(l, uu + 0.22)) + (f < 0.0 ? 1.0 : 0.0));
            if (part == 12) m = 1.0;
        } else if (pat == 5) {
            vec2 g = (part == 2) ? (vec2(l, uu) * 2.6 + 7.0) : vec2(T * 4.0 + float(part) * 3.1, dorsal * 2.1 + 9.0);
            vec2 c = floor(g);
            vec2 o = fract(g) - 0.5;
            float r = hash2(c);
            m = (r > 0.3) ? (1.0 - smoothstep(0.2, 0.28, length(o - (r - 0.5) * 0.3))) : 0.0;
            if (part == 2 && f > 0.3 && uu < 0.25) m = 0.0;
            if (part == 7) m = 0.0;
        } else if (pat >= 6) {
            // Hero suit & mask/hood
            if (part <= 1 || (part >= 3 && part <= 7)) m = 1.0;
            if (part == 2 && hh > 0.0 && f > 0.0) {
                float se = aa / uHeadC.w;
                if (pat == 6) {
                    m = cover(max(abs(uu - 0.03) - 0.27 + 0.10 * abs(l) - 0.05 * smoothstep(0.12, 0.0, abs(l)), abs(l) - 0.93), se * 1.5);
                } else {
                    m = 1.0 - cover(length(vec2(l * 0.92, uu + 0.62)) - 0.46, se * 1.5);
                }
            } else if (part == 2 && pat == 7) {
                m = 1.0;
            }
            if (part == 2 && pat == 6 && hh > 0.0 && f <= 0.0) {
                m = 1.0 - smoothstep(0.08, 0.12, abs(uu - 0.03));
            }
            if (part == 8 && pat == 7) m = 1.0;
        }

        col = mix(col, uFur2.rgb, clamp(m, 0.0, 1.0));
        if (pat >= 6) {
            float ac = (part == 7) ? 1.0 : ((part == 4 || part == 6) ? smoothstep(0.70, 0.74, T) : (part == 0 ? 1.0 - smoothstep(0.055, 0.075, abs(T - 0.30)) : 0.0));
            col = mix(col, uAcc.rgb, ac);
        }
        if (animal == 1 && part == 7 && pat < 6) col = uInner.rgb;
        if (animal == 3 && part == 12) col = uFur2.rgb;
        if (animal == 6 && pat < 6) {
            // Chonky Raccoon (Manitas): clean solid coat (no body texture), white eyebrows & cheeks,
            // dark bandit mask + forehead bridge, white ear rims, dark paws, ringed tail.
            if (part == 2 && hh > 0.0 && f > 0.0) {
                float se = aa / uHeadC.w;
                // White lower cheeks & muzzle base
                float cheek = cover(length(vec2(l * 0.88, uu + 0.52)) - 0.52, se * 1.8);
                col = mix(col, uInner.rgb, cheek);
                // White eyebrow crescents above each eye
                float brow = cover(length(vec2((abs(l) - 0.36) * 0.85, (uu - 0.25) * 1.9)) - 0.24, se * 1.8);
                col = mix(col, uInner.rgb, brow);
                // Dark bandit mask around eyes + vertical forehead bridge
                float eyePatch = cover(length(vec2((abs(l) - 0.42) * 0.82, (uu + 0.02) * 1.45)) - 0.36, se * 1.6);
                float bridge = cover(max(abs(l) - 0.095, abs(uu - 0.16) - 0.34), se * 1.6);
                float mask = max(eyePatch, bridge);
                col = mix(col, uFur2.rgb, mask);
            }
            if (part == 12) {
                float noseBridge = smoothstep(0.25, 0.65, dorsal);
                col = mix(uInner.rgb, uFur2.rgb, noseBridge * 0.7);
            }
            if (part == 7) col = uFur2.rgb;
            if (part == 8) {
                float d = (w.info.w > 0.0) ? dEar : dEar2;
                float rimW = 1.0 - cover(d + 2.4, aa * 1.8);
                col = mix(uFur2.rgb, uInner.rgb, clamp(rimW, 0.0, 1.0));
            }
            if (part == 9) {
                float ring = smoothstep(0.44, 0.52, fract(T * 4.2)) + smoothstep(0.84, 0.90, T);
                col = mix(col, uFur2.rgb, clamp(ring, 0.0, 1.0));
            }
        }
        if (part == 8 && animal != 4 && animal != 6) {
            float d = (w.info.w > 0.0) ? dEar : dEar2;
            float low = (animal == 3) ? 1.0 : smoothstep(0.12, 0.5, T);
            col = mix(col, uInner.rgb, cover(d + 2.9, aa * 2.0) * smoothstep(0.15, 0.4, vF.z) * low);
        }
    } else if (part == 10) {
        col = uAcc.rgb * mix(0.86, 1.0, clamp(nrm.y + 0.7, 0.0, 1.0));
    } else if (part == 11) {
        col = vec3(0.985, 0.98, 0.96) * mix(0.9, 1.0, clamp(nrm.y + 0.8, 0.0, 1.0));
    }
    if (part == 11 && uP2.z < 5.0 && uP3.w == 1.0) {
        col = vec3(0.95, 0.75, 0.25) * mix(0.8, 1.05, clamp(nrm.y + 0.7, 0.0, 1.0));
    }

    // Gentle volume shading towards the ground
    col *= mix(vec3(0.945, 0.925, 0.90), vec3(1.0), smoothstep(-3.0, -0.6, (p.y - uHeadC.y) / uHeadC.w));

    // Soft overlap creases
    if (!isHead && part != 8 && part < 10 && headZ > best && dh > 0.0) {
        vec2 dp = p - uHeadC.xy;
        vec2 ndp = dp / max(length(dp), 1e-4);
        col = mix(col, uLine.rgb, cover(abs(dh - 0.5) - 0.3, aa) * 0.85 * smoothstep(0.12, 0.4, vF.z) * smoothstep(-0.35, 0.75, dot(ndp, normalize(vec2(-vF.x, -0.45)))));
    }
    if (part < 8 && !isHead && legZ + 2.0 > best && dl < 2.0) {
        col = mix(col, uLine.rgb, cover(abs(dl - 0.4) - 0.25, aa) * 0.55);
    }

    // Face
    if (isHead && hh > 0.0 && f > 0.0) {
        float es = 0.245 * uP2.w;
        float ex = 0.43;
        vec2 e = vec2(abs(l) - ex, uu - 0.03) / es;
        float fw = max(aa / uHeadC.w / es * 1.1 / max(0.3, abs(f)), 0.02);
        if (abs(l) < 1.0) {
            int mode = int(uP1.z + 0.5);
            float open = uP1.w;
            if (mode == 0 && open < 0.25) mode = 2;
            if (mode == 0) {
                vec2 g = vec2(e.x, e.y / mix(0.4, 1.0, open));
                float r = length(g);
                col = mix(col, uEye.rgb, cover(r - 1.0, fw));
                col = mix(col, uPupil.rgb, cover(r - uP3.y, fw));
                float gl = (uP3.y > 0.8) ? 0.24 : 0.15;
                col = mix(col, vec3(1.0), cover(length(g - vec2(-0.24, 0.30)) - gl, fw));
            } else if (mode == 3) {
                float r = length(e);
                float a = atan(e.y, e.x) / 6.28318 * (l > 0.0 ? 1.0 : -1.0);
                float sp = abs(fract(r * 2.1 - a - uView.w * 1.5) - 0.5) * 2.0;
                col = mix(col, uEye.rgb, cover(r - 1.05, fw) * smoothstep(0.35, 0.6, sp));
            } else {
                float sg = (mode == 1) ? 1.0 : -1.0;
                vec2 g = vec2(e.x, e.y * sg + 0.45);
                float arc = max(abs(length(g) - 1.0) - 0.17, -(g.y - 0.25));
                vec3 ec = (dot(abs(uEye.rgb - uFur.rgb), vec3(1.0)) > 0.5 && uP3.y < 0.8) ? uEye.rgb : uPupil.rgb;
                if (dot(abs(ec - uFur.rgb), vec3(1.0)) < 0.3) ec = uEye.rgb;
                col = mix(col, ec, cover(arc, fw));
            }
        }
        float fa = aa / uHeadC.w * 1.2;
        if (uP2.x > 0.03) {
            float k = uP2.x;
            vec2 g = vec2(l, uu + 0.42);
            float mth = max(length(g / vec2(0.20, 0.30 * k)) - 1.0, (g.y - 0.12 * k) / 0.2) * 0.2;
            col = mix(col, vec3(0.66, 0.13, 0.18), cover(mth, fa));
            col = mix(col, vec3(0.95, 0.50, 0.52), cover(max(mth, (length((g + vec2(0.0, 0.22 * k)) / vec2(0.13, 0.12)) - 1.0) * 0.12), fa));
            float tooth = max(abs(abs(l) - 0.09) - 0.035 * clamp((g.y + 0.02) / (0.12 * k), 0.0, 1.0), -g.y - 0.02);
            col = mix(col, vec3(1.0), cover(max(tooth, mth), fa) * step(0.4, k));
        }
        if (uP2.y >= 0.0) {
            vec2 g = vec2(l, uu - 0.52);
            float r = length(g);
            float a = atan(g.x, g.y) / 6.28318;
            float cell = floor(a * 8.0 + 0.5);
            float ca = cell / 8.0 * 6.28318;
            vec2 c = vec2(sin(ca), cos(ca)) * 0.155;
            float on = fract(cell / 8.0 - uP2.y);
            vec3 sc = (dot(uFur.rgb, vec3(0.33)) > 0.5) ? vec3(0.1) : vec3(1.0);
            col = mix(col, sc, cover(length(g - c) - 0.036, fa) * mix(0.15, 1.0, on * on) * step(r, 0.3));
        }
    }

    // Nose
    if ((uP2.z > 0.0 || animal == 1 || animal == 4 || animal == 6) && isHead && vF.z > -0.25) {
        float reach = (animal == 1) ? 1.34 : ((animal == 4) ? 1.36 : ((animal == 6) ? 1.18 : ((animal == 3) ? 1.12 : 0.97)));
        vec2 c = uHeadC.xy + (vF.xy * reach - vU.xy * (reach > 1.05 ? 0.24 : 0.26)) * uHeadC.w;
        vec2 g = (p - c) / uHeadC.w;
        vec3 nc = (reach > 1.05) ? vec3(0.1, 0.07, 0.07) : vec3(0.93, 0.50, 0.55);
        float w2 = (reach > 1.05 ? 0.15 : 0.085) * max(0.55, abs(vF.z));
        float h2 = (reach > 1.05) ? 0.11 : 0.06;
        col = mix(col, nc, cover((length(g / vec2(w2, h2)) - 1.0) * h2, aa / uHeadC.w));
    }

    float inside = cover(D, aa);
    float ow = uP1.y;
    float rim = cover(D - ow, aa);
    float shadow = uP3.x * (0.85 * smoothstep(9.0, -12.0, S) + 0.75 * smoothstep(8.0, -5.0, contact));
    float halo = 0.10 * smoothstep(ow + 3.5, ow, D);
    vec4 c = vec4(0.0, 0.0, 0.0, max(shadow, halo));
    c = c * (1.0 - rim) + vec4(uOutline.rgb, 1.0) * rim;
    c = c * (1.0 - inside) + vec4(col, 1.0) * inside;
    return c;
}

void main() {
    vec2 p0 = vec2(vPx.x, u[0].y - vPx.y) / u[0].x;
    if (p0.x < uBounds.x || p0.x > uBounds.z || p0.y < uBounds.y || p0.y > uBounds.w) {
        discard;
    }
    vec4 c = shade(vPx);
    vec3 e = fwidth(c.rgb);
    if (max(e.x, max(e.y, e.z)) >= 0.06) {
        c = (shade(vPx + vec2(-0.125, -0.375))
           + shade(vPx + vec2( 0.375, -0.125))
           + shade(vPx + vec2(-0.375,  0.125))
           + shade(vPx + vec2( 0.125,  0.375))) * 0.25;
    }
    if (c.a <= 0.002) {
        discard;
    }
    fragColor = c * uAlpha;
}
