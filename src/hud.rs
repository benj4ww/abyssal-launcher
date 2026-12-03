/// Cyberpunk Hacker Telemetry & PvP Tryhard E-Sports HUD Overlay (`egui`).
///
/// Features:
/// - Real-time FPS, 1% Low FPS, Frametime Oscilloscope (240-frame rolling buffer), VRAM & Greedy Mesh compression ratio
/// - Chroma RGB Keystrokes Widget (W, A, S, D, LMB + CPS, RMB + CPS, SPACE, SPRINT)
/// - Live CPS (Clicks Per Second) sliding-window tracker + Reach & Combo counter
/// - Dynamic Animated RGB Crosshair with hit-marker expansion
/// - Live Visual FX Control Deck (`Tab` / `F1` to toggle cursor & tweak Bloom, Motion Blur, Chromatic Aberration, Wireframe, etc.)

use std::collections::VecDeque;
use std::time::Instant;

use egui::{Align2, Color32, Context, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use glam::IVec3;

use crate::player::Player;
use crate::texture::BlockId;

pub struct VisualConfig {
    pub wireframe_grid: f32,
    pub bloom_strength: f32,
    pub chromatic_aberration: f32,
    pub motion_blur: f32,
    pub scanlines: f32,
    pub vignette: f32,
    pub fog_density: f32,
    pub fullbright: bool,
    pub night_vision: bool,
    pub rainbow_outline: bool,
    pub sprint_trails: bool,
    pub sun_angle_deg: f32,
    pub show_hacker_telemetry: bool,
    pub show_pvp_hud: bool,
    pub show_control_deck: bool,
}

impl Default for VisualConfig {
    fn default() -> Self {
        Self {
            wireframe_grid: 0.0,
            bloom_strength: 1.15,
            chromatic_aberration: 0.35,
            motion_blur: 0.85,
            scanlines: 0.25,
            vignette: 0.45,
            fog_density: 0.0045,
            fullbright: false,
            night_vision: false,
            rainbow_outline: true,
            sprint_trails: true,
            sun_angle_deg: 52.0,
            show_hacker_telemetry: true,
            show_pvp_hud: true,
            show_control_deck: false,
        }
    }
}

pub struct TelemetryAndPvpState {
    pub frametimes_ms: VecDeque<f32>,
    pub fps_smooth: f32,
    pub fps_1pct_low: f32,
    pub lmb_clicks: VecDeque<Instant>,
    pub rmb_clicks: VecDeque<Instant>,
    pub lmb_held: bool,
    pub rmb_held: bool,
    pub combo_count: u32,
    pub last_hit_time: Option<Instant>,
    pub last_reach_m: f32,
    pub total_chunks_loaded: usize,
    pub total_vertices: usize,
    pub total_indices: usize,
    pub raw_faces_total: u64,
    pub greedy_quads_total: u64,
    pub vram_bytes: usize,
    pub crosshair_expand: f32,
}

impl TelemetryAndPvpState {
    pub fn new() -> Self {
        Self {
            frametimes_ms: VecDeque::with_capacity(240),
            fps_smooth: 0.0,
            fps_1pct_low: 0.0,
            lmb_clicks: VecDeque::new(),
            rmb_clicks: VecDeque::new(),
            lmb_held: false,
            rmb_held: false,
            combo_count: 0,
            last_hit_time: None,
            last_reach_m: 0.0,
            total_chunks_loaded: 0,
            total_vertices: 0,
            total_indices: 0,
            raw_faces_total: 0,
            greedy_quads_total: 0,
            vram_bytes: 0,
            crosshair_expand: 0.0,
        }
    }

    pub fn record_frame(&mut self, dt_sec: f32) {
        let ms = (dt_sec * 1000.0).clamp(0.01, 250.0);
        if self.frametimes_ms.len() >= 240 {
            self.frametimes_ms.pop_front();
        }
        self.frametimes_ms.push_back(ms);

        let inst_fps = 1.0 / dt_sec.max(0.0001);
        self.fps_smooth = if self.fps_smooth == 0.0 {
            inst_fps
        } else {
            self.fps_smooth * 0.92 + inst_fps * 0.08
        };

        // Compute 1% low FPS from highest frametime in rolling window
        let max_ms = self
            .frametimes_ms
            .iter()
            .copied()
            .fold(0.1_f32, f32::max);
        self.fps_1pct_low = 1000.0 / max_ms;

        self.crosshair_expand = (self.crosshair_expand - dt_sec * 18.0).max(0.0);

        // Expire old CPS clicks (> 1.0s)
        let now = Instant::now();
        while let Some(&front) = self.lmb_clicks.front() {
            if now.duration_since(front).as_secs_f32() > 1.0 {
                self.lmb_clicks.pop_front();
            } else {
                break;
            }
        }
        while let Some(&front) = self.rmb_clicks.front() {
            if now.duration_since(front).as_secs_f32() > 1.0 {
                self.rmb_clicks.pop_front();
            } else {
                break;
            }
        }

        // Expire combo after 2.2 seconds
        if let Some(last) = self.last_hit_time {
            if now.duration_since(last).as_secs_f32() > 2.2 {
                self.combo_count = 0;
            }
        }
    }

    pub fn register_lmb(&mut self, reach: Option<f32>) {
        let now = Instant::now();
        self.lmb_clicks.push_back(now);
        self.crosshair_expand = (self.crosshair_expand + 5.5).min(12.0);
        if let Some(r) = reach {
            self.combo_count += 1;
            self.last_hit_time = Some(now);
            self.last_reach_m = r;
        }
    }

    pub fn register_rmb(&mut self, reach: Option<f32>) {
        let now = Instant::now();
        self.rmb_clicks.push_back(now);
        self.crosshair_expand = (self.crosshair_expand + 4.0).min(10.0);
        if let Some(r) = reach {
            self.last_reach_m = r;
        }
    }
}

pub fn chroma_color(time: f32, offset: f32) -> Color32 {
    let t = time * 2.4 + offset;
    let r = ((t.sin() * 0.5 + 0.5) * 255.0) as u8;
    let g = (((t + 2.094).sin() * 0.5 + 0.5) * 255.0) as u8;
    let b = (((t + 4.188).sin() * 0.5 + 0.5) * 255.0) as u8;
    Color32::from_rgb(r, g, b)
}

pub fn draw_hud(
    ctx: &Context,
    time: f32,
    player: &mut Player,
    telemetry: &TelemetryAndPvpState,
    cfg: &mut VisualConfig,
    target_block: Option<(IVec3, BlockId)>,
    cursor_locked: bool,
) {
    // 1. Dynamic Center RGB Crosshair + Hitmarker
    draw_dynamic_crosshair(ctx, time, telemetry, target_block.is_some());

    // 2. Top-Left Cyberpunk Hacker Telemetry & Frametime Oscilloscope
    if cfg.show_hacker_telemetry {
        draw_hacker_telemetry(ctx, time, player, telemetry, cfg, target_block);
    }

    // 3. Bottom-Right Tryhard PvP Keystrokes + CPS + Combo + Speedometer
    if cfg.show_pvp_hud {
        draw_pvp_keystrokes(ctx, time, player, telemetry);
    }

    // 4. Bottom-Center Cyberpunk Hotbar + Keybind Banner
    draw_hotbar(ctx, time, player, cursor_locked);

    // 5. Interactive Cyberpunk Shader & LARP FX Control Deck (when Tab / unlocked or toggled)
    if cfg.show_control_deck || !cursor_locked {
        draw_fx_control_deck(ctx, time, player, cfg);
    }
}

fn draw_dynamic_crosshair(
    ctx: &Context,
    time: f32,
    telemetry: &TelemetryAndPvpState,
    has_target: bool,
) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let screen = ctx.screen_rect();
    let center = screen.center();

    let color = if has_target {
        chroma_color(time, 0.0)
    } else {
        Color32::from_rgba_unmultiplied(0, 255, 240, 220)
    };

    let gap = 4.5 + telemetry.crosshair_expand;
    let len = 8.5;
    let stroke = Stroke::new(2.0, color);
    let outline = Stroke::new(3.6, Color32::from_black_alpha(185));

    for s in [outline, stroke] {
        // Left & Right
        painter.line_segment(
            [Pos2::new(center.x - gap - len, center.y), Pos2::new(center.x - gap, center.y)],
            s,
        );
        painter.line_segment(
            [Pos2::new(center.x + gap, center.y), Pos2::new(center.x + gap + len, center.y)],
            s,
        );
        // Top & Bottom
        painter.line_segment(
            [Pos2::new(center.x, center.y - gap - len), Pos2::new(center.x, center.y - gap)],
            s,
        );
        painter.line_segment(
            [Pos2::new(center.x, center.y + gap), Pos2::new(center.x, center.y + gap + len)],
            s,
        );
    }

    // Center dot
    painter.circle_filled(center, 1.8, Color32::WHITE);

    // Diagonal hitmarker blades when clicking a block
    if telemetry.crosshair_expand > 1.5 && has_target {
        let hm_gap = 4.0;
        let hm_len = 5.5;
        let hm_stroke = Stroke::new(1.8, Color32::from_rgb(255, 40, 210));
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            painter.line_segment(
                [
                    Pos2::new(center.x + dx * hm_gap, center.y + dy * hm_gap),
                    Pos2::new(center.x + dx * (hm_gap + hm_len), center.y + dy * (hm_gap + hm_len)),
                ],
                hm_stroke,
            );
        }
    }
}

