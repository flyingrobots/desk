// All motion comes from the title block. Grain stays fixed in paper space.
fn grainAt(p: vec2<f32>) -> f32 {
    let a = fract(vec3<f32>(p.xyx) * 0.1031);
    let b = a + dot(a, a.yzx + 33.33);
    return fract((b.x + b.y) * b.z) - 0.5;
}

fn waves(p: vec2<f32>, t: f32, pixel: f32) -> vec3<f32> {
    let source = vec2<f32>(0.29 + 0.05*sin(t*0.6), 0.);
    let phase = vec2<f32>(length(p-source), length(p+source))*15. - t*1.2;
    let rings = sin(phase * 3.141593);
    let edge = 45.*pixel;
    let a = smoothstep(-edge, edge, rings.x);
    let b = smoothstep(-edge, edge, rings.y);
    return mix(vec3<f32>(0.12,0.14,0.20), vec3<f32>(0.93,0.89,0.80), a+b-2.*a*b);
}

fn street(coord: f32, width: f32, aa: f32) -> f32 {
    return 1.-smoothstep(width-aa,width+aa,abs(fract(coord+0.5)-0.5));
}

fn atlas(p: vec2<f32>, t: f32, pixel: f32) -> vec3<f32> {
    // One revolution shifts the grid by exactly two districts and one canal period.
    let r = max(pixel,length(p));
    let turn = atan2(p.y,p.x)/6.2831853;
    let depth = log2(r)-t*0.09;
    let u = depth-2.*turn;
    let v = turn+0.12*depth;
    let aa = pixel/r;
    let river = abs(fract(u+0.09*sin(v*18.849556))-0.5);
    let lanes = max(street(u*12.,0.06,aa*12.),street(v*64.,0.07,aa*12.));
    var ink = mix(vec3<f32>(0.07,0.16,0.20),vec3<f32>(0.29,0.43,0.44),lanes);
    ink = mix(ink,vec3<f32>(0.24,0.62,0.60),1.-smoothstep(0.065-aa,0.065+aa,river));
    let roads = max(street(u,0.012,aa),street(v*8.,0.02,aa*2.));
    let quays = 1.-smoothstep(0.005-aa,0.005+aa,abs(river-0.075));
    return mix(ink,vec3<f32>(0.98,0.76,0.45),max(roads,quays));
}

fn discs(p: vec2<f32>, t: f32, pixel: f32) -> vec3<f32> {
    let q = vec2<f32>(p.x,abs(p.y)-0.25)*6.;
    let col = round(q.x);
    let d = length(q-vec2<f32>(col,0.));
    let paper = select(vec3<f32>(0.11,0.11,0.14),vec3<f32>(0.95,0.92,0.85),p.y<0.);
    let aa = pixel*5.;
    var ink = mix(paper,vec3<f32>(0.49,0.47,0.45),0.63*(1.-smoothstep(0.47-aa,0.47+aa,d)));
    for (var k = -1; k <= 1; k++) {
        let i = col+f32(k);
        let angle = i*0.58+t*0.48;
        let dist = length(q-vec2<f32>(i,0.)-0.22*vec2<f32>(cos(angle),sin(angle)));
        let n = 4u + 4u*(u32(i32(i) & 7));
        let dye = rune_linear_to_srgb(vec3<f32>(rune_param(n),rune_param(n+1u),rune_param(n+2u)));
        ink = mix(ink,dye,0.19*(1.-smoothstep(0.42,0.61,dist)));
        ink = mix(ink,dye,0.78*(1.-smoothstep(0.46-aa,0.46+aa,dist)));
    }
    return ink;
}

fn pigmentCloud(p: vec2<f32>, t: f32, noise: f32) -> vec3<f32> {
    let id = round(p*4.);
    let phase = sin(dot(id,vec2<f32>(17.,7.))+t*0.8);
    let r = length(p*4.-id)+noise*0.13;
    let dye = mix(vec3<f32>(0.21,0.30,0.55),vec3<f32>(0.27,0.12,0.27),0.5+0.5*phase);
    let core = mix(vec3<f32>(1.,0.91,0.67),dye,smoothstep(0.05,0.37,r-phase*0.13));
    let rim = mix(core,vec3<f32>(1.,0.65,0.34),smoothstep(0.36,0.44,r));
    return mix(rim,vec3<f32>(0.84,0.22,0.32),smoothstep(0.44,0.48,r));
}

@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4<f32> {
    let size = u_rune.size;
    let scale = min(size.x,size.y);
    let p = (input.uv-0.5)*size/scale;
    let pixel = 1./(scale*u_rune.scale);
    let noise = grainAt(floor(input.uv*size*u_rune.scale));
    let t = rune_param(1u);
    var rgb: vec3<f32>;
    switch i32(rune_param(0u)) {
        case 1: { rgb = waves(p,t,pixel); }
        case 2: { rgb = atlas(p,t,pixel); }
        case 3: { rgb = discs(p,t,pixel); }
        default: { rgb = pigmentCloud(p,t,noise); }
    }
    return rune_from_srgb(vec4<f32>(rgb+noise*0.046,1.));
}
