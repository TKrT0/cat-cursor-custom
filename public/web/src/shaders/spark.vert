// Prepended with #version 330 core or #version 300 es by CatCursorEffect
// Batched single-draw-call vertex shader for all superhero sparks.
layout(location = 0) in vec2 position;
layout(location = 1) in vec2 texcoord; // texcoord.x = spark index in uSparksTex

uniform mat4 modelViewProjectionMatrix;
uniform sampler2D uSparksTex; // 3 x MAX_SPARKS RGBA32F: col 0=ab, 1=color, 2=shape

out vec2 vWorld;
flat out vec4 vAb;
flat out vec4 vColor;
flat out vec4 vShape;

void main() {
    int idx = int(texcoord.x + 0.5);
    vWorld = position;
    vAb    = texelFetch(uSparksTex, ivec2(0, idx), 0);
    vColor = texelFetch(uSparksTex, ivec2(1, idx), 0);
    vShape = texelFetch(uSparksTex, ivec2(2, idx), 0);
    gl_Position = modelViewProjectionMatrix * vec4(position, 0.0, 1.0);
}
