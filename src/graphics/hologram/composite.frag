uniform sampler2D image;
uniform vec4 bounds;
uniform vec2 finish; // opacity, baked still
out vec4 outputColor;
void main() {
    vec2 uv=(gl_FragCoord.xy-bounds.xy)/bounds.zw;
    if (finish.y > 0.) {
        outputColor = texture(image,uv) * finish.x;
        return;
    }
    // Resolve the supersampled model over the output pixel. A rotated grid
    // covers four distinct rows and columns on shallow curves and diagonals.
    // Filter premultiplied color and coverage together, before adding the halo.
    vec2 a=vec2(0.375,0.125)/bounds.zw;
    vec2 b=vec2(-0.125,0.375)/bounds.zw;
    vec4 src=(texture(image,uv+a)+texture(image,uv-a)
             +texture(image,uv+b)+texture(image,uv-b))*0.25;
    // Alternate near and far taps around the same halo in one ring.
    vec3 bloom=vec3(0.);
    for(int i=0;i<8;i++){
        float a=0.785398*float(i);
        vec2 dir=vec2(cos(a),sin(a));
        vec3 c=texture(image,uv+dir*(i%2==0?0.0036:0.0072)).rgb*1.45;
        bloom+=max(c-vec3(0.59),vec3(0.));
    }
    // Keep partial coverage visible along the brightest cyan edges.
    // Plain additive bloom clips the lit side of each edge to white.
    outputColor=vec4(src.rgb+(1.-src.rgb)*bloom*0.046,src.a)*finish.x;
}
