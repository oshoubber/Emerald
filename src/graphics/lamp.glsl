// Native interpretation of Aceternity UI's Lamp. Two conic gradients open
// from opposite ends of the strip. Additive light keeps the backdrop visible.
vec4 deviceLamp(vec2 uv, float heightPx, float opening) {
    float y = (1.0 - uv.y) * 195.0 - 10.0;
    float x = (uv.x-0.5)*572.0;
    // The fully open strip spans exactly the sparkle line (80% of the viewport).
    float span = 572.0 * 0.4 * mix(0.5,1.0,opening);
    float dx = abs(x) - span;
    float pixel = 195.0 / heightPx;
    float depth = max(0.,y);
    float below = smoothstep(-pixel,pixel,y);
    float end = 1.-smoothstep(-pixel,pixel,dx);
    float strip = (1.-smoothstep(0.65,0.65+pixel,abs(y))) * end;
    float side = 1.-smoothstep(-1.,1.,dx/max(1.,depth*1.8));
    float cone = side * exp(-depth/62.) * below;
    // Light tapers down from the readings toward the symbol.
    float core = exp(-pow(abs(x)/(span*.78),2.0) - abs(y)/mix(2.,20.,below));
    float edge = (1.-smoothstep(218.,280.,abs(x))) * (1.-smoothstep(118.,184.,y));
    vec3 mint=vec3(.77,1.,.91);
    vec3 hue=mix(vec3(.10,.86,.60),vec3(.12,.67,.74),smoothstep(-span,span,x));
    vec3 light=hue*(.42*cone+.32*core)*edge;
    light=mix(light,mix(hue,mint,0.78),strip);
    return vec4(light * mix(.48,1.,opening),0.);
}
