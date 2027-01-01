// Ray intersections with a Greek cross, circle, diamond and square.
fn radius(a: f32, form: u32) -> f32 {
    let q = max(abs(vec2<f32>(cos(a), sin(a))), vec2<f32>(0.00001));
    let square = 1.0 / max(q.x, q.y);
    if (form == 0u) { return min(square, 0.33 / min(q.x, q.y)); }
    if (form == 1u) { return 1.0; }
    if (form == 2u) { return 1.0 / (q.x + q.y); }
    return square;
}

@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4<f32> {
    let size = min(u_rune.size.x, u_rune.size.y);
    let p = (input.uv - 0.5) * u_rune.size * (2.0 * rune_param(2u) / size);
    let aa = 280.0 / (size * u_rune.scale);
    var result = vec4<f32>(0.0);
    for (var i = 0u; i < 10u; i++) {
        let base = 4u + 4u * i;
        let q = p - vec2<f32>(rune_param(base), rune_param(base + 1u));
        let a = atan2(q.y, q.x + 0.00001);
        let edge = mix(radius(a, u32(rune_param(1u))), radius(a, u32(rune_param(0u))), rune_param(base + 2u));
        let d = length(q) / edge - (150.0 - 15.0 * f32(i));
        let packed = u32(rune_param(base + 3u));
        let rgb = vec3<f32>(f32(packed >> 16u), f32((packed >> 8u) & 255u), f32(packed & 255u)) / 255.0;
        let fill = rune_from_srgb(vec4<f32>(rgb, 1.0));
        let stroke = smoothstep(-2.0 - aa, -2.0 + aa, d);
        let layer = mix(fill, vec4<f32>(0.0, 0.0, 0.0, 1.0), stroke);
        result = mix(result, layer, 1.0 - smoothstep(-aa, aa, d));
    }
    return result;
}
