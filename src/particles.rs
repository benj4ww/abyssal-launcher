/// Instanced 3D Voxel Particle & Neon Trail System + Target Wireframe Generator.
/// Used for Tryhard PvP block hit bursts, critical hit sparks, and sprint trails.

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Vec3};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct LineVertex {
    pub pos: [f32; 3],
    pub color: [f32; 4],
}

pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub color: [f32; 4],
    pub size: f32,
    pub life: f32,
    pub max_life: f32,
    pub gravity: f32,
}

pub struct ParticleSystem {
    pub particles: Vec<Particle>,
    rng_state: u32,
}

impl ParticleSystem {
    pub fn new() -> Self {
        Self {
            particles: Vec::with_capacity(2048),
            rng_state: 0xCAFE_BABE,
        }
    }

    fn next_f32(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x & 0x00FF_FFFF) as f32 / 16777216.0
    }

    fn rand_range(&mut self, min: f32, max: f32) -> f32 {
        min + self.next_f32() * (max - min)
    }

    /// Spawns a high-velocity burst of neon + block particles on block break, placement, or PvP combo.
    pub fn spawn_block_burst(&mut self, center: Vec3, base_rgb: [f32; 3], count: usize, neon_boost: bool) {
        for _ in 0..count {
            let vx = self.rand_range(-4.8, 4.8);
            let vy = self.rand_range(1.5, 6.8);
            let vz = self.rand_range(-4.8, 4.8);
            let offset = Vec3::new(
                self.rand_range(-0.35, 0.35),
                self.rand_range(-0.35, 0.35),
                self.rand_range(-0.35, 0.35),
            );

            let color = if neon_boost && self.next_f32() > 0.45 {
                if self.next_f32() > 0.5 {
                    [0.0, 1.0, 0.95, 1.0] // Cyber Cyan spark
                } else {
                    [1.0, 0.15, 0.88, 1.0] // Synth Magenta spark
                }
            } else {
                [base_rgb[0], base_rgb[1], base_rgb[2], 1.0]
            };

            let max_life = self.rand_range(0.35, 0.90);
            let size = self.rand_range(0.08, 0.18);
            self.particles.push(Particle {
                pos: center + offset,
                vel: Vec3::new(vx, vy, vz),
                color,
                size,
                life: max_life,
                max_life,
                gravity: 16.0,
            });
        }
    }

    /// Spawns floating cyberpunk speed-trail ribbons behind the player when sprinting.
    pub fn spawn_sprint_trail(&mut self, player_pos: Vec3, time: f32) {
        let hue_phase = (time * 3.5).sin() * 0.5 + 0.5;
        let color = [
            0.05 + hue_phase * 0.95,
            0.95 - hue_phase * 0.70,
            1.0,
            0.85,
        ];
        let offset = Vec3::new(
            self.rand_range(-0.25, 0.25),
            self.rand_range(0.1, 0.5),
            self.rand_range(-0.25, 0.25),
        );
        let vel = Vec3::new(
            self.rand_range(-0.6, 0.6),
            self.rand_range(0.4, 1.4),
            self.rand_range(-0.6, 0.6),
        );
        self.particles.push(Particle {
            pos: player_pos + offset,
            vel,
            color,
            size: 0.12,
            life: 0.45,
            max_life: 0.45,
            gravity: -1.5,
        });
    }

    pub fn update(&mut self, dt: f32) {
        self.particles.retain_mut(|p| {
            p.life -= dt;
            if p.life <= 0.0 {
                return false;
            }
            p.vel.y -= p.gravity * dt;
            p.pos += p.vel * dt;
            true
        });
    }

    /// Builds line-list vertices for all active 3D cross/cube particles + targeted block outline.
    pub fn build_line_vertices(
        &self,
        target_block: Option<IVec3>,
        time: f32,
        rainbow_outline: bool,
    ) -> Vec<LineVertex> {
        let mut out = Vec::with_capacity(self.particles.len() * 6 + 48);

        // 1. Targeted Block Selection Box (Dual-layered neon hologram outline)
        if let Some(bp) = target_block {
            let min = bp.as_vec3() - Vec3::splat(0.006);
            let max = bp.as_vec3() + Vec3::splat(1.006);

            let color = if rainbow_outline {
                let r = (time * 4.0).sin() * 0.5 + 0.5;
                let g = (time * 4.0 + 2.094).sin() * 0.5 + 0.5;
                let b = (time * 4.0 + 4.188).sin() * 0.5 + 0.5;
                [r, g, b, 1.0]
            } else {
                [0.0, 1.0, 0.95, 1.0]
            };

            append_box_wireframe(&mut out, min, max, color);

            // Pulsing inner cyber bracket box
            let pulse = ((time * 6.0).sin() * 0.5 + 0.5) * 0.04;
            append_box_wireframe(
                &mut out,
                bp.as_vec3() + Vec3::splat(pulse),
                bp.as_vec3() + Vec3::splat(1.0 - pulse),
                [1.0, 0.15, 0.85, 0.85],
            );
        }

        // 2. 3D Particle Sparks (3-axis glowing star/jack geometry per particle)
        for p in &self.particles {
            let alpha = (p.life / p.max_life).clamp(0.0, 1.0);
            let s = p.size * (0.4 + 0.6 * alpha);
            let c = [p.color[0], p.color[1], p.color[2], p.color[3] * alpha];

            // X, Y, Z axes + velocity streak
            let streak = p.vel * 0.028;
            out.extend_from_slice(&[
                LineVertex {
                    pos: (p.pos - Vec3::X * s).to_array(),
                    color: c,
                },
                LineVertex {
                    pos: (p.pos + Vec3::X * s + streak).to_array(),
                    color: c,
                },
                LineVertex {
                    pos: (p.pos - Vec3::Y * s).to_array(),
                    color: c,
                },
                LineVertex {
                    pos: (p.pos + Vec3::Y * s + streak).to_array(),
                    color: c,
                },
                LineVertex {
                    pos: (p.pos - Vec3::Z * s).to_array(),
                    color: c,
                },
                LineVertex {
                    pos: (p.pos + Vec3::Z * s + streak).to_array(),
                    color: c,
                },
            ]);
        }

        out
    }
}

fn append_box_wireframe(out: &mut Vec<LineVertex>, min: Vec3, max: Vec3, color: [f32; 4]) {
    let corners = [
        Vec3::new(min.x, min.y, min.z),
        Vec3::new(max.x, min.y, min.z),
        Vec3::new(max.x, min.y, max.z),
        Vec3::new(min.x, min.y, max.z),
        Vec3::new(min.x, max.y, min.z),
        Vec3::new(max.x, max.y, min.z),
        Vec3::new(max.x, max.y, max.z),
        Vec3::new(min.x, max.y, max.z),
    ];
    let edges = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    for (a, b) in edges {
        out.push(LineVertex {
            pos: corners[a].to_array(),
            color,
        });
        out.push(LineVertex {
            pos: corners[b].to_array(),
            color,
        });
    }
}

