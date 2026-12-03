/// Hyper-Optimized Binary & 2D Greedy Mesher with Bitpacked 64-bit Vertices.
///
/// Each vertex is compressed into 8 bytes (two `u32` words) to minimize PCIe/VRAM bandwidth:
/// Word 0 (`data0`):
///   - bits 0..6   (6 bits) : Local X (0..32)
///   - bits 6..12  (6 bits) : Local Y (0..32)
///   - bits 12..18 (6 bits) : Local Z (0..32)
///   - bits 18..21 (3 bits) : Face Normal Index (0:+X, 1:-X, 2:+Y, 3:-Y, 4:+Z, 5:-Z)
///   - bits 21..23 (2 bits) : Ambient Occlusion Level (0..3)
///   - bits 23..31 (8 bits) : Texture Atlas Tile ID (0..255)
///   - bit  31     (1 bit)  : Emissive Flag (0 or 1)
///
/// Word 1 (`data1`):
///   - bits 0..6   (6 bits) : Greedy Quad U extent (0..32)
///   - bits 6..12  (6 bits) : Greedy Quad V extent (0..32)
///   - bits 12..14 (2 bits) : Corner ID (0..3)

use bytemuck::{Pod, Zeroable};
use crate::texture::BlockId;

pub const CHUNK_SIZE: usize = 32;
pub const CHUNK_VOLUME: usize = CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE;
/// Padded chunk size (34^3) including 1-voxel halo on all 6 sides for branchless neighbor/AO lookups.
pub const PADDED_SIZE: usize = CHUNK_SIZE + 2;
pub const PADDED_VOLUME: usize = PADDED_SIZE * PADDED_SIZE * PADDED_SIZE;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct PackedVertex {
    pub data0: u32,
    pub data1: u32,
}

impl PackedVertex {
    #[inline(always)]
    pub fn new(
        x: u32,
        y: u32,
        z: u32,
        normal: u32,
        ao: u32,
        tex_id: u32,
        emissive: bool,
        u_ext: u32,
        v_ext: u32,
        corner: u32,
    ) -> Self {
        let data0 = (x & 0x3F)
            | ((y & 0x3F) << 6)
            | ((z & 0x3F) << 12)
            | ((normal & 0x7) << 18)
            | ((ao & 0x3) << 21)
            | ((tex_id & 0xFF) << 23)
            | ((emissive as u32) << 31);
        let data1 = (u_ext & 0x3F) | ((v_ext & 0x3F) << 6) | ((corner & 0x3) << 12);
        Self { data0, data1 }
    }
}

#[inline(always)]
pub fn padded_index(x: usize, y: usize, z: usize) -> usize {
    x + z * PADDED_SIZE + y * (PADDED_SIZE * PADDED_SIZE)
}

#[inline(always)]
fn vertex_ao(side1: bool, side2: bool, corner: bool) -> u32 {
    if side1 && side2 {
        0
    } else {
        3 - (side1 as u32 + side2 as u32 + corner as u32)
    }
}

pub struct GreedyMeshOutput {
    pub vertices: Vec<PackedVertex>,
    pub indices: Vec<u32>,
    pub raw_faces_merged: u32,
    pub greedy_quads_out: u32,
}

