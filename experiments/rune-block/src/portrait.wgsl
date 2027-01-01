// Nested contours follow a damped step with a short delay per layer.
fn ink_at(i: u32) -> vec3<f32> {
    let offset = 4u + 4u * i;
    return vec3<f32>(rune_param(offset), rune_param(offset + 1u), rune_param(offset + 2u));
}

fn spring(t: f32) -> f32 {
    if (t >= 1.0) { return 1.0; }
    return 1.0 - exp(-6.0*t) * (cos(16.0*t) + 0.375*sin(16.0*t));
}

fn radius(a: f32, form: u32) -> f32 {
    let q = abs(vec2<f32>(cos(a), sin(a)));
    if (form == 0u) { return 0.76 + 0.07 * cos(3.0*a); }
    if (form == 1u) { return 0.69 / pow(length(q*q*q), 1.0/3.0); }
    if (form == 2u) { return 0.76 + 0.095 * cos(6.0*a); }
    return 0.9 / (q.x + q.y);
}

@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4<f32> {
    let target_form = u32(rune_param(0u));
    let source_form = u32(rune_param(1u));
    let progress = rune_param(2u);
    let size = min(u_rune.size.x, u_rune.size.y);
    let p = (input.uv - 0.5) * u_rune.size * (2.0 / size);
    let aa = 1.4 / (size * u_rune.scale);
    var rgb = vec3<f32>(0.0);
    var alpha = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let depth = f32(i) / 8.0;
        let t = clamp((progress - 0.18 * depth) / 0.82, 0.0, 1.0);
        let k = spring(t);
        let bend = sin(k * 3.141593) * (0.09 + depth * 0.28);
        let q = p - vec2<f32>(0.5, -0.3) * bend;
        let a = atan2(q.y, q.x + 0.00001) - bend;
        let edge = mix(radius(a, source_form), radius(a, target_form), k);
        let d = length(q) - edge * (1.0 - depth);
        let coverage = 1.0 - smoothstep(-aa, aa, d);
        let band = i / 2u;
        let next = min(3u, band + 1u);
        let shade = f32(i % 2u) * 0.47;
        let old = mix(ink_at(band), ink_at(next), shade);
        let new_ink = mix(ink_at(band + 4u), ink_at(next + 4u), shade);
        let tint = smoothstep(0.0, 0.22, t);
        let color = mix(old, new_ink, tint);
        let rim = smoothstep(-0.035, -0.01, d);
        let pigment = mix(color * (0.78 + 0.22 * cos(a)), mix(ink_at(3u), ink_at(7u), tint), rim * 0.52);
        rgb = mix(rgb, pigment, coverage);
        alpha = max(alpha, coverage);
    }
    return vec4<f32>(rgb, alpha);
}
