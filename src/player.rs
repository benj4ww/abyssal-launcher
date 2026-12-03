/// Player Controller, AABB Voxel Physics, Sprint-Jump Dynamics, OptiFine Zoom, & Screen Shake.

use glam::{IVec3, Mat4, Vec3};
use crate::world::World;

#[derive(Default, Clone, Copy)]
pub struct InputState {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub descend: bool,
    pub sprint: bool,
    pub zoom_c: bool,
}

pub struct Player {
    pub position: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub on_ground: bool,
    pub fly_mode: bool,
    pub base_fov_deg: f32,
    pub current_fov_deg: f32,
    pub screen_shake: f32,
    pub swing_timer: f32,
    pub selected_hotbar: usize,
    pub input: InputState,
    pub distance_traveled: f32,
}

impl Player {
    pub fn new() -> Self {
        Self {
            position: Vec3::new(0.5, 29.0, 9.5),
            velocity: Vec3::ZERO,
            yaw: -90.0_f32.to_radians(),
            pitch: -10.0_f32.to_radians(),
            prev_yaw: -90.0_f32.to_radians(),
            prev_pitch: -10.0_f32.to_radians(),
            on_ground: false,
            fly_mode: false,
            base_fov_deg: 100.0,
            current_fov_deg: 100.0,
            screen_shake: 0.0,
            swing_timer: 0.0,
            selected_hotbar: 4, // Default to Cyber Neon Cyan
            input: InputState::default(),
            distance_traveled: 0.0,
        }
    }

    pub fn eye_position(&self, time: f32) -> Vec3 {
        let mut eye = self.position + Vec3::new(0.0, 1.62, 0.0);
        if self.screen_shake > 0.001 {
            let sx = (time * 67.0).sin() * self.screen_shake * 0.14;
            let sy = (time * 83.0).cos() * self.screen_shake * 0.14;
            let sz = (time * 53.0).sin() * self.screen_shake * 0.10;
            eye += Vec3::new(sx, sy, sz);
        }
        eye
    }

    pub fn look_dir(&self) -> Vec3 {
        let (sin_p, cos_p) = self.pitch.sin_cos();
        let (sin_y, cos_y) = self.yaw.sin_cos();
        Vec3::new(cos_y * cos_p, sin_p, sin_y * cos_p).normalize()
    }

    pub fn trigger_hit_feedback(&mut self, shake_intensity: f32) {
        self.screen_shake = (self.screen_shake + shake_intensity).min(1.0);
        self.swing_timer = 1.0;
    }

    pub fn update(&mut self, dt: f32, world: &World) {
        let dt = dt.min(0.05);
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;

        self.screen_shake = (self.screen_shake - dt * 4.5).max(0.0);
        self.swing_timer = (self.swing_timer - dt * 5.5).max(0.0);

        let (sin_y, cos_y) = self.yaw.sin_cos();
        let forward_flat = Vec3::new(cos_y, 0.0, sin_y).normalize_or_zero();
        let right_flat = Vec3::new(-sin_y, 0.0, cos_y).normalize_or_zero();

        let mut wish_dir = Vec3::ZERO;
        if self.input.forward {
            wish_dir += forward_flat;
        }
        if self.input.backward {
            wish_dir -= forward_flat;
        }
        if self.input.right {
            wish_dir += right_flat;
        }
        if self.input.left {
            wish_dir -= right_flat;
        }
        if wish_dir.length_squared() > 0.0 {
            wish_dir = wish_dir.normalize();
        }

        let is_sprinting = self.input.sprint && self.input.forward;

        // Dynamic FOV interpolation (OptiFine 'C' Zoom + PvP Sprint Speed FOV boost)
        let target_fov = if self.input.zoom_c {
            26.0
        } else if is_sprinting {
            (self.base_fov_deg + 16.0).min(135.0)
        } else {
            self.base_fov_deg
        };
        self.current_fov_deg += (target_fov - self.current_fov_deg) * (1.0 - (-dt * 16.0).exp());

        if self.fly_mode {
            let fly_speed = if is_sprinting { 26.0 } else { 13.0 };
            let mut v = wish_dir * fly_speed;
            if self.input.jump {
                v.y += fly_speed * 0.75;
            }
            if self.input.descend {
                v.y -= fly_speed * 0.75;
            }
            self.velocity = self.velocity.lerp(v, (dt * 14.0).min(1.0));
            self.position += self.velocity * dt;
            self.on_ground = false;
        } else {
            let move_speed = if is_sprinting { 8.4 } else { 5.4 };
            let accel = if self.on_ground { 18.0 } else { 7.5 };

            let target_vx = wish_dir.x * move_speed;
            let target_vz = wish_dir.z * move_speed;

            self.velocity.x += (target_vx - self.velocity.x) * (dt * accel).min(1.0);
            self.velocity.z += (target_vz - self.velocity.z) * (dt * accel).min(1.0);

            // Gravity & Jump
            self.velocity.y -= 28.5 * dt;
            if self.input.jump && self.on_ground {
                self.velocity.y = 9.4;
                self.on_ground = false;
            }

            self.move_and_collide(dt, world);
        }

        let horiz_speed = Vec3::new(self.velocity.x, 0.0, self.velocity.z).length();
        self.distance_traveled += horiz_speed * dt;
    }

