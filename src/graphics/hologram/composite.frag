uniform sampler2D image;
uniform vec4 bounds;
uniform vec2 finish; // opacity, baked still
out vec4 outputColor;
void main() {
    vec2 uv=(gl_FragCoord.xy-bounds.xy)/bounds.zw;
    vec4 src=texture(image,uv);
    if (finish.y > 0.) {
        outputColor = src * finish.x;
        return;
    }
    // Alternate near and far taps around the same halo in one ring.
    vec3 bloom=vec3(0.);
    for(int i=0;i<8;i++){
        float a=0.785398*float(i);
        vec2 dir=vec2(cos(a),sin(a));
        vec3 c=texture(image,uv+dir*(i%2==0?0.0036:0.0072)).rgb*1.45;
        bloom+=max(c-vec3(0.59),vec3(0.));
    }
    outputColor=vec4(src.rgb+bloom*0.046,src.a)*finish.x;
}
