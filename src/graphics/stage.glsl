// React Bits Soft Aurora adapted for Emerald. See assets/ReactBits-LICENSE.txt.
// The approved preset fixes octave decay, layer offset, tilt and pointer influence at zero.
uniform vec2 uResolution;
uniform float uTime;
out vec4 fragColor;

#define TAU 6.28318

vec3 gradientHash(vec3 p) {
  vec2 hash = vec2(
    dot(p, vec3(127.1, 311.7, 234.6)),
    dot(p, vec3(269.5, 183.3, 198.3))
  );
  vec2 h = fract(sin(hash) * 43758.5453123);
  // The hash already gives cos(phi). Recover sin(phi) on [0, pi].
  float z = 2.0 * h.x - 1.0;
  float theta = TAU * h.y;
  return vec3(cos(theta) * sqrt(max(0.,1.-z*z)), sin(theta) * z, z);
}

float quinticSmooth(float t) {
  float t2 = t * t;
  float t3 = t * t2;
  return 6.0 * t3 * t2 - 15.0 * t2 * t2 + 10.0 * t3;
}

vec3 cosineGradient(float t, vec3 a, vec3 b, vec3 c, vec3 d) {
  return a + b * cos(TAU * (c * t + d));
}

float perlin3D(float amplitude, float frequency, float px, float py, float pz) {
  float x = px * frequency;
  float y = py * frequency;

  float fx = floor(x);
  float fy = floor(y);
  float fz = floor(pz);
  float cx = ceil(x);
  float cy = ceil(y);
  float cz = ceil(pz);

  vec3 g000 = gradientHash(vec3(fx, fy, fz));
  vec3 g100 = gradientHash(vec3(cx, fy, fz));
  vec3 g010 = gradientHash(vec3(fx, cy, fz));
  vec3 g110 = gradientHash(vec3(cx, cy, fz));
  vec3 g001 = gradientHash(vec3(fx, fy, cz));
  vec3 g101 = gradientHash(vec3(cx, fy, cz));
  vec3 g011 = gradientHash(vec3(fx, cy, cz));
  vec3 g111 = gradientHash(vec3(cx, cy, cz));

  float d000 = dot(g000, vec3(x - fx, y - fy, pz - fz));
  float d100 = dot(g100, vec3(x - cx, y - fy, pz - fz));
  float d010 = dot(g010, vec3(x - fx, y - cy, pz - fz));
  float d110 = dot(g110, vec3(x - cx, y - cy, pz - fz));
  float d001 = dot(g001, vec3(x - fx, y - fy, pz - cz));
  float d101 = dot(g101, vec3(x - cx, y - fy, pz - cz));
  float d011 = dot(g011, vec3(x - fx, y - cy, pz - cz));
  float d111 = dot(g111, vec3(x - cx, y - cy, pz - cz));

  float sx = quinticSmooth(x - fx);
  float sy = quinticSmooth(y - fy);
  float sz = quinticSmooth(pz - fz);

  float lx00 = mix(d000, d100, sx);
  float lx10 = mix(d010, d110, sx);
  float lx01 = mix(d001, d101, sx);
  float lx11 = mix(d011, d111, sx);

  float ly0 = mix(lx00, lx10, sy);
  float ly1 = mix(lx01, lx11, sy);

  return amplitude * mix(ly0, ly1, sz);
}

float auroraGlow(float t, vec2 uv) {
  vec2 samplePos = uv * 1.2;
  float noiseVal = perlin3D(2.3, 3.5, samplePos.x, samplePos.y, t);
  float yBand = uv.y * 10.0 - 0.49 * 10.0;
  return 0.3 * max(exp(1.05 * (1.0 - 1.1 * abs(noiseVal + yBand))), 0.0);
}

void main() {
  if (uTime < 0.) { fragColor = vec4(0.,0.,0.,1.); return; }
  vec2 uv = gl_FragCoord.xy / uResolution.xy;
  float flow = uTime * 0.42;
  float hue = flow * 2.1;
  float glow = auroraGlow(0.4 * flow, gl_FragCoord.xy / uResolution.y);
  // Keep a full palette in view as the hue travels across the soft band.
  float t = fract(uv.x + hue * 0.105 + (uv.y-0.49)*0.20);
  vec3 jade = vec3(.12,.91,.49);
  vec3 tint = mix(jade, vec3(.17,.87,.75), smoothstep(.07,.21,t));
  tint = mix(tint, vec3(.12,.78,.95), smoothstep(.21,.35,t));
  tint = mix(tint, vec3(.17,.49,1.), smoothstep(.35,.48,t));
  tint = mix(tint, vec3(.31,.37,.97), smoothstep(.54,.68,t));
  tint = mix(tint, vec3(.61,.37,.94), smoothstep(.68,.77,t));
  tint = mix(tint, vec3(.09,.72,.77), smoothstep(.77,.91,t));
  tint = mix(tint, jade, smoothstep(.91,1.,t));
  float grain = (fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0;
  float alpha = smoothstep(0., .68, glow);
  vec3 color = mix(tint, vec3(.84,.96,1.), .15 * smoothstep(.39,.84,glow))
             * (.46+.63*smoothstep(.13,.88,glow));

  // Composite the premultiplied canvas over the approved #020403 surface.
  vec3 backdrop = vec3(2.0, 4.0, 3.0) / 255.0;
  fragColor = vec4(clamp(0.78 * color * alpha + grain, 0.0, alpha) + backdrop * (1.0 - alpha), 1.0);
}
