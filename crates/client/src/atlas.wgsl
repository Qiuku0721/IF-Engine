#import bevy_sprite::mesh2d_vertex_output::VertexOutput

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> camera: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> selection: vec4<u32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var ids: texture_2d<u32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var styles: texture_2d<u32>;

@group(#{MATERIAL_BIND_GROUP}) @binding(4) var ground: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var ocean: texture_2d<f32>;

@group(#{MATERIAL_BIND_GROUP}) @binding(6) var palm: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var woodland: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var rock: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var farmland: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(10) var town: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(11) var marsh: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(12) var shallow: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(13) var landmarks: texture_2d<u32>;

@group(#{MATERIAL_BIND_GROUP}) @binding(14) var village: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(15) var harbor: texture_2d<f32>;

fn sample_tile(tex:texture_2d<f32>, uv:vec2<f32>)->vec4<f32>{
    let t=textureLoad(tex,vec2<i32>(fract(uv)*vec2<f32>(textureDimensions(tex))),0);
    return vec4<f32>(sqrt(t.rgb)*255.,t.a);
}

fn index_at(p: vec2<f32>) -> u32 {
    let d = vec2<i32>(textureDimensions(ids));
    var q = vec2<i32>(floor(p));
    if camera.w > 0.0 { q.x = ((q.x % d.x) + d.x) % d.x; }
    if any(q < vec2<i32>(0)) || any(q >= d) { return 0u; }
    return textureLoad(ids,q,0).r;
}
fn lookup(i:u32, lane:u32) -> vec4<u32> {
    return textureLoad(styles,vec2<i32>(i32(i%256u),i32((i/256u)*2u+lane)),0);
}
// Smooth a categorical field, never interpolate ID numbers. The four nearest
// centres nominate regions; cubic B-splines supply continuous coverage.
fn weights(t:f32)->vec4<f32>{
    let u=1.-t;
    return vec4<f32>(u*u*u,4.-6.*t*t+3.*t*t*t,4.-6.*u*u+3.*u*u*u,t*t*t)/6.;
}
struct Edge { id:u32, other:u32, gap:f32 }
fn contour(p:vec2<f32>)->Edge{
    let raw=index_at(p);
    let base=floor(p-0.5)+0.5;
    let ids4=vec4<u32>(index_at(base),index_at(base+vec2<f32>(1.,0.)),index_at(base+vec2<f32>(0.,1.)),index_at(base+1.));
    if raw==0u || all(ids4==vec4<u32>(raw)) {return Edge(raw,raw,1.);}
    let wx=weights(p.x-base.x);
    let wy=weights(p.y-base.y);
    var score=vec4<f32>(0.);
    for(var y=0;y<4;y++){
        for(var x=0;x<4;x++){
            let j=index_at(base+vec2<f32>(f32(x-1),f32(y-1)));
            score+=select(vec4<f32>(0.),vec4<f32>(wx[x]*wy[y]),ids4==vec4<u32>(j));
        }
    }
    // Same bilinear contribution as smooth_pick, keeping tiny islands visible.
    let t=p-base;
    let linear=vec4<f32>((1.-t.x)*(1.-t.y),t.x*(1.-t.y),(1.-t.x)*t.y,t.x*t.y);
    for(var k=0;k<4;k++){
        score+=select(vec4<f32>(0.),vec4<f32>(0.25*linear[k]),ids4==vec4<u32>(ids4[k]));
    }
    score*=0.8;
    var best=raw;
    var hi=0.;
    var lo=0.;
    var other=raw;
    for(var k=0;k<4;k++){
        if ids4[k]!=0u && (score[k]>hi || (score[k]==hi && ids4[k]==raw)){
            hi=score[k];best=ids4[k];
        }
    }
    for(var k=0;k<4;k++){
        if ids4[k]!=0u && ids4[k]!=best && score[k]>lo {lo=score[k];other=ids4[k];}
    }
    return Edge(best,other,hi-lo);
}
@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let viewport=select(vec2<f32>(896.,596.),vec2<f32>(1280.,720.),selection.w>0u);
    let s = mesh.uv * viewport;
    if selection.z == 2u { discard; }
    if selection.z == 1u {
        let world = mesh.uv * vec2<f32>(textureDimensions(ids));
        let id = index_at(world);
        let screen = world * camera.z + camera.xy;
        let edge = min(screen, viewport - screen);
        let stroke = 1.9*fwidth(screen);
        if all(edge >= vec2<f32>(0.)) && any(edge < stroke) {
            return vec4<f32>(1.,0.74,0.27,1.);
        }
        if id == 0u { return vec4<f32>(0.014,0.034,0.042,1.); }
        var tint = vec3<f32>(lookup(id,0u).rgb)/255.;
        if lookup(id,1u).w==1u {tint=sample_tile(ocean,mesh.uv*1.4).rgb/255.;}
        else {tint*=0.72+sample_tile(ground,mesh.uv*1.9).rgb/530.;}
        return vec4<f32>(pow(tint,vec3<f32>(2.2)),1.);
    }
    let p = (s-camera.xy)/camera.z;
    var edge=Edge(index_at(p),0u,1.);
    if selection.w>0u {edge=contour(p);}
    let i=edge.id;
    let dist=0.82*camera.z*edge.gap;
    if i == 0u {
        if selection.w>0u {
            let water=sample_tile(ocean,p/136.).rgb/255.;
            return vec4<f32>(pow(water,vec3<f32>(2.2)),1.);
        }
        return vec4<f32>(0.014,0.034,0.042,1.);
    }
    let style = lookup(i,0u);
    let info = lookup(i,1u);
    var rgb = vec3<f32>(style.rgb);
    let grain = fract(52.982 * fract(dot(floor(p),vec2<f32>(0.06711,0.00584))));
    rgb += (grain-0.5)*8.;
    if info.w == 1u {
        rgb += 3.0*sin(p.y*0.35+sin(p.x*0.09));
        if fract(p.x/80.)<0.009 || fract(p.y/64.)<0.013 { rgb += 8.; }
    }
    let delta = 1.0/camera.z;
    let offsets = array<vec2<f32>,4>(vec2<f32>(delta,0.),vec2<f32>(0.,delta),vec2<f32>(-delta,0.),vec2<f32>(0.,-delta));
    if selection.w > 0u {
        let uv = p/96.;
        if info.w == 1u {
            let warp=vec2<f32>(sin(uv.x*6.+uv.y*4.),cos(uv.y*5.-uv.x*3.))*0.028;
            let swell = sample_tile(ocean,uv*0.71+warp).rgb;
            let waves = sample_tile(ocean,vec2<f32>(-uv.y,uv.x)*1.79).rgb;
            rgb = mix(swell,waves,0.32)*vec3<f32>(0.74,1.03,1.14);
            let shelf=select(0.,1.-smoothstep(0.,0.89,edge.gap),edge.other!=i && lookup(edge.other,1u).w==0u);
            let shoal=sample_tile(shallow,uv*1.65).rgb;
            rgb=mix(rgb,shoal*vec3<f32>(0.8,1.35,1.2)+vec3<f32>(8.,40.,36.),shelf*shelf);

        } else {
            let site=textureLoad(landmarks,vec2<i32>(i32(i%256u),i32(i/256u)),0);
            let hill=sample_tile(rock,uv*1.15).rgb;
            let meadow=sample_tile(ground,uv).rgb;
            let fields=sample_tile(farmland,uv*0.82);
            let grove=sample_tile(woodland,uv*1.61);
            let trees=sample_tile(palm,uv*1.28+vec2<f32>(0.37));
            var land=mix(meadow,fields.rgb,fields.a*0.84);
            if site.z==1u {land=hill;}
            if site.z==2u {land=mix(meadow,hill,0.32);}
            if site.z==3u {land=sample_tile(marsh,uv).rgb;}
            land=mix(land,grove.rgb,grove.a*select(0.43,0.93,site.z!=0u));
            if site.z==2u || site.z==3u {
                land=mix(land,trees.rgb,trees.a);
            }
            if site.w>0u {
                let local=(p-vec2<f32>(site.xy)-0.5)/28.;
                if length(local)<0.5 {
                    var buildings=sample_tile(town,local+0.5);
                    if site.z==2u {buildings=sample_tile(harbor,local+0.5);}
                    if site.z==3u || site.z==1u {buildings=sample_tile(village,local+0.5);}
                    land=mix(land,buildings.rgb,buildings.a*(1.-smoothstep(0.3,0.5,length(local))));
                }
            }
            let tint=rgb;
            let relief=clamp(dot(land,vec3<f32>(0.3,0.6,0.1))/115.,0.45,1.6);
            rgb=mix(land,tint*relief,select(0.34,0.76,selection.w>1u));
            if edge.other!=i {rgb=mix(rgb,tint,0.58*(1.-smoothstep(0.,0.84,edge.gap)));}
        }
    }
    if (style.w & 1u)!=0u && fract((s.x+s.y)/9.) < 0.21 { rgb *= 0.86; }
    if (style.w & 2u)!=0u && fract((s.x-s.y)/7.) < 0.24 { rgb += 15.; }
    if i==selection.y { rgb += 12.; }
    if i==selection.x { rgb=mix(rgb,vec3<f32>(255.,221.,117.),select(0.38,0.13,selection.w>0u)); }
    if selection.w>0u && camera.z>=1. {
        if edge.other!=i {
            let near=lookup(edge.other,1u);
            let coast=info.w!=near.w;
            let border=info.x!=near.x;
            let focus=i==selection.x || edge.other==selection.x;
            let front=(style.w & 12u)!=0u && ((lookup(edge.other,0u).w|style.w)&12u)==12u;
            var ink=vec3<f32>(42.,37.,29.);
            var width=select(0.24,0.5,info.z!=near.z);
            if border {width=0.85;ink=vec3<f32>(48.,32.,32.);}
            if coast {ink=vec3<f32>(194.,216.,188.);width=0.69;}
            if !coast && near.y!=info.y && near.x==info.x && fract((s.x+s.y)/10.)<0.58 {ink=vec3<f32>(184.,83.,55.);width=0.94;}
            if focus {ink=vec3<f32>(254.,219.,120.);width=1.05;}
            if front {ink=vec3<f32>(206.,70.,49.);width=1.42;}
            // Research viewer: dissolve interior edges at the selected aggregation level.
            let hidden = (selection.w==5u && !border || selection.w==6u && info.z==near.z) && !focus && !coast;
            let fade=select(1.-smoothstep(0.42,0.91,edge.gap),0.,hidden);
            let halo=1.-smoothstep(width,width+2.25,dist);
            rgb=mix(rgb,vec3<f32>(22.,21.,26.),0.56*halo*fade);
            rgb=mix(rgb,ink,(1.-smoothstep(width-0.42,width+0.42,dist))*fade);
        }
    }else{
    var line = 0u;
    for(var k=0; k<4; k++){
        let j=index_at(p+offsets[k]);
        if j!=i && j!=0u {
            let near=lookup(j,1u);
            if camera.z>1.3 {line=max(line,1u);}
            if near.z!=info.z && selection.w!=5u {line=max(line,2u);}
            if near.x!=info.x || near.w!=info.w {line=max(line,3u);}
            if near.y!=info.y && near.x==info.x && near.w==info.w && fract((s.x+s.y)/10.)<0.58 {line=max(line,4u);}
            if j==selection.x {line=5u;}
            if i==selection.x {line=6u;}
        }
    }
    if line==1u {rgb*=0.85;}
    if line==2u {rgb*=0.74;}
    if line==3u {rgb=select(vec3<f32>(61.,76.,75.),vec3<f32>(225.,208.,155.),selection.w>0u && info.w==0u);}
    if line==4u {rgb=vec3<f32>(142.,66.,52.);}
    if line==5u {rgb=vec3<f32>(37.,44.,42.);}
    if line==6u {rgb=vec3<f32>(255.,237.,138.);}
    let faction = style.w & 12u;
    if faction!=0u {
        for(var k=0; k<4; k++){
            let other = lookup(index_at(p+offsets[k]*2.),0u).w & 12u;
            if (other | faction)==12u {rgb=vec3<f32>(210.,58.,41.);}
        }
    }
    }
    return vec4<f32>(pow(clamp(rgb/255.,vec3<f32>(0.),vec3<f32>(1.)),vec3<f32>(2.2)),1.);
}

