/// Procedural 16x16 Block Texture Atlas (256x256 RGBA8 = 16x16 tiles)
/// Generates crisp pixel-art voxel textures at startup with zero external image dependencies.

pub const TILE_SIZE: u32 = 16;
pub const ATLAS_TILES: u32 = 16;
pub const ATLAS_WIDTH: u32 = TILE_SIZE * ATLAS_TILES;
pub const ATLAS_HEIGHT: u32 = TILE_SIZE * ATLAS_TILES;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BlockId {
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
    Cobblestone = 4,
    OakLog = 5,
    OakLeaves = 6,
    Sand = 7,
    Water = 8,
    NeonCyan = 9,
    NeonMagenta = 10,
    Obsidian = 11,
    GoldBlock = 12,
    Brick = 13,
    Snow = 14,
}

impl BlockId {
    pub const HOTBAR_BLOCKS: [BlockId; 9] = [
        BlockId::Stone,
        BlockId::Cobblestone,
        BlockId::Grass,
        BlockId::OakLog,
        BlockId::NeonCyan,
        BlockId::NeonMagenta,
        BlockId::Obsidian,
        BlockId::GoldBlock,
        BlockId::Brick,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BlockId::Air => "AIR",
            BlockId::Grass => "GRASS_BLK",
            BlockId::Dirt => "DIRT_BLK",
            BlockId::Stone => "STONE_BLK",
            BlockId::Cobblestone => "COBBLE_PVP",
            BlockId::OakLog => "OAK_LOG",
            BlockId::OakLeaves => "OAK_LEAVES",
            BlockId::Sand => "SAND_BLK",
            BlockId::Water => "HYDRO_NODE",
            BlockId::NeonCyan => "CYBER_CYAN [EMISSIVE]",
            BlockId::NeonMagenta => "SYNTH_MAGENTA [EMISSIVE]",
            BlockId::Obsidian => "ABYSS_OBSIDIAN",
            BlockId::GoldBlock => "TRYHARD_GOLD",
            BlockId::Brick => "ARENA_BRICK",
            BlockId::Snow => "CRYO_SNOW",
        }
    }

    pub fn is_air(self) -> bool {
        self == BlockId::Air
    }

    pub fn is_transparent(self) -> bool {
        matches!(self, BlockId::Air | BlockId::Water)
    }

    pub fn is_solid(self) -> bool {
        !matches!(self, BlockId::Air | BlockId::Water)
    }

    pub fn is_emissive(self) -> bool {
        matches!(self, BlockId::NeonCyan | BlockId::NeonMagenta)
    }

    /// Returns the tile index (0..255) for a given face direction:
    /// 0: +X, 1: -X, 2: +Y (Top), 3: -Y (Bottom), 4: +Z, 5: -Z
    pub fn texture_index(self, face: u8) -> u8 {
        match self {
            BlockId::Air => 0,
            BlockId::Grass => match face {
                2 => 1, // Grass Top
                3 => 2, // Dirt Bottom
                _ => 3, // Grass Side
            },
            BlockId::Dirt => 2,
            BlockId::Stone => 4,
            BlockId::Cobblestone => 5,
            BlockId::OakLog => match face {
                2 | 3 => 7, // Log Top/Bottom
                _ => 6,     // Log Bark
            },
            BlockId::OakLeaves => 8,
            BlockId::Sand => 9,
            BlockId::Water => 10,
            BlockId::NeonCyan => 11,
            BlockId::NeonMagenta => 12,
            BlockId::Obsidian => 13,
            BlockId::GoldBlock => 14,
            BlockId::Brick => 15,
            BlockId::Snow => 16,
        }
    }

    pub fn particle_color(self) -> [f32; 3] {
        match self {
            BlockId::Grass => [0.28, 0.78, 0.25],
            BlockId::Dirt => [0.52, 0.35, 0.22],
            BlockId::Stone | BlockId::Cobblestone => [0.55, 0.57, 0.60],
            BlockId::OakLog => [0.45, 0.32, 0.18],
            BlockId::OakLeaves => [0.18, 0.62, 0.20],
            BlockId::Sand => [0.88, 0.84, 0.60],
            BlockId::Water => [0.15, 0.55, 0.95],
            BlockId::NeonCyan => [0.0, 1.0, 0.95],
            BlockId::NeonMagenta => [1.0, 0.1, 0.85],
            BlockId::Obsidian => [0.15, 0.08, 0.25],
            BlockId::GoldBlock => [1.0, 0.85, 0.15],
            BlockId::Brick => [0.72, 0.28, 0.22],
            BlockId::Snow => [0.95, 0.98, 1.0],
            BlockId::Air => [1.0, 1.0, 1.0],
        }
    }
}

