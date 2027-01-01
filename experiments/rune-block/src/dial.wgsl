// The same signed distances drive the face, machined edges and cast light.
fn disc(d: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(-aa, aa, d);
}

fn segment(p: vec2<f32>, step: f32) -> f32 {
    let radius = length(p);
    let angle = atan2(p.x, -p.y + 0.000001);
    let delta = abs(angle - step * round(angle / step));
    let arc = abs(radius - 0.61) - 0.19;
    let side = 0.066 - radius * sin(step * 0.5 - delta);
    let d = vec2<f32>(arc, select(side, -1.0, step > 6.0));
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - 0.04;
}

@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4<f32> {
    let size = min(u_rune.size.x, u_rune.size.y);
    let p = (input.uv - 0.5) * u_rune.size * (2.0 / size);
    let aa = 1.1 / (size * u_rune.scale);
    let n = rune_param(0u);
    let step = 6.2831853 / n;
    let index = round(atan2(p.x, -p.y + 0.000001) / step);
    let seat = index - n * floor(index / n);
    let offset = 4u + 8u * u32(seat);
    let rgb = rune_linear_to_srgb(vec3<f32>(rune_param(offset), rune_param(offset+1u), rune_param(offset+2u)));
    let press = rune_param(offset+4u);
    let power = max(press, select(0.0, 1.0, seat == rune_param(1u)));
    let leased = select(0.0, 1.0, seat == rune_param(2u));
    let r = length(p);
    let light = vec2<f32>(-0.7071, -0.7071);
    let facing = dot(p, light) / max(r, 0.01);
    let background = vec3<f32>(0.141);
    let metal = vec3<f32>(0.19, 0.196, 0.208);
    let shadow = max(0.0, length(p + light * 0.055) - 0.88);
    var c = background * (1.0 - 0.78 * exp(-shadow * 31.0));
    c += vec3<f32>(0.07 * max(facing, 0.0) * exp(-abs(r-0.92)*26.0));
    let bevel = facing * (0.06 + 0.135 * smoothstep(0.865, 0.92, r));
    c = mix(c, metal + vec3<f32>(bevel), disc(r-0.92, aa));
    let d = segment(p, step);
    let slope = (segment(p + light * 0.007, step) - d) / 0.007;
    let edge = exp(-abs(d)*38.0);
    let spill = exp(-abs(d)*17.0);
    c += rgb * power * 0.29 * spill;
    c = mix(c, vec3<f32>(0.045), disc(d-0.016, aa));
    let recess = metal * (0.68 + 0.28 * facing) - vec3<f32>(slope * edge * 0.12);
    let luminous = mix(rgb * (0.76 + 0.2 * facing), vec3<f32>(1.0), 0.26 * smoothstep(0.44,0.84,r));
    let face = mix(recess, luminous, power) + rgb * (0.10 + 0.35 * edge);
    c = mix(c, face + vec3<f32>(edge * slope * (0.22 - press * 0.38)), disc(d, aa));
    c += rgb * leased * disc(abs(d + 0.022) - 0.009, aa);
    // Raised center cap and an engraved microphone. It is a readout only.
    c = mix(c, vec3<f32>(0.055), disc(r-0.33, aa));
    let human = rune_param(3u);
    let cap = metal + vec3<f32>(facing * (0.08*r + 0.12*smoothstep(0.277,0.31,r)));
    c = mix(c, cap + vec3<f32>(0.11,0.067,0.028)*human, disc(r-0.305, aa));
    let capsule = length(vec2<f32>(p.x, max(abs(p.y+0.042)-0.045,0.0))) - 0.047;
    let cradle = max(abs(length(vec2<f32>(p.x,max(p.y,0.0))) - 0.089) - 0.009, -0.032-p.y);
    let stem = max(abs(p.x)-0.01,abs(p.y-0.113)-0.035);
    let foot = max(abs(p.x)-0.05,abs(p.y-0.14)-0.01);
    let mic = min(min(capsule,cradle),min(stem,foot));
    c = mix(c, mix(vec3<f32>(0.52),vec3<f32>(1.0,0.82,0.56),human),disc(mic,aa));
    return rune_from_srgb(vec4<f32>(clamp(c,vec3<f32>(0.0),vec3<f32>(1.0)), 1.0));
}
