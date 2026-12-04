// Aurora compositing and rounded glass. The displacement follows the two
// gradients and blurred inset of React Bits GlassSurface's SVG pane.
uniform sampler2D uBackdrop;
uniform vec4 uScene;
uniform vec4 uPane;
uniform vec4 uGlass; // physical pixels per point, radius in points, matte, opacity
out vec4 fragColor;

void main() {
  if (uGlass.z < -1.5) {
    vec2 local = (gl_FragCoord.xy-uPane.xy)/uPane.zw;
    fragColor = deviceLamp(local,uPane.w,uGlass.y)*uGlass.w;
    return;
  }
  if (uGlass.x < 0.0) {
    // Multiply both the existing RGB and alpha by one physical pixel of coverage.
    vec2 p = min(gl_FragCoord.xy, uPane.zw - gl_FragCoord.xy);
    float d = length(max(vec2(uGlass.y) - p, vec2(0.0))) - uGlass.y;
    fragColor = vec4(clamp(0.5 - d, 0.0, 1.0));
    return;
  }
  vec2 screenUV = (gl_FragCoord.xy - uScene.xy) / uScene.zw;
  float opacity = uGlass.w;
  if (uGlass.x <= 0.0) {
    fragColor = vec4(textureLod(uBackdrop, screenUV, 0.0).rgb * opacity, opacity);
    return;
  }

  float pixelsPerPoint = uGlass.x;
  vec2 paneSize = uPane.zw / pixelsPerPoint;
  vec2 p = (gl_FragCoord.xy - uPane.xy) / pixelsPerPoint;
  vec2 uv = p / paneSize;
  vec2 halfSize = paneSize * 0.5;
  float radius = min(uGlass.y, min(halfSize.x, halfSize.y));
  vec2 corner = abs(p - halfSize) - (halfSize - radius);
  float sdf = length(max(corner, 0.0)) + min(max(corner.x, corner.y), 0.0) - radius;
  float pixel = 1.0 / pixelsPerPoint;
  float coverage = 1.0 - smoothstep(-0.65 * pixel, 0.65 * pixel, sdf);
  if (coverage <= 0.0) {
    discard;
  }

  float inset = min(paneSize.x, paneSize.y) * 0.045;
  float body = 0.93 * smoothstep(inset - 6.5, inset + 6.5, -sdf);
  vec2 displacement = mix(vec2(1.0 - uv.x, 0.0), vec2(0.5), body) - 0.5;
  // SVG coordinates are y-down. Retain its red/green displacement channels,
  // and the approved -120/-118/-117 RGB separation.
  vec2 shift = vec2(displacement.x, -displacement.y) * pixelsPerPoint / uScene.zw;
  bool lens = uGlass.z < 0.;
  float matte = lens ? (-0.25-uGlass.z)*0.67 : uGlass.z;
  float spread = 1.5 + matte * 22.0;
  float texelsPerPoint = pixelsPerPoint * float(textureSize(uBackdrop, 0).y) / uScene.w;
  float lod = log2(max(1.0, spread * texelsPerPoint * 1.4));
  vec3 through = vec3(
    textureLod(uBackdrop, screenUV - 120.0 * shift, lod).r,
    textureLod(uBackdrop, screenUV - 118.0 * shift, lod).g,
    textureLod(uBackdrop, screenUV - 117.0 * shift, lod).b
  );
  float temper = 0.24 + 0.55 * matte;
  vec3 frost = mix(vec3(8.0,15.0,12.0),vec3(31.0,38.0,37.0),matte*matte);
  vec3 surface = mix(through, frost / 255.0, temper);

  float diagonal = clamp(dot(vec2(uv.x, 1.0 - uv.y), vec2(0.63, 0.37)), 0.0, 1.0);
  vec4 coat = mix(vec4(235., 255., 250., 24.), vec4(233., 255., 242., 13.), smoothstep(0.0, 0.47, diagonal));
  coat = mix(coat, vec4(222., 255., 237., 19.), smoothstep(0.47, 1.0, diagonal)) / 255.0;
  surface = mix(surface, coat.rgb, coat.a);

  float topLeft = (1.0 - diagonal) * (1.0 - diagonal);
  float lower = smoothstep(0.64, 1.0, diagonal);
  float edge = exp(-pow((sdf + 0.50 * pixel) / (0.79 * pixel), 2.0));
  float inner = exp(min(sdf, 0.0) / 2.2);
  vec3 rim = vec3(0.69, 0.83, 0.79);
  surface = mix(surface, rim, edge * (0.14 + 0.49 * topLeft + 0.09 * lower));
  surface += rim * inner * (0.010 + 0.035 * topLeft);
  if (lens) {
    // A shallow curved top and opposing reflected edges keep the glass legible on black.
    surface += vec3(.047,.087,.075) + vec3(.050,.063,.059)*uv.y;
    surface += rim*(edge*(.10+.16*lower)+.048*inner);
    surface += vec3(.05,.17,.12)*pow(1.-uv.y,4.)*exp(-9.*pow(abs(uv.x-.57),2.));
  }
  float alpha = opacity * coverage;
  fragColor = vec4(clamp(surface, 0.0, 1.0) * alpha, alpha);
}
