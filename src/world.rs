/// Multi-threaded Procedural World & Chunk Manager using Rayon + Simd-friendly Flat Arrays.
/// Includes a built-in Cyberpunk PvP Arena with Neon monoliths, parkour islands, and terrain.

use glam::{IVec3, Vec3};
use noise::{NoiseFn, Perlin};
use rayon::prelude::*;
use rustc_hash::FxHashMap;

use crate::mesher::{
    build_greedy_mesh, padded_index, GreedyMeshOutput, CHUNK_SIZE, PADDED_VOLUME,
};
use crate::texture::BlockId;

pub struct ChunkData {
    pub coord: IVec3,
    pub voxels: Box<[u8; PADDED_VOLUME]>,
    pub dirty: bool,
}

pub struct RaycastHit {
    pub block_pos: IVec3,
    pub prev_pos: IVec3,
    pub block: BlockId,
    pub distance: f32,
}

pub struct World {
    pub chunks: FxHashMap<IVec3, ChunkData>,
    pub render_distance: i32,
}

impl World {
    pub fn new(render_distance: i32) -> Self {
        let mut world = Self {
            chunks: FxHashMap::default(),
            render_distance,
        };
        world.generate_initial_world();
        world
    }

    pub fn generate_initial_world(&mut self) {
        let mut coords = Vec::new();
        for cy in 0..3 {
            for cz in -self.render_distance..=self.render_distance {
                for cx in -self.render_distance..=self.render_distance {
                    if cx * cx + cz * cz <= self.render_distance * self.render_distance + 1 {
                        coords.push(IVec3::new(cx, cy, cz));
                    }
                }
            }
        }

        let perlin = Perlin::new(1337_420);

        let generated: Vec<(IVec3, ChunkData)> = coords
            .into_par_iter()
            .map(|coord| {
                let mut voxels = Box::new([0u8; PADDED_VOLUME]);
                let base_wx = coord.x * CHUNK_SIZE as i32;
                let base_wy = coord.y * CHUNK_SIZE as i32;
                let base_wz = coord.z * CHUNK_SIZE as i32;

                for lz in 0..(CHUNK_SIZE + 2) {
                    let wz = base_wz + lz as i32 - 1;
                    for lx in 0..(CHUNK_SIZE + 2) {
                        let wx = base_wx + lx as i32 - 1;

                        let h = sample_terrain_height(&perlin, wx, wz);

                        for ly in 0..(CHUNK_SIZE + 2) {
                            let wy = base_wy + ly as i32 - 1;
                            let block = sample_world_voxel(wx, wy, wz, h);
                            if !block.is_air() {
                                voxels[padded_index(lx, ly, lz)] = block as u8;
                            }
                        }
                    }
                }

                (
                    coord,
                    ChunkData {
                        coord,
                        voxels,
                        dirty: true,
                    },
                )
            })
            .collect();

        for (coord, chunk) in generated {
            self.chunks.insert(coord, chunk);
        }
    }

    /// Parallel greedy meshing of all dirty chunks using Rayon work-stealing pool.
    pub fn mesh_dirty_chunks(&mut self) -> Vec<(IVec3, GreedyMeshOutput)> {
        let dirty_coords: Vec<IVec3> = self
            .chunks
            .iter()
            .filter_map(|(c, ch)| if ch.dirty { Some(*c) } else { None })
            .collect();

        if dirty_coords.is_empty() {
            return Vec::new();
        }

        let outputs: Vec<(IVec3, GreedyMeshOutput)> = dirty_coords
            .par_iter()
            .filter_map(|coord| {
                self.chunks
                    .get(coord)
                    .map(|chunk| (*coord, build_greedy_mesh(&chunk.voxels)))
            })
            .collect();

        for coord in dirty_coords {
            if let Some(ch) = self.chunks.get_mut(&coord) {
                ch.dirty = false;
            }
        }

        outputs
    }

    pub fn get_block(&self, wp: IVec3) -> BlockId {
        let cx = wp.x.div_euclid(CHUNK_SIZE as i32);
        let cy = wp.y.div_euclid(CHUNK_SIZE as i32);
        let cz = wp.z.div_euclid(CHUNK_SIZE as i32);
        let lx = wp.x.rem_euclid(CHUNK_SIZE as i32) as usize + 1;
        let ly = wp.y.rem_euclid(CHUNK_SIZE as i32) as usize + 1;
        let lz = wp.z.rem_euclid(CHUNK_SIZE as i32) as usize + 1;

        if let Some(chunk) = self.chunks.get(&IVec3::new(cx, cy, cz)) {
            BlockId::from(chunk.voxels[padded_index(lx, ly, lz)])
        } else {
            BlockId::Air
        }
    }

