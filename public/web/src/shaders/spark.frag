// Prepended with #version 330 core or #version 300 es by CatCursorEffect
// 1-to-1 GLSL port of Powers.swift sparkShader (lightning, fire, ice, quake, shadow, stars).

in vec2 vWorld;
flat in vec4 vAb;
flat in vec4 vColor;
flat in vec4 vShape;

out vec4 fragColor;

uniform float uAlpha;

void main() {
    vec2 a = vAb.xy;
    vec2 b = vAb.zw;
    vec2 p = vWorld;
    float aa = max(length(fwidth(p)) * 0.7, 0.7);
    float r = vShape.x;
    float A = vColor.a * uAlpha;
    vec3 col = vColor.rgb;
    int kind = int(vShape.z + 0.5);

    if (kind == 0) {
        vec2 ba = b - a;
        float t = clamp(dot(p - a, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
        float w = mix(vShape.x, vShape.y, t);
        float d = length(p - a - ba * t);
        float edge = clamp(0.5 - (d - w * 1.25 - 0.5) / aa, 0.0, 1.0);
        float glow = 0.34 * exp(-d * d / (w * w * 5.0 + 2.0)) * step(0.05, w);
        float al = max(edge, glow) * A;
        fragColor = vec4(col * al, al);
        return;
    }
    if (kind == 7) {
        vec2 ba = b - a;
        float t = clamp(dot(p - a, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
        float al = clamp(0.5 - (length(p - a - ba * t) - mix(vShape.x, vShape.y, t) * 0.55) / aa, 0.0, 1.0) * A;
        fragColor = vec4(al);
        return;
    }

    // Note: world Y is screen-down in KWin, so flip local Y so flames rise & stars orient upright.
    vec2 q = vec2(p.x - a.x, -(p.y - a.y)) / max(r, 0.01);
    float e = aa / max(r, 0.01);
    float cs = cos(vShape.w), sn = sin(vShape.w);
    vec2 g = vec2(q.x * cs + q.y * sn, -q.x * sn + q.y * cs);

    if (kind == 1) {
        float d = length(vec2(q.x * (1.0 + max(0.0, q.y) * 0.55), q.y * (q.y > 0.0 ? 0.78 : 1.0)));
        float al = smoothstep(1.0, 0.72, d) * A;
        fragColor = vec4(mix(col, vec3(1.0, 0.96, 0.72), smoothstep(0.62, 0.1, length(q + vec2(0.0, 0.22)))) * al, al);
        return;
    }
    if (kind == 2) {
        float an = atan(g.y, g.x);
        float s6 = 3.14159 / 3.0;
        an = abs(fract(an / s6 + 0.5) - 0.5) * s6;
        vec2 h = length(g) * vec2(cos(an), sin(an));
        float d = max(h.y - 0.09, h.x - 1.0);
        vec2 n = h - vec2(0.52, 0.0);
        d = min(d, max(abs(n.y - n.x) - 0.09, max(n.x - 0.26, -n.x)));
        float in1 = clamp(0.5 - d / e, 0.0, 1.0);
        float rim = clamp(0.5 - (d - 0.13) / e, 0.0, 1.0) * 0.85;
        float al = max(in1, rim) * A;
        fragColor = vec4(mix(col, vec3(1.0), in1) * al, al);
        return;
    }
    if (kind == 3) {
        vec2 h = abs(g);
        float d = (sqrt(h.x) + sqrt(h.y)) - 1.0;
        float al = clamp(0.5 - d / (e * 1.5 + 0.02), 0.0, 1.0);
        float glow = 0.25 * exp(-dot(g, g) * 5.0);
        float k = max(al, glow) * A;
        fragColor = vec4(mix(col, vec3(1.0), smoothstep(-0.35, -0.75, d)) * k, k);
        return;
    }
    if (kind == 4) {
        vec2 h = vec2(q.x, q.y / 0.5);
        float d = abs(length(h) - 0.86) - 0.09;
        float al = clamp(0.5 - d / (e * 1.6), 0.0, 1.0) * A * 0.9;
        fragColor = vec4(col * al, al);
        return;
    }
    if (kind == 5) {
        float d = min(length(g - vec2(0.25, 0.1)) / 0.72, min(length(g + vec2(0.32, -0.08)) / 0.62, length(g + vec2(0.0, 0.28)) / 0.66));
        float al = smoothstep(1.0, 0.55, d) * A;
        fragColor = vec4(col * al, al);
        return;
    }
    float d = max(max(abs(g.x), abs(g.y)), (abs(g.x) + abs(g.y)) * 0.72) - 0.8;
    float inn = clamp(0.5 - (d + 0.16) / e, 0.0, 1.0);
    float all = clamp(0.5 - d / e, 0.0, 1.0) * A;
    fragColor = vec4(mix(vec3(0.98, 0.97, 0.95), col * (q.y > 0.0 ? 1.12 : 0.85), inn) * all, all);
}
