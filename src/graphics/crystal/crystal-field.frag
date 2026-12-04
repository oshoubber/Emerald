#version 330 core
// React Bits CrystalizedBall (David Haz), adapted from Atlas. See assets/ReactBits-LICENSE.txt.


uniform vec2 uCenter;
uniform float uRadius;
#define uDpr (1.00000000)
#define uLine (max(0.6,uRadius*0.0035))
uniform float uTime;
#define uFrame (mod(floor(uTime*24.0),100000.0))
#define uBins (clamp(floor(6.2831853*uRadius/2.6+0.5),240.0,900.0))
#define uStrands (5.0)
uniform float uCrackle;
#define uFlares (0.50000000)
uniform float uGlow;
#define uHaze (0.7)
#define uFill (0.5)
#define uPresence (1.00000000)
#define uUnfold (1.00000000)
#define uBloom (1.00000000)
#define uInside (1.00000000)
#define uEncode (1.00000000)
#define uRim (vec3(0.360784,1.000000,0.784314))
#define uRimHot (vec3(0.821020,1.000000,0.939608))
#define uRimMid (vec3(0.306667,0.850000,0.666667))
#define uRimDeep (vec3(0.198431,0.550000,0.431373))
#define uSpark (vec3(0.648431,1.000000,0.881373))
#define uSparkGlow (vec3(0.000000,0.803007,0.598914))
#define uHazeColor (vec3(0.144314,0.400000,0.313725))
#define uEdgeColor (vec3(0.000000,0.604135,0.431564))
uniform vec4 uHeat;
#define uHarmonics (vec4[8](vec4(8.00000000,18.00000000,52.00000000,97.00000000),vec4(7.00000000,23.00000000,67.00000000,110.00000000),vec4(10.00000000,19.00000000,50.00000000,82.00000000),vec4(6.00000000,30.00000000,67.00000000,110.00000000),vec4(7.00000000,27.00000000,48.00000000,118.00000000),vec4(12.00000000,20.00000000,60.00000000,100.00000000),vec4(11.00000000,20.00000000,62.00000000,106.00000000),vec4(12.00000000,30.00000000,56.00000000,96.00000000)))
#define uRates (vec4[8](vec4(1.40482277,-3.13508618,-5.68376618,-10.35850491),vec4(1.05605412,1.98449767,3.76930739,10.20897056),vec4(-1.36779358,2.05060611,-6.39420057,9.39473827),vec4(0.64262429,3.33501796,-4.31875193,-10.96264620),vec4(0.68062493,2.84306106,-6.13832901,11.73791825),vec4(1.43099184,-2.03084001,-5.02053349,-8.54128160),vec4(-0.80682062,-2.61723621,-5.05602399,8.37511883),vec4(-0.61526641,-3.17013705,-3.53514645,-9.30739210)))
#define uPhases (vec4[8](vec4(4.33692735,0.66247709,0.40456034,1.17829679),vec4(2.45832548,2.47666280,3.05233006,1.74142967),vec4(4.65594469,2.35212344,4.89314652,4.51140957),vec4(2.27292370,5.01737924,5.27181051,6.23232656),vec4(2.74949061,4.26792584,5.88609725,3.17814473),vec4(2.20216668,0.45914359,4.66414753,0.59993623),vec4(3.93220679,4.11561846,2.21063221,3.28590475),vec4(4.11312722,2.15122385,3.17064815,4.93461026)))
#define uFlareHarmonics (vec4[8](vec4(6.00000000,7.00000000,9.00000000,0.75000000),vec4(7.00000000,4.00000000,5.00000000,1.15987007),vec4(4.00000000,7.00000000,4.00000000,1.21066308),vec4(6.00000000,6.00000000,8.00000000,1.20209379),vec4(5.00000000,4.00000000,4.00000000,1.08942651),vec4(8.00000000,4.00000000,9.00000000,1.05156403),vec4(9.00000000,7.00000000,6.00000000,1.17637546),vec4(4.00000000,5.00000000,8.00000000,0.96511910)))
#define uFlareRates (vec4[8](vec4(-1.01279560,-1.00980202,-0.81501433,1.15000000),vec4(-1.01467557,0.91709276,0.97751233,0.85088836),vec4(1.19862116,1.03541974,0.72771650,0.87913745),vec4(0.41941433,-0.66640484,0.52209008,0.93473641),vec4(0.68447023,0.91771114,-0.95956311,0.87775366),vec4(-0.86665261,-0.45946496,0.85197816,0.97479014),vec4(1.06488176,-1.10867676,-1.17762478,0.97256518),vec4(0.88147820,-0.52693102,-0.85655272,0.90911239)))
#define uFlarePhases (vec4[8](vec4(1.71528243,4.86003316,6.04517621,1.00000000),vec4(0.99452196,3.42021286,3.13874999,0.88594760),vec4(1.15286302,0.86495814,3.10904033,0.81094270),vec4(1.99305180,3.02297314,3.14197207,0.85245750),vec4(4.26212221,1.84739815,6.15141638,0.90402129),vec4(1.99697882,3.51699462,2.77313447,0.83758165),vec4(3.20284027,1.43120299,3.51417488,0.87922148),vec4(4.26678710,4.10685843,3.32097827,0.80024143)))
uniform vec4 uArcs[4];