/// Performs 2D Greedy Meshing across all 6 face orientations of a 34^3 padded chunk.
/// Merges adjacent identical faces (same texture, AO signature, and emission) into single quads.
pub fn build_greedy_mesh(voxels: &[u8; PADDED_VOLUME]) -> GreedyMeshOutput {
    let mut vertices = Vec::with_capacity(2048);
    let mut indices = Vec::with_capacity(3072);
    let mut raw_faces_merged = 0u32;
    let mut greedy_quads_out = 0u32;

    // Mask stores 0 if empty, or packed (tex_id | ao_packed | emissive) if visible face exists
    let mut mask = [0u32; CHUNK_SIZE * CHUNK_SIZE];

    // Iterate over all 6 face directions:
    // 0: +X, 1: -X, 2: +Y, 3: -Y, 4: +Z, 5: -Z
    for face in 0..6u8 {
        for slice in 1..=CHUNK_SIZE {
            mask.fill(0);
            let mut has_faces = false;

            for v in 1..=CHUNK_SIZE {
                for u in 1..=CHUNK_SIZE {
                    let (x, y, z, nx, ny, nz) = match face {
                        0 => (slice, v, u, slice + 1, v, u),         // +X
                        1 => (slice, v, u, slice - 1, v, u),         // -X
                        2 => (u, slice, v, u, slice + 1, v),         // +Y
                        3 => (u, slice, v, u, slice - 1, v),         // -Y
                        4 => (u, v, slice, u, v, slice + 1),         // +Z
                        _ => (u, v, slice, u, v, slice - 1),         // -Z
                    };

                    let block = BlockId::from(voxels[padded_index(x, y, z)]);
                    if block.is_air() {
                        continue;
                    }

                    let neighbor = BlockId::from(voxels[padded_index(nx, ny, nz)]);
                    // Cull face if neighbor is solid, or if both are water
                    if neighbor.is_solid() || (block == BlockId::Water && neighbor == BlockId::Water) {
                        continue;
                    }

                    raw_faces_merged += 1;
                    has_faces = true;

                    // Compute smooth 4-corner voxel Ambient Occlusion in the neighbor plane
                    let (ao0, ao1, ao2, ao3) = compute_face_ao(voxels, face, nx, ny, nz);
                    let tex_id = block.texture_index(face) as u32;
                    let emissive = block.is_emissive() as u32;

                    // Pack signature so greedy merge only combines identical AO + texture quads
                    let sig = 0x8000_0000
                        | tex_id
                        | (ao0 << 8)
                        | (ao1 << 10)
                        | (ao2 << 12)
                        | (ao3 << 14)
                        | (emissive << 16);

                    mask[(v - 1) * CHUNK_SIZE + (u - 1)] = sig;
                }
            }

            if !has_faces {
                continue;
            }

            // 2D Greedy Meshing pass on `mask`
            for j in 0..CHUNK_SIZE {
                let mut i = 0;
                while i < CHUNK_SIZE {
                    let sig = mask[j * CHUNK_SIZE + i];
                    if sig == 0 {
                        i += 1;
                        continue;
                    }

                    // Compute width (w) along u
                    let mut w = 1;
                    while i + w < CHUNK_SIZE && mask[j * CHUNK_SIZE + (i + w)] == sig {
                        w += 1;
                    }

                    // Compute height (h) along v
                    let mut h = 1;
                    'outer: while j + h < CHUNK_SIZE {
                        for k in 0..w {
                            if mask[(j + h) * CHUNK_SIZE + (i + k)] != sig {
                                break 'outer;
                            }
                        }
                        h += 1;
                    }

                    // Clear merged area
                    for dh in 0..h {
                        for dw in 0..w {
                            mask[(j + dh) * CHUNK_SIZE + (i + dw)] = 0;
                        }
                    }

                    // Unpack signature
                    let tex_id = sig & 0xFF;
                    let ao0 = (sig >> 8) & 0x3;
                    let ao1 = (sig >> 10) & 0x3;
                    let ao2 = (sig >> 12) & 0x3;
                    let ao3 = (sig >> 14) & 0x3;
                    let emissive = ((sig >> 16) & 1) != 0;

                    let s = (slice - 1) as u32;
                    let u0 = i as u32;
                    let v0 = j as u32;
                    let wu = w as u32;
                    let hv = h as u32;

                    // Emit 4 vertices in counter-clockwise winding order
                    let corners: [([u32; 3], [u32; 2], u32, u32); 4] = match face {
                        // +X (normal 0)
                        0 => [
                            ([s + 1, v0, u0 + wu], [0, 0], ao0, 0),
                            ([s + 1, v0, u0], [wu, 0], ao1, 1),
                            ([s + 1, v0 + hv, u0], [wu, hv], ao2, 2),
                            ([s + 1, v0 + hv, u0 + wu], [0, hv], ao3, 3),
                        ],
                        // -X (normal 1)
                        1 => [
                            ([s, v0, u0], [0, 0], ao0, 0),
                            ([s, v0, u0 + wu], [wu, 0], ao1, 1),
                            ([s, v0 + hv, u0 + wu], [wu, hv], ao2, 2),
                            ([s, v0 + hv, u0], [0, hv], ao3, 3),
                        ],
                        // +Y (normal 2)
                        2 => [
                            ([u0, s + 1, v0 + hv], [0, 0], ao0, 0),
                            ([u0 + wu, s + 1, v0 + hv], [wu, 0], ao1, 1),
                            ([u0 + wu, s + 1, v0], [wu, hv], ao2, 2),
                            ([u0, s + 1, v0], [0, hv], ao3, 3),
                        ],
                        // -Y (normal 3)
                        3 => [
                            ([u0, s, v0], [0, 0], ao0, 0),
                            ([u0 + wu, s, v0], [wu, 0], ao1, 1),
                            ([u0 + wu, s, v0 + hv], [wu, hv], ao2, 2),
                            ([u0, s, v0 + hv], [0, hv], ao3, 3),
                        ],
                        // +Z (normal 4)
                        4 => [
                            ([u0, v0, s + 1], [0, 0], ao0, 0),
                            ([u0 + wu, v0, s + 1], [wu, 0], ao1, 1),
                            ([u0 + wu, v0 + hv, s + 1], [wu, hv], ao2, 2),
                            ([u0, v0 + hv, s + 1], [0, hv], ao3, 3),
                        ],
                        // -Z (normal 5)
                        _ => [
                            ([u0 + wu, v0, s], [0, 0], ao0, 0),
                            ([u0, v0, s], [wu, 0], ao1, 1),
                            ([u0, v0 + hv, s], [wu, hv], ao2, 2),
                            ([u0 + wu, v0 + hv, s], [0, hv], ao3, 3),
                        ],
                    };

                    let base_idx = vertices.len() as u32;
                    for (pos, uv, ao, corner_id) in corners {
                        vertices.push(PackedVertex::new(
                            pos[0],
                            pos[1],
                            pos[2],
                            face as u32,
                            ao,
                            tex_id,
                            emissive,
                            uv[0],
                            uv[1],
                            corner_id,
                        ));
                    }

                    // Flip quad diagonal based on AO anisotropy to avoid shading artifacts
                    if ao0 + ao2 > ao1 + ao3 {
                        indices.extend_from_slice(&[
                            base_idx,
                            base_idx + 1,
                            base_idx + 2,
                            base_idx,
                            base_idx + 2,
                            base_idx + 3,
                        ]);
                    } else {
                        indices.extend_from_slice(&[
                            base_idx + 1,
                            base_idx + 2,
                            base_idx + 3,
                            base_idx + 1,
                            base_idx + 3,
                            base_idx,
                        ]);
                    }

                    greedy_quads_out += 1;
                    i += w;
                }
            }
        }
    }

    GreedyMeshOutput {
        vertices,
        indices,
        raw_faces_merged,
        greedy_quads_out,
    }
}