    /// Updates a voxel in the main chunk AND any neighboring chunk whose 1-block halo overlaps it.
    pub fn set_block(&mut self, wp: IVec3, block: BlockId) -> bool {
        let cx = wp.x.div_euclid(CHUNK_SIZE as i32);
        let cy = wp.y.div_euclid(CHUNK_SIZE as i32);
        let cz = wp.z.div_euclid(CHUNK_SIZE as i32);

        if !self.chunks.contains_key(&IVec3::new(cx, cy, cz)) {
            return false;
        }

        // Update primary chunk and halo neighbors (-1..=1 around chunk)
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let cc = IVec3::new(cx + dx, cy + dy, cz + dz);
                    let rel_x = wp.x - cc.x * CHUNK_SIZE as i32 + 1;
                    let rel_y = wp.y - cc.y * CHUNK_SIZE as i32 + 1;
                    let rel_z = wp.z - cc.z * CHUNK_SIZE as i32 + 1;

                    if (0..(CHUNK_SIZE as i32 + 2)).contains(&rel_x)
                        && (0..(CHUNK_SIZE as i32 + 2)).contains(&rel_y)
                        && (0..(CHUNK_SIZE as i32 + 2)).contains(&rel_z)
                    {
                        if let Some(chunk) = self.chunks.get_mut(&cc) {
                            chunk.voxels
                                [padded_index(rel_x as usize, rel_y as usize, rel_z as usize)] =
                                block as u8;
                            chunk.dirty = true;
                        }
                    }
                }
            }
        }

        true
    }

    /// Fast Voxel Traversal (Amanatides & Woo DDA algorithm) for zero-allocation raycasting.
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RaycastHit> {
        let dir = dir.normalize_or_zero();
        if dir.length_squared() < 1e-6 {
            return None;
        }

        let mut curr = origin.floor().as_ivec3();
        let step = IVec3::new(
            if dir.x >= 0.0 { 1 } else { -1 },
            if dir.y >= 0.0 { 1 } else { -1 },
            if dir.z >= 0.0 { 1 } else { -1 },
        );

        let next_boundary = Vec3::new(
            (curr.x + if step.x > 0 { 1 } else { 0 }) as f32,
            (curr.y + if step.y > 0 { 1 } else { 0 }) as f32,
            (curr.z + if step.z > 0 { 1 } else { 0 }) as f32,
        );

        let mut t_max = Vec3::new(
            if dir.x.abs() > 1e-6 {
                (next_boundary.x - origin.x) / dir.x
            } else {
                f32::INFINITY
            },
            if dir.y.abs() > 1e-6 {
                (next_boundary.y - origin.y) / dir.y
            } else {
                f32::INFINITY
            },
            if dir.z.abs() > 1e-6 {
                (next_boundary.z - origin.z) / dir.z
            } else {
                f32::INFINITY
            },
        );

        let t_delta = Vec3::new(
            if dir.x.abs() > 1e-6 {
                (1.0 / dir.x).abs()
            } else {
                f32::INFINITY
            },
            if dir.y.abs() > 1e-6 {
                (1.0 / dir.y).abs()
            } else {
                f32::INFINITY
            },
            if dir.z.abs() > 1e-6 {
                (1.0 / dir.z).abs()
            } else {
                f32::INFINITY
            },
        );

        let mut prev = curr;
        let mut dist = 0.0;

        for _ in 0..192 {
            let block = self.get_block(curr);
            if block.is_solid() {
                return Some(RaycastHit {
                    block_pos: curr,
                    prev_pos: prev,
                    block,
                    distance: dist,
                });
            }

            prev = curr;
            if t_max.x < t_max.y {
                if t_max.x < t_max.z {
                    curr.x += step.x;
                    dist = t_max.x;
                    t_max.x += t_delta.x;
                } else {
                    curr.z += step.z;
                    dist = t_max.z;
                    t_max.z += t_delta.z;
                }
            } else if t_max.y < t_max.z {
                curr.y += step.y;
                dist = t_max.y;
                t_max.y += t_delta.y;
            } else {
                curr.z += step.z;
                dist = t_max.z;
                t_max.z += t_delta.z;
            }

            if dist > max_dist {
                break;
            }
        }

        None
    }
}

