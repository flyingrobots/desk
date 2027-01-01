// Analytic counterpart of Desk's marching-squares field. Each iso-line is
// rendered at screen resolution. The model supplies its clock and five inks.
fn pigment(index: u32) -> vec3<f32> {
    let i = 4u * index;
    // Color uniforms are linear, whereas Bijou mixes the hexadecimal sRGB inks.
    return rune_linear_to_srgb(vec3<f32>(rune_param(i),rune_param(i+1u),rune_param(i+2u)));
}

@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4<f32> {
    let size = u_rune.size;
    let p = (input.uv - 0.5) * size * (9.0 / max(size.x,size.y));
    let phase = rune_param(0u);
    let field = 5.0 * sin(p.x + p.y) * sin(p.x - p.y);
    let z = field - fract(phase);
    let band = floor(z);
    let cycle = i32(floor(phase));
    let ground = pigment(1u);
    let hue = pigment(2u + u32((i32(band) - cycle + 15) % 5));
    let line = pigment(2u + u32((i32(floor(z + 0.5)) - cycle + 15) % 5));
    let strength = 0.12 + 0.55 * abs(band + 0.5 + fract(phase)) / 5.5;
    let base = mix(ground, hue, strength);
    let gradient = 45.0 * length(sin(p * 2.0)) / max(size.x,size.y);
    let dist = abs(z - floor(z + 0.5)) / max(gradient, 0.00001);
    let aa = 0.6 / u_rune.scale;
    let stroke = 1.0 - smoothstep(0.78 - aa, 0.78 + aa, dist);
    return rune_from_srgb(vec4<f32>(mix(base,line,stroke),1.0));
}