fn draw_hacker_telemetry(
    ctx: &Context,
    time: f32,
    player: &Player,
    telemetry: &TelemetryAndPvpState,
    cfg: &VisualConfig,
    target_block: Option<(IVec3, BlockId)>,
) {
    let frame = egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(8, 12, 22, 215))
        .stroke(Stroke::new(1.2, chroma_color(time, 0.5)))
        .rounding(Rounding::same(6.0))
        .inner_margin(egui::Margin::same(10.0));

    egui::Window::new("ABYSSAL_TELEMETRY")
        .title_bar(false)
        .resizable(false)
        .fixed_pos(Pos2::new(12.0, 12.0))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(310.0);

            ui.horizontal(|ui| {
                ui.colored_label(
                    Color32::from_rgb(0, 255, 240),
                    egui::RichText::new("⚡ ABYSSAL-MC // RUST WGPU ENGINE")
                        .font(FontId::monospace(12.5))
                        .strong(),
                );
            });

            ui.separator();

            let avg_ms = if telemetry.fps_smooth > 0.0 {
                1000.0 / telemetry.fps_smooth
            } else {
                0.0
            };

            ui.horizontal(|ui| {
                ui.colored_label(
                    Color32::from_rgb(50, 255, 130),
                    egui::RichText::new(format!("{:.0} FPS", telemetry.fps_smooth))
                        .font(FontId::monospace(20.0))
                        .strong(),
                );
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.colored_label(
                        Color32::from_rgb(180, 220, 255),
                        egui::RichText::new(format!("FRAME: {:.2} ms", avg_ms))
                            .font(FontId::monospace(11.0)),
                    );
                    ui.colored_label(
                        Color32::from_rgb(255, 185, 60),
                        egui::RichText::new(format!("1% LOW: {:.0} FPS", telemetry.fps_1pct_low))
                            .font(FontId::monospace(11.0)),
                    );
                });
            });

            // Real-time Frametime Oscilloscope Graph
            let (rect, _) = ui.allocate_exact_size(Vec2::new(290.0, 46.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, 3.0, Color32::from_rgba_unmultiplied(2, 6, 14, 230));
            painter.rect_stroke(
                rect,
                3.0,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 200, 220, 90)),
            );

            if telemetry.frametimes_ms.len() > 1 {
                let mut pts = Vec::with_capacity(telemetry.frametimes_ms.len());
                let len = telemetry.frametimes_ms.len();
                for (i, &ms) in telemetry.frametimes_ms.iter().enumerate() {
                    let x = rect.left() + (i as f32 / 239.0) * rect.width();
                    let norm = (ms / 20.0).clamp(0.0, 1.0);
                    let y = rect.bottom() - 3.0 - norm * (rect.height() - 6.0);
                    pts.push(Pos2::new(x, y));
                    let _ = len;
                }
                painter.add(egui::Shape::line(
                    pts,
                    Stroke::new(1.5, Color32::from_rgb(0, 255, 220)),
                ));
            }

            // Greedy Meshing & Bitpacked VRAM Metrics
            let reduction = if telemetry.raw_faces_total > 0 {
                100.0
                    * (1.0
                        - (telemetry.greedy_quads_total as f64
                            / telemetry.raw_faces_total as f64))
            } else {
                0.0
            };

            ui.add_space(4.0);
            ui.colored_label(
                Color32::from_rgb(200, 215, 240),
                egui::RichText::new(format!(
                    "CHUNKS: {} | QUADS: {} (-{:.1}% GREEDY)",
                    telemetry.total_chunks_loaded, telemetry.greedy_quads_total, reduction
                ))
                .font(FontId::monospace(10.5)),
            );
            ui.colored_label(
                Color32::from_rgb(0, 230, 255),
                egui::RichText::new(format!(
                    "64-BIT PACKED VRAM: {:.2} MB ({} VERTS)",
                    telemetry.vram_bytes as f64 / (1024.0 * 1024.0),
                    telemetry.total_vertices
                ))
                .font(FontId::monospace(10.5)),
            );

            let p = player.position;
            let spd = glam::Vec2::new(player.velocity.x, player.velocity.z).length();
            ui.colored_label(
                Color32::from_rgb(255, 110, 235),
                egui::RichText::new(format!(
                    "XYZ: {:+.1}, {:+.1}, {:+.1} | SPD: {:.1} m/s",
                    p.x, p.y, p.z, spd
                ))
                .font(FontId::monospace(10.5)),
            );

            if let Some((bp, blk)) = target_block {
                ui.colored_label(
                    Color32::from_rgb(255, 230, 80),
                    egui::RichText::new(format!(
                        "TARGET: {} [{},{},{}]",
                        blk.name(),
                        bp.x,
                        bp.y,
                        bp.z
                    ))
                    .font(FontId::monospace(10.5)),
                );
            }

            ui.add_space(2.0);
            ui.colored_label(
                Color32::from_rgb(135, 160, 190),
                egui::RichText::new(format!(
                    "[TAB] FX Deck | [F] Fly: {} | [X] X-Ray: {:.0}% | [C] Zoom",
                    if player.fly_mode { "ON" } else { "OFF" },
                    cfg.wireframe_grid * 100.0
                ))
                .font(FontId::monospace(10.0)),
            );
        });
}