fn sample_terrain_height(perlin: &Perlin, wx: i32, wz: i32) -> i32 {
    let fx = wx as f64 * 0.015;
    let fz = wz as f64 * 0.015;
    let n1 = perlin.get([fx, fz]);
    let n2 = perlin.get([fx * 2.5 + 19.3, fz * 2.5 - 7.1]) * 0.45;
    let n3 = perlin.get([fx * 6.0, fz * 6.0]) * 0.15;

    // Flatten central Cyberpunk PvP Arena around (0, 0)
    let dist_center = ((wx * wx + wz * wz) as f32).sqrt();
    let arena_blend = ((dist_center - 18.0) / 16.0).clamp(0.0, 1.0);

    let natural_h = 24.0 + ((n1 + n2 + n3) as f32) * 16.0;
    let blended = 24.0 * (1.0 - arena_blend) + natural_h * arena_blend;
    blended.round() as i32
}

fn sample_world_voxel(wx: i32, wy: i32, wz: i32, surface_y: i32) -> BlockId {
    if wy < 0 {
        return BlockId::Air;
    }
    if wy == 0 {
        return BlockId::Obsidian;
    }

    let ax = wx.abs();
    let az = wz.abs();

    // Central Cyberpunk PvP Arena Floor & Neon Grid at (-16..=16, -16..=16)
    if ax <= 16 && az <= 16 {
        if wy < 24 {
            return BlockId::Obsidian;
        }
        if wy == 24 {
            if ax == 16 || az == 16 {
                return BlockId::GoldBlock;
            }
            if (ax % 6 == 0) || (az % 6 == 0) {
                return if (ax + az) % 12 == 0 {
                    BlockId::NeonMagenta
                } else {
                    BlockId::NeonCyan
                };
            }
            return BlockId::Obsidian;
        }

        // 4 Corner Cyber Monolith Pillars with Neon Strips
        if (ax == 14 || ax == 15) && (az == 14 || az == 15) && wy <= 40 {
            if wy == 40 {
                return BlockId::GoldBlock;
            }
            if ax == 14 && az == 14 && (wy % 2 == 0) {
                return BlockId::NeonCyan;
            }
            return BlockId::Obsidian;
        }

        // Floating Bridge Practice Platforms & Neon Arch
        if ax <= 2 && az == 16 && wy > 24 && wy <= 34 {
            if wy == 34 || ax == 2 {
                return BlockId::NeonMagenta;
            }
        }
    }

    // Floating Parkour & Bridge Islands above the arena
    let ring_dist = (((wx * wx + wz * wz) as f32).sqrt() - 26.0).abs();
    if ring_dist < 2.2 && wy == 35 {
        return if (wx + wz).rem_euclid(4) == 0 {
            BlockId::NeonCyan
        } else {
            BlockId::Obsidian
        };
    }

    // Standard Biome Terrain
    if wy > surface_y {
        if wy <= 19 {
            return BlockId::Water;
        }
        // Procedural Oak + Cyber Trees on hills
        if surface_y >= 25 && ax > 20 && az > 20 {
            let tree_cell_x = wx.div_euclid(11);
            let tree_cell_z = wz.div_euclid(11);
            let h = ((tree_cell_x * 73856093) ^ (tree_cell_z * 19349663)).unsigned_abs();
            if (h % 5) == 0 {
                let tx = tree_cell_x * 11 + 5;
                let tz = tree_cell_z * 11 + 5;
                if wx == tx && wz == tz && wy <= surface_y + 5 {
                    return BlockId::OakLog;
                }
                let ldx = (wx - tx).abs();
                let ldz = (wz - tz).abs();
                let ldy = wy - (surface_y + 5);
                if ldy >= -1 && ldy <= 2 && (ldx + ldz + ldy.abs()) <= 3 {
                    return if (h % 15) == 0 && ldx == 0 && ldz == 0 && ldy == 1 {
                        BlockId::NeonCyan
                    } else {
                        BlockId::OakLeaves
                    };
                }
            }
        }
        return BlockId::Air;
    }

    if wy == surface_y {
        if surface_y <= 20 {
            BlockId::Sand
        } else if surface_y >= 40 {
            BlockId::Snow
        } else {
            BlockId::Grass
        }
    } else if wy >= surface_y - 3 {
        if surface_y <= 20 {
            BlockId::Sand
        } else {
            BlockId::Dirt
        }
    } else if (wx + wy + wz).rem_euclid(29) == 0 {
        BlockId::NeonCyan
    } else {
        BlockId::Stone
    }
}

