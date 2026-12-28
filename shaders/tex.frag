// Prepended with #version 330 core or #version 300 es by CatCursorEffect
// Blits a premultiplied RGBA8 QImage texture (2D effects, toys, stickers, yarn ball)
in vec2 vPx;
out vec4 fragColor;

uniform sampler2D uTex;
uniform float uAlpha;

void main() {
    fragColor = texture(uTex, vPx) * uAlpha;
}
