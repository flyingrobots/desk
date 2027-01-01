// Each pass receives one full-resolution, isolated Rune subtree. Project
// each fragment back onto the tile's plane, then sample only its own face.
@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4<f32> {
    let progress = rune_param(0u);
    let face = rune_param(1u);
    let pitch = vec2<f32>(rune_param(2u), rune_param(3u));
    let extent = u_rune.size;
    let count = max(floor(extent / pitch), vec2<f32>(1.0));
    let origin = (extent - count * pitch) * 0.5;
    let tile = (input.uv * extent - origin) / pitch;
    let id = floor(tile);
    let center = id + vec2<f32>(0.5);
    let uv = clamp(center / count, vec2<f32>(0.0), vec2<f32>(1.0));
    // A diagonal front, bent into a shallow wave. Stagger is stable across
    // frames and directions. Reversing time retraces every hinge exactly.
    let seed = fract(dot(id, vec2<f32>(0.75487767, 0.56984029)));
    let ripple = 0.5 + 0.5 * sin(uv.y * 8.0 + uv.x * 3.0);
    let delay = 0.48 * uv.x + 0.14 * uv.y + 0.048 * ripple + 0.032 * seed;
    let t = smoothstep(0.0, 0.30, progress - delay);
    let clear = vec4<f32>(0.0);
    if ((t < 0.5 && face > 0.5) || (t >= 0.5 && face < 0.5)) { return clear; }
    if (t <= 0.0 || t >= 1.0) { return rune_sample(input.uv); }

    let theta = 3.14159265 * t;
    let local = (tile - center) * 2.0;
    let s = sin(theta);
    let c = abs(cos(theta));
    // Perspective projection about a horizontal axle. As the tile turns,
    // its centre also recedes. Reverse the back's vertical basis to keep
    // the new text upright. Fragments in the gaps reveal the dark well.
    let depth = 1.0 + 0.32 * s;
    let slope = (1.0 - 2.0 * face) * 0.21 * s;
    let denom = c - local.y * slope;
    if (denom <= 0.0001) { return clear; }
    let y = clamp(local.y * depth / denom, -1.0, 1.0);
    let x = local.x * (depth + slope * y);
    let edge = max(abs(x), abs(y));
    // Integrate the silhouette across one device pixel. A hard cutoff makes
    // whole rows blink as a nearly flat tile starts to leave the screen.
    let bounds = vec2<f32>(1.0 / (depth + slope * y), c / (depth + slope * sign(local.y)));
    let inset = (bounds - abs(local)) * pitch * (0.5 * u_rune.scale);
    let aa = clamp(inset + vec2<f32>(0.5), vec2<f32>(0.0), vec2<f32>(1.0));
    let coverage = aa.x * aa.y;
    if (coverage <= 0.0) { return clear; }
    let delta = vec2<f32>(x,y) * 0.5 * pitch;
    let safe = max(vec2<f32>(0.0), 0.5 * pitch - vec2<f32>(0.5 / u_rune.scale));
    let source = (origin + center * pitch + clamp(delta, -safe, safe)) / extent;
    let texel = rune_to_srgb(rune_sample(source));
    let bevel = smoothstep(0.78, 1.0, edge);
    let glint = (0.5 + 0.5 * y * (2.0 * face - 1.0)) * s;
    let rim = mix(vec3<f32>(0.56, 0.66, 0.97), vec3<f32>(0.35, 0.96, 0.81), face);
    let light = texel.rgb * (1.0 - s * (0.43 + 0.12 * y))
                + rim * (0.11 * glint + bevel * s * (0.16 + 0.48 * glint));
    return rune_from_srgb(vec4<f32>(light,texel.a * coverage));
}