fn draw_pvp_keystrokes(
    ctx: &Context,
    time: f32,
    player: &Player,
    telemetry: &TelemetryAndPvpState,
) {
    let screen = ctx.screen_rect();
    let base_pos = Pos2::new(screen.right() - 196.0, screen.bottom() - 250.0);

    let frame = egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(6, 8, 16, 160))
        .stroke(Stroke::new(1.0, chroma_color(time, 2.0)))
        .rounding(Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0));

    egui::Window::new("PVP_KEYSTROKES")
        .title_bar(false)
        .resizable(false)
        .fixed_pos(base_pos)
        .frame(frame)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(172.0, 218.0), Sense::hover());
            let painter = ui.painter();

            let draw_key = |r: Rect, label: &str, active: bool, phase: f32| {
                let border_c = chroma_color(time, phase);
                let fill_c = if active {
                    Color32::from_rgba_unmultiplied(border_c.r(), border_c.g(), border_c.b(), 175)
                } else {
                    Color32::from_rgba_unmultiplied(14, 18, 30, 210)
                };
                painter.rect_filled(r, 4.0, fill_c);
                painter.rect_stroke(r, 4.0, Stroke::new(1.4, border_c));
                let text_c = if active {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                };
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::monospace(13.0),
                    text_c,
                );
            };

            let ox = rect.left();
            let oy = rect.top();
            let kw = 54.0;
            let kh = 40.0;
            let gap = 5.0;

            // Row 1: W
            draw_key(
                Rect::from_min_size(Pos2::new(ox + kw + gap, oy), Vec2::new(kw, kh)),
                "W",
                player.input.forward,
                0.0,
            );

            // Row 2: A, S, D
            draw_key(
                Rect::from_min_size(Pos2::new(ox, oy + kh + gap), Vec2::new(kw, kh)),
                "A",
                player.input.left,
                0.4,
            );
            draw_key(
                Rect::from_min_size(Pos2::new(ox + kw + gap, oy + kh + gap), Vec2::new(kw, kh)),
                "S",
                player.input.backward,
                0.8,
            );
            draw_key(
                Rect::from_min_size(
                    Pos2::new(ox + (kw + gap) * 2.0, oy + kh + gap),
                    Vec2::new(kw, kh),
                ),
                "D",
                player.input.right,
                1.2,
            );

            // Row 3: LMB + CPS, RMB + CPS
            let half_w = (kw * 3.0 + gap * 2.0 - gap) * 0.5;
            let y3 = oy + (kh + gap) * 2.0;
            draw_key(
                Rect::from_min_size(Pos2::new(ox, y3), Vec2::new(half_w, 42.0)),
                &format!("LMB\n{} CPS", telemetry.lmb_clicks.len()),
                telemetry.lmb_held,
                1.6,
            );
            draw_key(
                Rect::from_min_size(Pos2::new(ox + half_w + gap, y3), Vec2::new(half_w, 42.0)),
                &format!("RMB\n{} CPS", telemetry.rmb_clicks.len()),
                telemetry.rmb_held,
                2.0,
            );

            // Row 4: SPACEBAR
            let full_w = kw * 3.0 + gap * 2.0;
            let y4 = y3 + 42.0 + gap;
            draw_key(
                Rect::from_min_size(Pos2::new(ox, y4), Vec2::new(full_w, 26.0)),
                "━━━ SPACE ━━━",
                player.input.jump,
                2.4,
            );

            // Row 5: PvP Combo + Reach + Sprint Badge
            let y5 = y4 + 26.0 + gap;
            let combo_str = if telemetry.combo_count > 0 {
                format!(
                    "COMBO: {}x | {:.2}m",
                    telemetry.combo_count, telemetry.last_reach_m
                )
            } else if player.input.sprint {
                "⚡ SPRINT: [ACTIVE]".to_string()
            } else {
                format!("FOV: {:.0}° | TRYHARD", player.current_fov_deg)
            };
            draw_key(
                Rect::from_min_size(Pos2::new(ox, y5), Vec2::new(full_w, 28.0)),
                &combo_str,
                telemetry.combo_count > 1 || player.input.sprint,
                2.8,
            );
        });
}

