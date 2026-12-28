// Prepended with #version 330 core or #version 300 es by CatCursorEffect
// Renders the subtle pointer dot (white ring, dark center, soft shadow)
in vec2 vPx;
out vec4 fragColor;

uniform float uRadius;
uniform float uAlpha;

void main() {
    float d = length(vPx);
    float aa = max(length(fwidth(vPx)) * 0.7, 0.7);
    float shadow = 0.30 * smoothstep(uRadius + 2.4, uRadius - 0.4, d);
    float ring = clamp(0.5 - (d - uRadius) / aa, 0.0, 1.0);
    float inner = clamp(0.5 - (d - (uRadius - 1.5)) / aa, 0.0, 1.0);

    vec4 c = vec4(0.0, 0.0, 0.0, shadow);
    c = c * (1.0 - ring) + vec4(1.0, 1.0, 1.0, 1.0) * ring;
    c = c * (1.0 - inner) + vec4(0.25, 0.25, 0.25, 0.95) * inner;
    fragColor = c * uAlpha;
}
