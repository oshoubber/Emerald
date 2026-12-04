#version 330 core
// React Bits CrystalizedBall (David Haz), adapted from Atlas. See assets/ReactBits-LICENSE.txt.


#define uShape (0.0)

in vec2 pointUV; in vec3 vColor;
in float vSize;

out vec4 fragColor;

void main() {
  vec2 q = (pointUV - 0.5) * (vSize + 2.0);
  float half_ = vSize * 0.5;
  float cover;
  if (uShape < 0.5) {
    // Integrate a pixel-sized footprint so tiny square grains keep their
    // relative brightness when the ball is embedded in the graph.
    vec2 c = max(vec2(0.0), min(q + 0.5, vec2(half_)) - max(q - 0.5, vec2(-half_)));
    cover = c.x * c.y;
  } else {
    cover = clamp(half_ - length(q) + 0.5, 0.0, 1.0);
  }
  if (cover <= 0.0) discard;
  fragColor = vec4(vColor * cover, 0.0);
}
