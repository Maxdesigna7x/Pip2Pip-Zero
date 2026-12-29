#version 130
in vec2 uv;
out vec4 color;
uniform sampler2D planeY, planeU, planeV, panel;
uniform vec2 fit;
uniform ivec3 params; // plane layout, color matrix, overlay enabled
void main(){
    vec2 st = (uv-0.5)*fit+0.5;
    vec3 rgb = vec3(0.0);
    if(all(greaterThanEqual(st,vec2(0.0))) && all(lessThanEqual(st,vec2(1.0)))){
        vec3 y = texture(planeY,st).rgb;
        if(params.x==2) rgb=y;
        else {
            vec2 chroma = texture(planeU,st).rg;
            if(params.x==0) chroma.y=texture(planeV,st).r;
            chroma -= 128.0/255.0;
            vec3 u = params.y==1 ? vec3(0,-0.21325,2.11240) : vec3(0,-0.39176,2.01723);
            vec3 v = params.y==1 ? vec3(1.79274,-0.53291,0) : vec3(1.59603,-0.81297,0);
            rgb=clamp((y.r-16.0/255.0)*1.16438+u*chroma.x+v*chroma.y,0.0,1.0);
        }
    }
    if(params.z!=0){
        vec4 hud=texture(panel,uv);
        rgb=hud.rgb+rgb*(1.0-hud.a);
    }
    color=vec4(rgb,1);
}
