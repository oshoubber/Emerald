#version 330 core
// React Bits CrystalizedBall (David Haz), adapted from Atlas. See assets/ReactBits-LICENSE.txt.

layout(location=0) in vec4 aHome;
layout(location=1) in vec4 aSeed;
const vec2 corners[4]=vec2[4](vec2(-1,-1),vec2(1,-1),vec2(-1,1),vec2(1,1));
#define corner corners[gl_VertexID]

flat out vec4 grainHome, grainSeed;
void main() {
    ivec2 cell = ivec2(gl_InstanceID % 256, gl_InstanceID / 256);
    vec2 pixel = vec2(cell) + 0.5 + 0.5 * corner;
    gl_Position = vec4(2.0 * pixel / vec2(256.0, 59.0) - 1.0, 0.0, 1.0);
    grainHome = aHome;
    grainSeed = aSeed;
}