fn draw_hotbar(ctx: &Context, time: f32, player: &Player, cursor_locked: bool) {
    let screen = ctx.screen_rect();
    let bar_w = 430.0;
    let pos = Pos2::new(screen.center().x - bar_w * 0.5, screen.bottom() - 68.0);

    let frame = egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(8, 12, 22, 220))
        .stroke(Stroke::new(1.5, chroma_color(time, 1.0)))
        .rounding(Rounding::same(6.0))
        .inner_margin(egui::Margin::same(6.0));

    egui::Window::new("HOTBAR")
        .title_bar(false)
        .resizable(false)
        .fixed_pos(pos)
        .frame(frame)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                let selected_block = BlockId::HOTBAR_BLOCKS[player.selected_hotbar];
                let status_hint = if cursor_locked {
                    format!("ACTIVE SLOT [{}]: {}", player.selected_hotbar + 1, selected_block.name())
                } else {
                    "CURSOR UNLOCKED — CLICK VIEWPORT OR PRESS [TAB] TO RESUME".to_string()
                };
                ui.colored_label(
                    Color32::from_rgb(0, 255, 240),
                    egui::RichText::new(status_hint)
                        .font(FontId::monospace(11.0))
                        .strong(),
                );

                ui.horizontal(|ui| {
                    for (idx, &blk) in BlockId::HOTBAR_BLOCKS.iter().enumerate() {
                        let is_sel = idx == player.selected_hotbar;
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::new(40.0, 32.0), Sense::hover());
                        let p = ui.painter();

                        let c = blk.particle_color();
                        let block_rgb = Color32::from_rgb(
                            (c[0] * 235.0) as u8,
                            (c[1] * 235.0) as u8,
                            (c[2] * 235.0) as u8,
                        );

                        p.rect_filled(
                            r,
                            4.0,
                            if is_sel {
                                Color32::from_rgba_unmultiplied(0, 255, 240, 65)
                            } else {
                                Color32::from_rgba_unmultiplied(18, 22, 36, 200)
                            },
                        );

                        // Inner color swatch representing the block
                        let swatch = r.shrink(6.0);
                        p.rect_filled(swatch, 2.5, block_rgb);

                        let border = if is_sel {
                            Stroke::new(2.2, chroma_color(time, idx as f32 * 0.4))
                        } else {
                            Stroke::new(1.0, Color32::from_gray(75))
                        };
                        p.rect_stroke(r, 4.0, border);

                        p.text(
                            r.left_top() + Vec2::new(4.0, 2.0),
                            Align2::LEFT_TOP,
                            format!("{}", idx + 1),
                            FontId::monospace(10.0),
                            Color32::WHITE,
                        );
                    }
                });
            });
        });
}