out vec4 fragColor;

uint scramble(uint v) {
  v = v * 747796405u + 2891336453u;
  uint w = ((v >> ((v >> 28u) + 4u)) ^ v) * 277803737u;
  return (w >> 22u) ^ w;
}

float random(uint v) {
  return float(scramble(v)) * (1.0 / 4294967295.0);
}

const float PI = 3.14159265;
const float TAU = 6.28318531;
const vec4 AMPS = vec4(0.35, 0.3, 0.22, 0.13);

float bell(float d, float w) {
  float x = d / w;
  return exp(-x * x);
}

float segment(vec2 p, vec2 a, vec2 b) {
  vec2 pa = p - a;
  vec2 ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
  return length(pa - ba * h);
}

float pool(vec2 q) {
  float t = length(q - vec2(0.0, mix(-1.0, -0.66, uFill))) / mix(0.8, 1.35, uFill);
  return t < 0.6 ? mix(0.5, 0.22, t / 0.6) : mix(0.22, 0.0, clamp((t - 0.6) / 0.4, 0.0, 1.0));
}

void main() {
  vec2 p = gl_FragCoord.xy / uDpr - uCenter;
  float r = length(p);
  float R = uRadius;
  float theta = atan(p.y, p.x);
  float lift = p.y / max(r, 1e-3);
  float topDim = 1.0 - 0.35 * pow(max(lift, 0.0), 1.5);
  vec3 col = vec3(0.0);
  float hot = 0.0;
  uint frame = uint(uFrame);

  if (r < R) {
    vec2 q = p / R;
    float chord = sqrt(max(1.0 - dot(q, q), 0.0));
    float haze = pool(q) * (0.55 + 0.45 * chord);
    col += uHazeColor * haze * uHaze * uInside;
    float e = length(q - vec2(0.0, 0.2)) / 1.2;
    float edge = 0.5 * pow(smoothstep(0.62, 1.0, e), 1.4);
    col += uEdgeColor * edge * uInside * (0.5 + 0.5 * uHaze);
  }

  float dr = r - R;
  float halo = 1.0 - smoothstep(R * 0.05, R * 0.105, abs(dr - R * 0.0213));
  col += uRimDeep * 0.18 * halo * topDim * uGlow * uBloom;
  col += uRim * 0.12 * bell(dr + R * 0.0383, R * 0.032) * uGlow * uBloom;
  col += uRim * 0.32 * bell(dr, max(R * 0.0117, uLine)) * uPresence * uUnfold;

  float delta = mod(theta - uHeat.x + PI, TAU) - PI;
  float heat = uHeat.z * uHeat.y * exp(-delta * delta / 0.3);
  float crackle = uCrackle + heat * 0.9;
  float amp = R * 0.016 * (0.3 + 1.4 * crackle) * uUnfold;
  float jitterAmp = R * 0.0048 * (0.3 + 1.4 * uCrackle) * uUnfold * (1.0 + heat * 0.3);
  float flareAmp = R * 0.064 * (0.4 + 1.2 * crackle) * uFlares * 1.6 * uUnfold;

  if (abs(dr) < amp * 2.0 + flareAmp + R * 0.3) {
    float step = TAU / uBins;
    float binPos = (theta + PI) / step;
    float bin0 = floor(binPos);
    float binF = binPos - bin0;
    float th0 = bin0 * step - PI;
    float th1 = th0 + step;
    uint b0 = uint(mod(bin0, uBins));
    uint b1 = uint(mod(bin0 + 1.0, uBins));
    float gain = min(1.0, 2.4 / max(uStrands, 1.0));
    for (int k = 0; k < 8; k++) {
      if (float(k) >= uStrands) break;
      vec4 m = uHarmonics[k];
      vec4 lead = uRates[k] * uTime + uPhases[k];
      float wave0 = dot(AMPS, sin(m * th0 + lead));
      float wave1 = dot(AMPS, sin(m * th1 + lead));
      uint salt = uint(k) * 1013u + frame * 7919u;
      vec4 shape = uFlareHarmonics[k];
      vec4 look = uFlareRates[k];
      vec4 tone = uFlarePhases[k];
      float a = amp * shape.w;
      float off0 = a * wave0 + jitterAmp * (random(b0 + salt) - 0.5);
      float off1 = a * wave1 + jitterAmp * (random(b1 + salt) - 0.5);
      float rc = R + mix(off0, off1, binF);
      float grade = (off1 - off0) / (step * max(r, 1.0));
      float d = abs(r - rc) * inversesqrt(1.0 + grade * grade);
      float swell = 0.8 + 0.4 * (0.5 + 0.5 * sin(3.0 * theta + uTime * 0.7 + tone.x * 1.7));
      float width = uLine * look.w * swell * (1.0 + heat * 0.25);
      float core = exp(-d * d / (width * width));
      float sheath = exp(-d * d / (width * width * 3.0));
      float bright = tone.w * (1.0 + heat * 0.45) * uPresence;
      col += (uRimHot * core * 0.8 + uRim * sheath * 0.32) * bright;
      hot += core * bright;
      vec3 fargs = shape.xyz * theta + look.xyz * uTime + tone.xyz;
      float flare = max(0.0, (sin(fargs.x) + sin(fargs.y) + sin(fargs.z)) / 3.0);
      flare = (flare * flare + heat * 0.35) * flareAmp;
      float dw = abs(r - rc - flare);
      float dm = abs(r - rc - flare * 0.6);
      float dn = abs(r - rc - flare * 0.25);
      vec3 glow = uRimDeep * (0.07 * bell(dw, R * 0.09) + 0.16 * bell(dw, R * 0.05));
      glow += uRimMid * 0.28 * bell(dm, R * 0.027) + uRim * 0.38 * bell(dn, R * 0.013);
      col += glow * gain * topDim * uGlow * uBloom * (1.0 + heat * 1.4);
    }
  }

  for (int i = 0; i < 4; i++) {
    vec4 arc = uArcs[i];
    if (arc.w <= 0.002) continue;
    float mid = arc.x + arc.y * 0.5;
    vec2 center = R * 0.93 * vec2(cos(mid), sin(mid));
    if (distance(p, center) > R * (abs(arc.y) * 0.6 + 0.1) + 12.0) continue;
    float ar = R * 0.955;
    vec2 a0 = ar * vec2(cos(arc.x), sin(arc.x));
    vec2 a2 = ar * vec2(cos(arc.x + arc.y), sin(arc.x + arc.y));
    vec2 a1 = R * (0.955 - arc.z) * vec2(cos(mid), sin(mid));
    float dmin = 1e5;
    float along = 0.0;
    vec2 prev = a0;
    for (int s = 1; s <= 10; s++) {
      float u = float(s) / 10.0;
      vec2 b = mix(mix(a0, a1, u), mix(a1, a2, u), u);
      vec2 pa = p - prev;
      vec2 ba = b - prev;
      float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
      float dist = length(pa - ba * h);
      if (dist < dmin) {
        dmin = dist;
        along = (float(s) - 1.0 + h) / 10.0;
      }
      prev = b;
    }
    float taper = sqrt(max(sin(PI * along), 0.0));
    float arcWidth = uLine * (0.55 + 0.6 * taper);
    float arcCore = exp(-dmin * dmin / (arcWidth * arcWidth));
    float arcGlow = exp(-dmin * dmin / (arcWidth * arcWidth * 12.0));
    col += (uSpark * 0.95 * arcCore + uSparkGlow * 0.4 * arcGlow) * arc.w * taper;
    hot += arcCore * arc.w * taper * 0.6;
  }

  fragColor = vec4(col, hot) * uEncode;
}
