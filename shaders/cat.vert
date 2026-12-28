// Prepended with #version 330 core or #version 300 es by CatCursorEffect
layout(location = 0) in vec2 position;
layout(location = 1) in vec2 texcoord;

uniform mat4 modelViewProjectionMatrix;

out vec2 vPx;

void main() {
    vPx = texcoord;
    gl_Position = modelViewProjectionMatrix * vec4(position, 0.0, 1.0);
}
