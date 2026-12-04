#version 330 core
// React Bits CrystalizedBall (David Haz), adapted from Atlas. See assets/ReactBits-LICENSE.txt.


uniform sampler2D tScene;
#define uLight (0.00000000)
#define uDecode (1.00000000)

uniform vec4 bounds;
uniform float opacity;
out vec4 fragColor;

vec3 soften(vec3 x) {
  vec3 over = max(x - 0.6, 0.0);
  return min(x, 0.6) + 0.4 * (1.0 - exp(-over / 0.4));
}

void main() {
  vec2 vUv=(gl_FragCoord.xy - bounds.xy) / bounds.zw;
  vec4 scene = texture(tScene, vUv) * uDecode;
  vec3 light = max(scene.rgb, 0.0);
  float peak = max(light.r, max(light.g, light.b));
  if (uLight > 0.5) {
    vec3 hue = light / max(peak, 1e-4);
    float cover = 1.0 - exp(-peak * 2.4);
    vec3 ink = hue * mix(0.92, 0.72, cover);
    float core = clamp(scene.a * 0.7, 0.0, 1.0) * cover;
    vec3 tint = mix(vec3(1.0), hue, 0.22);
    fragColor = vec4(tint * core + ink * cover * (1.0 - core), core + cover * (1.0 - core));
    return;
  }
  light += vec3(max(peak - 1.8, 0.0) * 0.25);
  vec3 shown = soften(light);
  // Keep the rim and bowl luminous, with a quiet area for the model label.
  vec2 q=(vUv - 0.5) / 0.39;
  float labelArea=1.0 - smoothstep(0.45,1.0,length(q * vec2(1.07,2.85)));
  shown *= 1.0 - 0.66 * labelArea;
  float dim=0.48 * labelArea;
  float strength=max(shown.r, max(shown.g, shown.b));
  fragColor=vec4(shown, mix(strength,1.0,dim)) * opacity;
}