    fn move_and_collide(&mut self, dt: f32, world: &World) {
        let half_w = 0.30;
        let height = 1.80;

        // X Axis
        self.position.x += self.velocity.x * dt;
        if Self::check_aabb_collision(self.position, half_w, height, world) {
            self.position.x -= self.velocity.x * dt;
            self.velocity.x = 0.0;
        }

        // Z Axis
        self.position.z += self.velocity.z * dt;
        if Self::check_aabb_collision(self.position, half_w, height, world) {
            self.position.z -= self.velocity.z * dt;
            self.velocity.z = 0.0;
        }

        // Y Axis
        self.position.y += self.velocity.y * dt;
        if Self::check_aabb_collision(self.position, half_w, height, world) {
            if self.velocity.y < 0.0 {
                self.on_ground = true;
            }
            self.position.y -= self.velocity.y * dt;
            self.velocity.y = 0.0;
        } else {
            self.on_ground = false;
        }

        // Respawn safety net if fallen into the void
        if self.position.y < -30.0 {
            self.position = Vec3::new(0.5, 36.0, 0.5);
            self.velocity = Vec3::ZERO;
        }
    }

    pub fn check_aabb_collision(pos: Vec3, half_w: f32, height: f32, world: &World) -> bool {
        let min_x = (pos.x - half_w).floor() as i32;
        let max_x = (pos.x + half_w).floor() as i32;
        let min_y = pos.y.floor() as i32;
        let max_y = (pos.y + height - 0.01).floor() as i32;
        let min_z = (pos.z - half_w).floor() as i32;
        let max_z = (pos.z + half_w).floor() as i32;

        for y in min_y..=max_y {
            for z in min_z..=max_z {
                for x in min_x..=max_x {
                    if world.get_block(IVec3::new(x, y, z)).is_solid() {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn intersects_block(&self, block_pos: IVec3) -> bool {
        let half_w = 0.30;
        let height = 1.80;
        let p_min = Vec3::new(self.position.x - half_w, self.position.y, self.position.z - half_w);
        let p_max = Vec3::new(
            self.position.x + half_w,
            self.position.y + height,
            self.position.z + half_w,
        );
        let b_min = block_pos.as_vec3();
        let b_max = b_min + Vec3::ONE;

        p_min.x < b_max.x
            && p_max.x > b_min.x
            && p_min.y < b_max.y
            && p_max.y > b_min.y
            && p_min.z < b_max.z
            && p_max.z > b_min.z
    }

    pub fn build_view_proj(&self, aspect: f32, time: f32) -> (Mat4, Mat4, Mat4) {
        let eye = self.eye_position(time);
        let dir = self.look_dir();
        let view = Mat4::look_to_rh(eye, dir, Vec3::Y);
        let proj = Mat4::perspective_rh(self.current_fov_deg.to_radians(), aspect.max(0.1), 0.08, 600.0);
        (view, proj, proj * view)
    }
}