fn draw_fx_control_deck(
    ctx: &Context,
    time: f32,
    player: &mut Player,
    cfg: &mut VisualConfig,
) {
    let frame = egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(10, 14, 26, 240))
        .stroke(Stroke::new(1.6, chroma_color(time, 0.0)))
        .rounding(Rounding::same(8.0))
        .inner_margin(egui::Margin::same(14.0));

    egui::Window::new("⚡ ABYSSAL SHADER & LARP CONTROL DECK")
        .resizable(false)
        .default_pos(Pos2::new(340.0, 24.0))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(340.0);
            ui.colored_label(
                Color32::from_rgb(0, 255, 240),
                egui::RichText::new("CYBERPUNK SHADERS & POST-PROCESSING")
                    .font(FontId::monospace(12.0))
                    .strong(),
            );
            ui.add(egui::Slider::new(&mut cfg.bloom_strength, 0.0..=2.5).text("Neon Bloom"));
            ui.add(
                egui::Slider::new(&mut cfg.chromatic_aberration, 0.0..=1.5)
                    .text("Chromatic Aberration"),
            );
            ui.add(egui::Slider::new(&mut cfg.motion_blur, 0.0..=2.0).text("PvP Motion Blur"));
            ui.add(egui::Slider::new(&mut cfg.wireframe_grid, 0.0..=1.0).text("X-Ray Voxel Grid [X]"));
            ui.add(egui::Slider::new(&mut cfg.scanlines, 0.0..=1.0).text("CRT Scanlines"));
            ui.add(egui::Slider::new(&mut cfg.vignette, 0.0..=1.0).text("Speed Vignette"));
            ui.add(egui::Slider::new(&mut cfg.fog_density, 0.0..=0.015).text("Cyber Fog Density"));
            ui.add(egui::Slider::new(&mut cfg.sun_angle_deg, 5.0..=175.0).text("Sun Elevation °"));

            ui.separator();
            ui.colored_label(
                Color32::from_rgb(255, 80, 220),
                egui::RichText::new("TRYHARD PVP & HACKER MODS")
                    .font(FontId::monospace(12.0))
                    .strong(),
            );
            ui.add(egui::Slider::new(&mut player.base_fov_deg, 70.0..=120.0).text("Base Quake/PvP FOV"));
            ui.checkbox(&mut player.fly_mode, "Freecam / Cyber Fly Mode [F]");
            ui.checkbox(&mut cfg.fullbright, "Fullbright Gamma 1000% [G]");
            ui.checkbox(&mut cfg.night_vision, "Matrix Thermal Night Vision [N]");
            ui.checkbox(&mut cfg.rainbow_outline, "Chroma RGB Block Outline");
            ui.checkbox(&mut cfg.sprint_trails, "Neon Sprint Particle Trails");
            ui.checkbox(&mut cfg.show_hacker_telemetry, "Show Hacker Telemetry HUD [F3]");
            ui.checkbox(&mut cfg.show_pvp_hud, "Show Tryhard Keystrokes & CPS");

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Preset: CYBERPUNK OVERDRIVE").clicked() {
                    cfg.bloom_strength = 1.85;
                    cfg.chromatic_aberration = 0.75;
                    cfg.wireframe_grid = 0.65;
                    cfg.scanlines = 0.55;
                    cfg.night_vision = false;
                }
                if ui.button("Preset: E-SPORTS SWEAT").clicked() {
                    cfg.bloom_strength = 0.85;
                    cfg.chromatic_aberration = 0.15;
                    cfg.wireframe_grid = 0.0;
                    cfg.scanlines = 0.0;
                    cfg.fullbright = true;
                    player.base_fov_deg = 108.0;
                }
            });
        });
}

