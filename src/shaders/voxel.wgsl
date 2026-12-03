// ============================================================================
// ABYSSAL-MC VOXEL & LINE SHADER (WGSL)
// Unpacks 64-bit Greedy-Meshed Vertices on GPU with zero CPU float expansion.
// Supports smooth Voxel Ambient Occlusion, Emissive Neon Glow, Cyber X-Ray Grid,
// Dynamic Sun/Sky Lighting, and Distance Atmospheric Fog.
// ============================================================================

struct GlobalUniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    // x: time, y: fog_density, z: xray_grid_strength, w: fullbright_mode
    params: vec4<f32>,
};

struct ChunkPush {
    chunk_offset: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> globals: GlobalUniforms;

@group(0) @binding(1)
var atlas_tex: texture_2d<f32>;

@group(0) @binding(2)
var atlas_sampler: sampler;

@group(1) @binding(0)
var<uniform> chunk_u: ChunkPush;

struct VoxelVsIn {
    @location(0) data0: u32,
    @location(1) data1: u32,
};

struct VoxelVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) uv_tiled: vec2<f32>,
    @location(2) @interpolate(flat) tile_id: u32,
    @location(3) @interpolate(flat) normal_id: u32,
    @location(4) ao_factor: f32,
    @location(5) @interpolate(flat) emissive: f32,
};

fn get_normal(normal_id: u32) -> vec3<f32> {
    switch normal_id {
        case 0u: { return vec3<f32>(1.0, 0.0, 0.0); }
        case 1u: { return vec3<f32>(-1.0, 0.0, 0.0); }
        case 2u: { return vec3<f32>(0.0, 1.0, 0.0); }
        case 3u: { return vec3<f32>(0.0, -1.0, 0.0); }
        case 4u: { return vec3<f32>(0.0, 0.0, 1.0); }
        default: { return vec3<f32>(0.0, 0.0, -1.0); }
    }
}

@vertex
fn vs_voxel(in: VoxelVsIn) -> VoxelVsOut {
    let lx = f32(in.data0 & 0x3Fu);
    let ly = f32((in.data0 >> 6u) & 0x3Fu);
    let lz = f32((in.data0 >> 12u) & 0x3Fu);
    let normal_id = (in.data0 >> 18u) & 0x7u;
    let ao_level = (in.data0 >> 21u) & 0x3u;
    let tile_id = (in.data0 >> 23u) & 0xFFu;
    let emissive_bit = (in.data0 >> 31u) & 1u;

    let u_ext = f32(in.data1 & 0x3Fu);
    let v_ext = f32((in.data1 >> 6u) & 0x3Fu);

    let world_pos = chunk_u.chunk_offset.xyz + vec3<f32>(lx, ly, lz);

    var out: VoxelVsOut;
    out.clip_pos = globals.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_pos = world_pos;
    out.uv_tiled = vec2<f32>(u_ext, v_ext);
    out.tile_id = tile_id;
    out.normal_id = normal_id;
    // Map AO 0..3 -> 0.32 .. 1.0
    out.ao_factor = 0.30 + (f32(ao_level) / 3.0) * 0.70;
    out.emissive = f32(emissive_bit);
    return out;
}

@fragment
fn fs_voxel(in: VoxelVsOut) -> @location(0) vec4<f32> {
    // Wrap greedy-meshed UVs inside the 16x16 tile in the 256x256 texture atlas
    let local_uv = fract(in.uv_tiled);
    // Clamp slightly to avoid bleeding across neighboring atlas tiles
    let safe_uv = clamp(local_uv, vec2<f32>(0.005), vec2<f32>(0.995));

    let tile_x = f32(in.tile_id % 16u);
    let tile_y = f32(in.tile_id / 16u);
    let atlas_uv = (vec2<f32>(tile_x, tile_y) + safe_uv) / 16.0;

    let tex_color = textureSample(atlas_tex, atlas_sampler, atlas_uv);

    let normal = get_normal(in.normal_id);
    let sun_dir = normalize(globals.sun_dir.xyz);

    // Directional face shading (classic crisp voxel contrast + dynamic sun angle)
    var face_shade = 1.0;
    switch in.normal_id {
        case 2u: { face_shade = 1.00; } // +Y Top
        case 3u: { face_shade = 0.50; } // -Y Bottom
        case 0u, 1u: { face_shade = 0.82; } // +/-X
        default: { face_shade = 0.70; } // +/-Z
    }

    let ndotl = max(dot(normal, sun_dir), 0.0);
    let sun_light = mix(0.42, 1.05, ndotl) * face_shade;

    let fullbright = globals.params.w;
    var light = mix(sun_light * in.ao_factor, 1.05, fullbright);

    // Emissive Cyberpunk blocks glow brightly above 1.0 to drive post-process Bloom
    if (in.emissive > 0.5) {
        let pulse = 1.35 + 0.25 * sin(globals.params.x * 4.5 + in.world_pos.x * 0.4 + in.world_pos.z * 0.4);
        light = pulse;
    }

    var color = tex_color.rgb * light;

    // Optional Hacker X-Ray / Voxel Edge Grid Overlay
    let grid_strength = globals.params.z;
    if (grid_strength > 0.01) {
        let edge_dist = min(
            min(local_uv.x, 1.0 - local_uv.x),
            min(local_uv.y, 1.0 - local_uv.y)
        );
        let grid_line = 1.0 - smoothstep(0.0, 0.055, edge_dist);
        let neon_grid = vec3<f32>(0.0, 0.98, 0.92) * grid_line * grid_strength;
        color = mix(color, color * 0.35 + neon_grid, grid_strength * 0.65);
    }

    // Distance Cyberpunk Atmospheric Fog
    let cam_dist = distance(in.world_pos, globals.camera_pos.xyz);
    let fog_density = globals.params.y;
    let fog_factor = 1.0 - exp(-pow(cam_dist * fog_density, 2.2));
    let view_dir = normalize(in.world_pos - globals.camera_pos.xyz);
    let horizon = clamp(view_dir.y * 0.5 + 0.5, 0.0, 1.0);
    let fog_color = mix(vec3<f32>(0.05, 0.07, 0.14), vec3<f32>(0.02, 0.18, 0.28), horizon);

    let final_rgb = mix(color, fog_color, clamp(fog_factor, 0.0, 1.0));
    return vec4<f32>(final_rgb, tex_color.a);
}

// ============================================================================
// 3D LINE & PARTICLE SHADER
// ============================================================================

struct LineVsIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct LineVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_line(in: LineVsIn) -> LineVsOut {
    var out: LineVsOut;
    out.clip_pos = globals.view_proj * vec4<f32>(in.pos, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_line(in: LineVsOut) -> @location(0) vec4<f32> {
    return in.color;
}

