in vec3 local;
in vec3 facing;
in vec4 wires;
flat in vec2 surface;
uniform vec4 lighting; // phase, scale, active button, intensity
uniform vec3 indicator;
uniform float density;
out vec4 outputColor;
float lines(vec2 uv,float width) {
    vec2 d=abs(fract(uv-0.5)-0.5);
    vec2 pixel=max(fwidth(uv),vec2(0.0001));
    vec2 l=1.-smoothstep(vec2(width-0.4),vec2(width+0.55),d/pixel);
    return max(l.x,l.y);
}
void main() {
    float t=lighting.x;
    vec3 n=facing*inversesqrt(max(dot(facing,facing),0.0000001));
    n*=n.z<0.?-1.:1.;
    float edge=max(0.,1.-abs(n.z));
    float rim=pow(edge,4.);
    vec3 p=local*lighting.y;
    vec3 mint=vec3(0.25,1.,0.77);
    vec3 blue=vec3(0.20,0.67,1.);
    vec3 lilac=vec3(0.59,0.44,1.);
    float band=dot(p,vec3(0.86,0.53,0.22));
    vec3 ice=mix(mint,blue,smoothstep(-0.49,0.26,band));
    ice=mix(ice,lilac,smoothstep(0.14,0.62,band)*0.81);
    int mat=int(surface.x+0.5);
    if(mat==0) {
        float cool=smoothstep(-0.30,0.09,0.96*p.x+0.60*p.y);
        ice=mix(mint,vec3(0.19,0.51,1.),cool);
        ice=mix(ice,lilac,0.54*smoothstep(0.22,0.48,band));
    }
    // Three long studio lights refracted through a cool, smoky surface.
    vec3 reflection=reflect(vec3(0.,0.,-1.),n);
    vec3 key=normalize(vec3(-0.72,-0.63,0.66));
    float diffuse=max(0.,dot(key,n));
    float stripe=dot(reflection,vec3(0.63,0.61,0.21))+0.17*band+0.09*sin(t*0.51);
    float soft=exp(-pow(abs(stripe+0.36)*3.8,2.));
    float shine=exp(-pow(abs(stripe+0.5)*24.,2.));
    float edgeLight=pow(max(0.,dot(reflection,normalize(vec3(0.7,-0.42,0.55)))),14.);
    vec3 ink=vec3(0.018,0.047,0.080)+ice*(0.032+diffuse*0.105+rim*0.60);
    ink+=vec3(0.63,0.9,1.)*(0.125*soft+0.21*shine+0.26*edgeLight);
    ink+=ice*(0.21*pow(edge,0.88)+0.08*max(-n.x,0.));
    float primary=lines(wires.xy,0.37*density);
    float border=lines(wires.zw,0.66*density);
    float bevel=1.-smoothstep(0.0,max(fwidth(wires.w)*density*0.92,0.0001),1.-wires.w);
    float tech=lines(local.xy*lighting.y*vec2(22.,22.),0.24*density);
    float phase=0.34+0.28*sin(3.8*p.x+2.4*p.y+0.49*t);
    vec3 spectral=mix(mint,blue,smoothstep(0.1,0.49,phase));
    spectral=mix(spectral,vec3(0.70,0.37,1.),smoothstep(0.44,0.69,phase));
    float alpha=0.97;
    if(mat==0) {
        // Smoked glass with a softly lit bevel along the split click plates.
        ink=ink*0.88+ice*(0.065+0.24*rim+0.36*border);
        alpha=0.92+0.08*max(edge,border);
    } else if(mat==1) {
        ink=ink*0.83+ice*(0.04+0.29*rim+0.40*bevel);
    } else if(mat==2) {
        ink=spectral*1.15+0.12;
    } else if(mat==3) {
        ink=ink*0.27+ice*(0.022+0.20*bevel);
    } else if(mat==4) {
        ink=ink*0.47+ice*(0.05+primary*0.17+border*0.28);
    } else if(mat==5) {
        ink=mint+0.27;
    } else if(mat==6) {
        ink=ink*0.5+spectral*(0.07+0.24*rim+0.35*bevel);
    } else if(mat==7) {
        ink=ink*0.54+ice*(0.068+0.18*tech+0.52*border);
        alpha=0.81;
    } else if(mat==8) {
        float hole=1.-smoothstep(0.18,0.4,length(fract(wires.xy)-0.5));
        ink=ink*0.53+spectral*(0.13+0.92*hole);
    } else if(mat==9) {
        // The only crosshatch sits in the thumb rest below the side switches.
        vec2 pad=abs((local.yz-vec2(5.,9.6))/vec2(24.,5.8));
        float mask=1.-smoothstep(0.36,1.,dot(pad*pad,pad*pad));
        vec2 grip=wires.zw*vec2(24.,5.);
        float diamond=lines(vec2(grip.x+grip.y,grip.x-grip.y),0.30*density);
        ink=ink*0.47+ice*(0.05+0.28*border+0.18*mask*diamond);
    } else if(mat==10) {
        // A perforated side panel in the plane of the ear cup or case.
        vec2 cell=p.yz*66.;
        cell.x+=0.5*mod(floor(cell.y),2.);
        float perforation=1.-smoothstep(0.19,0.38,length(fract(cell)-0.5));
        float fade=1.-smoothstep(0.35,0.65,length(fwidth(p.yz)*66.));
        ink=ink*0.62+ice*(0.045+0.33*bevel+0.37*perforation*fade);
    } else if(mat==11) {
        // A faint aurora reflected across the display.
        float y=p.z-0.40-0.06*sin(p.x*8.+0.4*t)-0.025*sin(13.*p.x-0.25*t);
        ink=ink*0.31+ice*(0.015+0.23*exp(-51.*y*y)+0.34*exp(-460.*y*y));
    } else if(mat==12) {
        ink=indicator;
    }
    if(abs(surface.y-lighting.z)<0.1 && surface.y>0.5) {
        ink+=lighting.w*mint*(0.22+0.49*edge+0.12*primary);
    }
    if(mat!=2 && mat!=5 && mat!=12) ink*=mix(1.,0.68,smoothstep(0.65,1.35,max(max(ink.g,ink.b),ink.r)));
    outputColor=vec4(min(ink,vec3(1.))*alpha,alpha);
}