#[inline(always)]
fn is_occluder(voxels: &[u8; PADDED_VOLUME], x: usize, y: usize, z: usize) -> bool {
    BlockId::from(voxels[padded_index(x, y, z)]).is_solid()
}

fn compute_face_ao(
    voxels: &[u8; PADDED_VOLUME],
    face: u8,
    nx: usize,
    ny: usize,
    nz: usize,
) -> (u32, u32, u32, u32) {
    match face {
        // +Y / -Y plane
        2 | 3 => {
            let n = is_occluder(voxels, nx, ny, nz - 1);
            let s = is_occluder(voxels, nx, ny, nz + 1);
            let w = is_occluder(voxels, nx - 1, ny, nz);
            let e = is_occluder(voxels, nx + 1, ny, nz);
            let nw = is_occluder(voxels, nx - 1, ny, nz - 1);
            let ne = is_occluder(voxels, nx + 1, ny, nz - 1);
            let sw = is_occluder(voxels, nx - 1, ny, nz + 1);
            let se = is_occluder(voxels, nx + 1, ny, nz + 1);
            if face == 2 {
                (
                    vertex_ao(w, s, sw),
                    vertex_ao(e, s, se),
                    vertex_ao(e, n, ne),
                    vertex_ao(w, n, nw),
                )
            } else {
                (
                    vertex_ao(w, n, nw),
                    vertex_ao(e, n, ne),
                    vertex_ao(e, s, se),
                    vertex_ao(w, s, sw),
                )
            }
        }
        // +X / -X plane
        0 | 1 => {
            let d = is_occluder(voxels, nx, ny - 1, nz);
            let u = is_occluder(voxels, nx, ny + 1, nz);
            let b = is_occluder(voxels, nx, ny, nz - 1);
            let f = is_occluder(voxels, nx, ny, nz + 1);
            let db = is_occluder(voxels, nx, ny - 1, nz - 1);
            let df = is_occluder(voxels, nx, ny - 1, nz + 1);
            let ub = is_occluder(voxels, nx, ny + 1, nz - 1);
            let uf = is_occluder(voxels, nx, ny + 1, nz + 1);
            if face == 0 {
                (
                    vertex_ao(d, f, df),
                    vertex_ao(d, b, db),
                    vertex_ao(u, b, ub),
                    vertex_ao(u, f, uf),
                )
            } else {
                (
                    vertex_ao(d, b, db),
                    vertex_ao(d, f, df),
                    vertex_ao(u, f, uf),
                    vertex_ao(u, b, ub),
                )
            }
        }
        // +Z / -Z plane
        _ => {
            let d = is_occluder(voxels, nx, ny - 1, nz);
            let u = is_occluder(voxels, nx, ny + 1, nz);
            let l = is_occluder(voxels, nx - 1, ny, nz);
            let r = is_occluder(voxels, nx + 1, ny, nz);
            let dl = is_occluder(voxels, nx - 1, ny - 1, nz);
            let dr = is_occluder(voxels, nx + 1, ny - 1, nz);
            let ul = is_occluder(voxels, nx - 1, ny + 1, nz);
            let ur = is_occluder(voxels, nx + 1, ny + 1, nz);
            if face == 4 {
                (
                    vertex_ao(d, l, dl),
                    vertex_ao(d, r, dr),
                    vertex_ao(u, r, ur),
                    vertex_ao(u, l, ul),
                )
            } else {
                (
                    vertex_ao(d, r, dr),
                    vertex_ao(d, l, dl),
                    vertex_ao(u, l, ul),
                    vertex_ao(u, r, ur),
                )
            }
        }
    }
}

