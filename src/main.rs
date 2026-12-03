mod hud;
mod mesher;
mod particles;
mod player;
mod renderer;
mod texture;
mod world;

use std::sync::Arc;
use std::time::Instant;

use glam::Vec3;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, ElementState, Event, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowBuilder};

use crate::hud::{draw_hud, TelemetryAndPvpState, VisualConfig};
use crate::mesher::PackedVertex;
use crate::particles::ParticleSystem;
use crate::player::Player;
use crate::renderer::Renderer;
use crate::texture::BlockId;
use crate::world::World;

fn set_cursor_lock(window: &Window, locked: bool) {
    if locked {
        let _ = window
            .set_cursor_grab(CursorGrabMode::Confined)
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Locked));
        window.set_cursor_visible(false);
    } else {
        let _ = window.set_cursor_grab(CursorGrabMode::None);
        window.set_cursor_visible(true);
    }
}

fn refresh_mesh_telemetry(renderer: &Renderer, telemetry: &mut TelemetryAndPvpState) {
    let mut verts = 0usize;
    let mut indices = 0usize;
    let mut raw_faces = 0u64;
    let mut quads = 0u64;

    for m in renderer.chunk_meshes.values() {
        verts += m.vertex_count;
        indices += m.index_count as usize;
        raw_faces += m.raw_faces as u64;
        quads += m.greedy_quads as u64;
    }

    telemetry.total_chunks_loaded = renderer.chunk_meshes.len();
    telemetry.total_vertices = verts;
    telemetry.total_indices = indices;
    telemetry.raw_faces_total = raw_faces;
    telemetry.greedy_quads_total = quads;
    telemetry.vram_bytes =
        verts * std::mem::size_of::<PackedVertex>() + indices * std::mem::size_of::<u32>();
}

