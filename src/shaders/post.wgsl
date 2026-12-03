// ============================================================================
// ABYSSAL-MC POST-PROCESSING SHADER (WGSL)
// Combines:
//  1. Neon Bloom (9-tap bright-pass halo filter)
//  2. Radial & Velocity PvP Motion Blur
//  3. Cyberpunk Chromatic Aberration
//  4. CRT / Hacker Scanlines & Vignette
//  5. ACES Filmic Tone Mapping
// ============================================================================

struct PostUniforms {
    // x: time, y: bloom_strength, z: chromatic_aberration, w: motion_blur_strength
    fx0: vec4<f32>,
    // x: cam_vel_yaw, y: cam_vel_pitch, z: scanline_strength, w: vignette_strength
    fx1: vec4<f32>,
    // x: width, y: height, z: night_vision, w: sprint_factor
    fx2: vec4<f32>,
};

@group(0) @binding(0)
var scene_tex: texture_2d<f32>;

@group(0) @binding(1)
var scene_sampler: sampler;

@group(0) @binding(2)
var<uniform> post: PostUniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_post(@builtin(vertex_index) vid: u32) -> VsOut {
    // Fullscreen triangle
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    var out: VsOut;
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_post(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let center_offset = uv - vec2<f32>(0.5, 0.5);
    let dist_center = length(center_offset);

    let time = post.fx0.x;
    let bloom_strength = post.fx0.y;
    let ca_amount = post.fx0.z;
    let blur_strength = post.fx0.w;

    let vel_yaw = post.fx1.x;
    let vel_pitch = post.fx1.y;
    let scanlines = post.fx1.z;
    let vignette = post.fx1.w;

    let res = max(post.fx2.xy, vec2<f32>(1.0));
    let texel = 1.0 / res;

    // 1. Chromatic Aberration + Camera Velocity Motion Blur
    let ca_dir = center_offset * ca_amount * 0.018;
    let velocity_vec = clamp(
        vec2<f32>(-vel_yaw, vel_pitch) * 0.015 + normalize(center_offset + vec2<f32>(1e-5)) * post.fx2.w * 0.008 * dist_center,
        vec2<f32>(-0.04),
        vec2<f32>(0.04)
    ) * blur_strength;

    var accum = vec3<f32>(0.0);
    let samples = 5;
    for (var i = 0; i < samples; i = i + 1) {
        let t = (f32(i) / f32(samples - 1)) - 0.5;
        let sample_uv = clamp(uv + velocity_vec * t, vec2<f32>(0.001), vec2<f32>(0.999));

        let r = textureSample(scene_tex, scene_sampler, clamp(sample_uv + ca_dir, vec2<f32>(0.001), vec2<f32>(0.999))).r;
        let g = textureSample(scene_tex, scene_sampler, sample_uv).g;
        let b = textureSample(scene_tex, scene_sampler, clamp(sample_uv - ca_dir, vec2<f32>(0.001), vec2<f32>(0.999))).b;
        accum += vec3<f32>(r, g, b);
    }
    var color = accum / f32(samples);

    // 2. Fast Multi-Ring Neon Bloom Filter
    if (bloom_strength > 0.01) {
        var offsets = array<vec2<f32>, 8>(
            vec2<f32>(-2.5, -2.5),
            vec2<f32>( 2.5, -2.5),
            vec2<f32>(-2.5,  2.5),
            vec2<f32>( 2.5,  2.5),
            vec2<f32>(-5.0,  0.0),
            vec2<f32>( 5.0,  0.0),
            vec2<f32>( 0.0, -5.0),
            vec2<f32>( 0.0,  5.0)
        );
        var bloom = vec3<f32>(0.0);
        for (var j = 0; j < 8; j = j + 1) {
            let suv = clamp(uv + offsets[j] * texel * 2.2, vec2<f32>(0.001), vec2<f32>(0.999));
            let s = textureSample(scene_tex, scene_sampler, suv).rgb;
            let luma = dot(s, vec3<f32>(0.2126, 0.7152, 0.0722));
            let bright = max(s - vec3<f32>(0.62), vec3<f32>(0.0)) + s * smoothstep(0.75, 1.25, luma);
            bloom += bright;
        }
        color += (bloom / 8.0) * bloom_strength;
    }

    // 3. Night Vision / Hacker Matrix Thermal Tint
    if (post.fx2.z > 0.5) {
        let luma = dot(color, vec3<f32>(0.299, 0.587, 0.114));
        color = mix(color, vec3<f32>(0.05, 1.0, 0.65) * (luma * 1.4 + 0.08), 0.72);
    }

    // 4. CRT / Cyberpunk Scanlines
    if (scanlines > 0.01) {
        let wave = sin(uv.y * res.y * 1.35 + time * 12.0) * 0.5 + 0.5;
        color *= 1.0 - (scanlines * 0.18 * wave);
    }

    // 5. Tryhard Speed Lines / Vignette
    let vig = 1.0 - smoothstep(0.35, 0.88, dist_center) * vignette;
    color *= vig;

    // 6. ACES Filmic Tonemapping + Slight Contrast Boost
    color = aces_tonemap(color * 1.08);

    return vec4<f32>(color, 1.0);
}