impl From<u8> for BlockId {
    fn from(v: u8) -> Self {
        match v {
            1 => BlockId::Grass,
            2 => BlockId::Dirt,
            3 => BlockId::Stone,
            4 => BlockId::Cobblestone,
            5 => BlockId::OakLog,
            6 => BlockId::OakLeaves,
            7 => BlockId::Sand,
            8 => BlockId::Water,
            9 => BlockId::NeonCyan,
            10 => BlockId::NeonMagenta,
            11 => BlockId::Obsidian,
            12 => BlockId::GoldBlock,
            13 => BlockId::Brick,
            14 => BlockId::Snow,
            _ => BlockId::Air,
        }
    }
}

fn hash2d(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x.wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

pub fn generate_procedural_atlas() -> Vec<u8> {
    let mut data = vec![0u8; (ATLAS_WIDTH * ATLAS_HEIGHT * 4) as usize];

    let mut set_pixel = |tile_idx: u8, px: u32, py: u32, rgba: [u8; 4]| {
        let tx = (tile_idx as u32) % ATLAS_TILES;
        let ty = (tile_idx as u32) / ATLAS_TILES;
        let gx = tx * TILE_SIZE + px;
        let gy = ty * TILE_SIZE + py;
        let idx = ((gy * ATLAS_WIDTH + gx) * 4) as usize;
        data[idx..idx + 4].copy_from_slice(&rgba);
    };

    for tile in 1..=16u8 {
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let h = hash2d(x, y, tile as u32);
                let jitter = ((h & 0x1F) as i32) - 16;

                let clamp = |v: i32| v.clamp(0, 255) as u8;

                let color = match tile {
                    // 1: Grass Top
                    1 => {
                        let blades = if (h & 7) == 0 { 18 } else { 0 };
                        [
                            clamp(52 + jitter / 2),
                            clamp(168 + jitter + blades),
                            clamp(58 + jitter / 2),
                            255,
                        ]
                    }
                    // 2: Dirt
                    2 => {
                        let pebble = if (h & 15) == 0 { -22 } else { 0 };
                        [
                            clamp(124 + jitter + pebble),
                            clamp(88 + jitter + pebble),
                            clamp(56 + jitter + pebble),
                            255,
                        ]
                    }
                    // 3: Grass Side
                    3 => {
                        let grass_edge = 3 + ((hash2d(x, 0, 99) & 3) as u32);
                        if y < grass_edge {
                            [
                                clamp(54 + jitter / 2),
                                clamp(165 + jitter),
                                clamp(60 + jitter / 2),
                                255,
                            ]
                        } else {
                            [
                                clamp(124 + jitter),
                                clamp(88 + jitter),
                                clamp(56 + jitter),
                                255,
                            ]
                        }
                    }
                    // 4: Stone
                    4 => {
                        let strata = (((y * 3 + (x / 2)) % 7) as i32 - 3) * 4;
                        let base = 126 + jitter / 2 + strata;
                        [clamp(base), clamp(base + 2), clamp(base + 6), 255]
                    }
                    // 5: Cobblestone (High contrast PvP border + cellular pattern)
                    5 => {
                        let edge = x == 0 || y == 0 || x == 15 || y == 15;
                        let cell = ((x / 4 + y / 4) & 1) as i32 * 22;
                        let crack = if (x % 4 == 0) || (y % 4 == 0) { -35 } else { 0 };
                        let base = if edge {
                            75
                        } else {
                            120 + cell + crack + jitter
                        };
                        [clamp(base), clamp(base + 2), clamp(base + 5), 255]
                    }
                    // 6: Oak Log Side
                    6 => {
                        let stripe = if (x % 4 == 0) || (x % 4 == 3) { -18 } else { 10 };
                        [
                            clamp(102 + stripe + jitter / 2),
                            clamp(76 + stripe + jitter / 2),
                            clamp(44 + stripe + jitter / 2),
                            255,
                        ]
                    }
                    // 7: Oak Log Top
                    7 => {
                        let dx = (x as i32 - 7).abs();
                        let dy = (y as i32 - 7).abs();
                        let ring = dx.max(dy);
                        if ring >= 7 {
                            [clamp(95 + jitter / 2), clamp(70 + jitter / 2), clamp(40), 255]
                        } else {
                            let r_mod = (ring % 2) * 16;
                            [
                                clamp(168 - r_mod + jitter / 3),
                                clamp(136 - r_mod + jitter / 3),
                                clamp(84 - r_mod + jitter / 3),
                                255,
                            ]
                        }
                    }
                    // 8: Oak Leaves
                    8 => {
                        let highlight = if (h & 3) == 0 { 22 } else { -12 };
                        [
                            clamp(34 + highlight + jitter / 2),
                            clamp(132 + highlight + jitter),
                            clamp(42 + highlight + jitter / 2),
                            255,
                        ]
                    }
                    // 9: Sand
                    9 => {
                        let wave = (((x + y * 2) % 8) as i32 - 4) * 3;
                        [
                            clamp(224 + wave + jitter / 2),
                            clamp(210 + wave + jitter / 2),
                            clamp(154 + wave + jitter / 2),
                            255,
                        ]
                    }
                    // 10: Water
                    10 => {
                        let ripple = if ((x + y * 3) % 7) < 2 { 28 } else { 0 };
                        [
                            clamp(28 + ripple),
                            clamp(115 + ripple + jitter / 2),
                            clamp(225 + ripple / 2),
                            210,
                        ]
                    }
                    // 11: Cyber Neon Cyan (Emissive Grid Block)
                    11 => {
                        let border = x <= 1 || y <= 1 || x >= 14 || y >= 14;
                        let cross = x == 7 || x == 8 || y == 7 || y == 8;
                        if border {
                            [0, 255, 245, 255]
                        } else if cross {
                            [0, 200, 220, 255]
                        } else {
                            [14, 34, 48, 255]
                        }
                    }
                    // 12: Synth Neon Magenta (Emissive Circuit Block)
                    12 => {
                        let border = x <= 1 || y <= 1 || x >= 14 || y >= 14;
                        let diag = (x == y) || (x + y == 15);
                        if border {
                            [255, 25, 220, 255]
                        } else if diag {
                            [220, 20, 185, 255]
                        } else {
                            [38, 12, 44, 255]
                        }
                    }
                    // 13: Abyss Obsidian
                    13 => {
                        let glint = if (h & 15) == 0 { 45 } else { 0 };
                        [
                            clamp(24 + glint + jitter / 2),
                            clamp(16 + glint / 2 + jitter / 2),
                            clamp(42 + glint + jitter / 2),
                            255,
                        ]
                    }
                    // 14: Tryhard Gold Block
                    14 => {
                        let border = x == 0 || y == 0 || x == 15 || y == 15;
                        let shine = ((x as i32 + y as i32) % 10 - 5).abs() * 8;
                        if border {
                            [210, 155, 20, 255]
                        } else {
                            [
                                clamp(245 + shine / 2),
                                clamp(200 + shine + jitter / 2),
                                clamp(45 + shine),
                                255,
                            ]
                        }
                    }
                    // 15: Arena Brick
                    15 => {
                        let row = y / 4;
                        let mortar_y = (y % 4) == 0;
                        let mortar_x = ((x + row * 4) % 8) == 0;
                        if mortar_y || mortar_x {
                            [175, 170, 162, 255]
                        } else {
                            [
                                clamp(165 + jitter),
                                clamp(68 + jitter / 2),
                                clamp(54 + jitter / 2),
                                255,
                            ]
                        }
                    }
                    // 16: Cryo Snow
                    _ => [
                        clamp(235 + jitter / 3),
                        clamp(245 + jitter / 3),
                        clamp(255),
                        255,
                    ],
                };
                set_pixel(tile, x, y, color);
            }
        }
    }

    data
}