fn main() {
    env_logger::init();

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    let window = Arc::new(
        WindowBuilder::new()
            .with_title("ABYSSAL-MC // Rust WGPU Greedy Voxel Engine [Cyberpunk & Tryhard PvP]")
            .with_inner_size(PhysicalSize::new(1440, 860))
            .build(&event_loop)
            .expect("Failed to create window"),
    );

    let mut renderer = pollster::block_on(Renderer::new(window.clone()));
    let mut world = World::new(4);
    let mut player = Player::new();
    let mut particles = ParticleSystem::new();
    let mut vis_cfg = VisualConfig::default();
    let mut telemetry = TelemetryAndPvpState::new();

    // Initial parallel greedy meshing pass
    let initial_meshes = world.mesh_dirty_chunks();
    renderer.upload_chunk_meshes(initial_meshes);
    refresh_mesh_telemetry(&renderer, &mut telemetry);

    let egui_ctx = egui::Context::default();
    let mut egui_state = egui_winit::State::new(
        egui_ctx.clone(),
        egui::ViewportId::ROOT,
        &window,
        Some(window.scale_factor() as f32),
        None,
    );

    let mut cursor_locked = true;
    set_cursor_lock(&window, true);

    let start_instant = Instant::now();
    let mut last_frame = Instant::now();
    let mut trail_accum = 0.0f32;

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Poll);

            match event {
                Event::WindowEvent {
                    ref event,
                    window_id,
                } if window_id == window.id() => {
                    // When cursor is unlocked, let egui consume UI events first
                    let egui_consumed = if !cursor_locked {
                        egui_state.on_window_event(&window, event).consumed
                    } else {
                        false
                    };

                    match event {
                        WindowEvent::CloseRequested => elwt.exit(),

                        WindowEvent::Resized(physical_size) => {
                            renderer.resize(*physical_size);
                        }

                        WindowEvent::KeyboardInput { event: key_ev, .. } => {
                            let pressed = key_ev.state == ElementState::Pressed;
                            if let PhysicalKey::Code(code) = key_ev.physical_key {
                                match code {
                                    KeyCode::KeyW => player.input.forward = pressed,
                                    KeyCode::KeyS => player.input.backward = pressed,
                                    KeyCode::KeyA => player.input.left = pressed,
                                    KeyCode::KeyD => player.input.right = pressed,
                                    KeyCode::Space => player.input.jump = pressed,
                                    KeyCode::ShiftLeft | KeyCode::ShiftRight => {
                                        player.input.descend = pressed;
                                    }
                                    KeyCode::ControlLeft | KeyCode::ControlRight => {
                                        if pressed {
                                            player.input.sprint = true;
                                        }
                                    }
                                    KeyCode::KeyC => player.input.zoom_c = pressed,

                                    // Hotbar selection 1..9
                                    KeyCode::Digit1 if pressed => player.selected_hotbar = 0,
                                    KeyCode::Digit2 if pressed => player.selected_hotbar = 1,
                                    KeyCode::Digit3 if pressed => player.selected_hotbar = 2,
                                    KeyCode::Digit4 if pressed => player.selected_hotbar = 3,
                                    KeyCode::Digit5 if pressed => player.selected_hotbar = 4,
                                    KeyCode::Digit6 if pressed => player.selected_hotbar = 5,
                                    KeyCode::Digit7 if pressed => player.selected_hotbar = 6,
                                    KeyCode::Digit8 if pressed => player.selected_hotbar = 7,
                                    KeyCode::Digit9 if pressed => player.selected_hotbar = 8,

                                    // LARP & Hacker Toggles
                                    KeyCode::Tab | KeyCode::Escape if pressed => {
                                        cursor_locked = !cursor_locked;
                                        vis_cfg.show_control_deck = !cursor_locked;
                                        set_cursor_lock(&window, cursor_locked);
                                    }
                                    KeyCode::KeyF if pressed => {
                                        player.fly_mode = !player.fly_mode;
                                    }
                                    KeyCode::KeyX if pressed => {
                                        vis_cfg.wireframe_grid = if vis_cfg.wireframe_grid > 0.1 {
                                            0.0
                                        } else {
                                            0.75
                                        };
                                    }
                                    KeyCode::KeyG if pressed => {
                                        vis_cfg.fullbright = !vis_cfg.fullbright;
                                    }
                                    KeyCode::KeyN if pressed => {
                                        vis_cfg.night_vision = !vis_cfg.night_vision;
                                    }
                                    KeyCode::F3 if pressed => {
                                        vis_cfg.show_hacker_telemetry =
                                            !vis_cfg.show_hacker_telemetry;
                                    }
                                    _ => {}
                                }
                            }
                        }

                        WindowEvent::MouseWheel { delta, .. } if !egui_consumed => {
                            let scroll = match delta {
                                MouseScrollDelta::LineDelta(_, y) => *y,
                                MouseScrollDelta::PixelDelta(pos) => pos.y as f32,
                            };
                            if scroll > 0.0 {
                                player.selected_hotbar =
                                    (player.selected_hotbar + 8) % BlockId::HOTBAR_BLOCKS.len();
                            } else if scroll < 0.0 {
                                player.selected_hotbar =
                                    (player.selected_hotbar + 1) % BlockId::HOTBAR_BLOCKS.len();
                            }
                        }

                        WindowEvent::MouseInput { state, button, .. } if !egui_consumed => {
                            let pressed = *state == ElementState::Pressed;

                            if !cursor_locked && pressed {
                                cursor_locked = true;
                                vis_cfg.show_control_deck = false;
                                set_cursor_lock(&window, true);
                                return;
                            }

                            let time_now = start_instant.elapsed().as_secs_f32();
                            let eye = player.eye_position(time_now);
                            let look = player.look_dir();
                            let hit = world.raycast(eye, look, 6.5);

                            match button {
                                MouseButton::Left => {
                                    telemetry.lmb_held = pressed;
                                    if pressed {
                                        let reach = hit.as_ref().map(|h| h.distance);
                                        telemetry.register_lmb(reach);
                                        player.trigger_hit_feedback(0.28);

                                        if let Some(h) = hit {
                                            let center = h.block_pos.as_vec3() + Vec3::splat(0.5);
                                            particles.spawn_block_burst(
                                                center,
                                                h.block.particle_color(),
                                                34,
                                                true,
                                            );
                                            if world.set_block(h.block_pos, BlockId::Air) {
                                                let updated = world.mesh_dirty_chunks();
                                                renderer.upload_chunk_meshes(updated);
                                                refresh_mesh_telemetry(&renderer, &mut telemetry);
                                            }
                                        }
                                    }
                                }
                                MouseButton::Right => {
                                    telemetry.rmb_held = pressed;
                                    if pressed {
                                        let reach = hit.as_ref().map(|h| h.distance);
                                        telemetry.register_rmb(reach);
                                        player.trigger_hit_feedback(0.14);

                                        if let Some(h) = hit {
                                            if !player.intersects_block(h.prev_pos) {
                                                let place_block =
                                                    BlockId::HOTBAR_BLOCKS[player.selected_hotbar];
                                                let center =
                                                    h.prev_pos.as_vec3() + Vec3::splat(0.5);
                                                particles.spawn_block_burst(
                                                    center,
                                                    place_block.particle_color(),
                                                    18,
                                                    place_block.is_emissive(),
                                                );
                                                if world.set_block(h.prev_pos, place_block) {
                                                    let updated = world.mesh_dirty_chunks();
                                                    renderer.upload_chunk_meshes(updated);
                                                    refresh_mesh_telemetry(
                                                        &renderer,
                                                        &mut telemetry,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                                MouseButton::Middle if pressed => {
                                    // Pick block into current slot if available in hotbar
                                    if let Some(h) = hit {
                                        if let Some(idx) = BlockId::HOTBAR_BLOCKS
                                            .iter()
                                            .position(|&b| b == h.block)
                                        {
                                            player.selected_hotbar = idx;
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }

                        WindowEvent::RedrawRequested => {
                            let now = Instant::now();
                            let dt = now.duration_since(last_frame).as_secs_f32();
                            last_frame = now;
                            let elapsed = start_instant.elapsed().as_secs_f32();

                            telemetry.record_frame(dt);
                            player.update(dt, &world);
                            particles.update(dt);

                            // Stop sprinting automatically when forward key released
                            if !player.input.forward {
                                player.input.sprint = false;
                            }

                            // Spawn neon sprint trails
                            let is_sprinting = player.input.sprint && player.input.forward;
                            if is_sprinting && vis_cfg.sprint_trails {
                                trail_accum += dt;
                                if trail_accum >= 0.025 {
                                    trail_accum = 0.0;
                                    particles.spawn_sprint_trail(player.position, elapsed);
                                }
                            }

                            let eye = player.eye_position(elapsed);
                            let look = player.look_dir();
                            let ray_hit = world.raycast(eye, look, 6.5);
                            let target_info = ray_hit.as_ref().map(|h| (h.block_pos, h.block));

                            let line_verts = particles.build_line_vertices(
                                ray_hit.as_ref().map(|h| h.block_pos),
                                elapsed,
                                vis_cfg.rainbow_outline,
                            );

                            let aspect =
                                renderer.config.width as f32 / renderer.config.height.max(1) as f32;
                            let (_, _, view_proj) = player.build_view_proj(aspect, elapsed);

                            let vel_yaw = (player.yaw - player.prev_yaw) / dt.max(0.0005);
                            let vel_pitch = (player.pitch - player.prev_pitch) / dt.max(0.0005);

                            let raw_input = egui_state.take_egui_input(&window);
                            let egui_output = egui_ctx.run(raw_input, |ctx| {
                                draw_hud(
                                    ctx,
                                    elapsed,
                                    &mut player,
                                    &telemetry,
                                    &mut vis_cfg,
                                    target_info,
                                    cursor_locked,
                                );
                            });

                            egui_state.handle_platform_output(
                                &window,
                                egui_output.platform_output.clone(),
                            );

                            match renderer.render_frame(
                                &window,
                                view_proj,
                                eye,
                                look,
                                vel_yaw,
                                vel_pitch,
                                is_sprinting,
                                elapsed,
                                &vis_cfg,
                                &line_verts,
                                &egui_ctx,
                                egui_output,
                            ) {
                                Ok(_) => {}
                                Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                                    renderer.resize(renderer.size);
                                }
                                Err(wgpu::SurfaceError::OutOfMemory) => elwt.exit(),
                                Err(_) => {}
                            }
                        }

                        _ => {}
                    }
                }

                Event::DeviceEvent {
                    event: DeviceEvent::MouseMotion { delta },
                    ..
                } if cursor_locked => {
                    let sens = if player.input.zoom_c { 0.0008 } else { 0.0024 };
                    player.yaw += (delta.0 as f32) * sens;
                    player.pitch = (player.pitch - (delta.1 as f32) * sens)
                        .clamp(-89.2_f32.to_radians(), 89.2_f32.to_radians());
                }

                Event::AboutToWait => {
                    window.request_redraw();
                }

                _ => {}
            }
        })
        .expect("Event loop error");
}

