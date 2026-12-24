mod config;
mod discord_rpc;
mod gdrive;
mod launch;
mod modpack;
mod modrinth;
mod net;
mod updater;

use config::*;
use discord_rpc::{DiscordRpc, RpcState};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, RichText, Rounding, Shape, Stroke, Vec2};
use net::Reporter;
use std::{
    f32::consts::PI,
    path::PathBuf,
    sync::mpsc::{channel, Receiver, Sender},
    time::Instant,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavPage {
    Home,
    Clusters,
    Browser,
    Cloud,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClusterTab {
    General,
    InstalledMods,
    Worlds,
    Screenshots,
    Console,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Play,
    Mods,
    Console,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UiTheme {
    Monochrome,
    Purple,
    IceBlue,
    BitcoinGold,
    Crimson,
}

impl UiTheme {
    const ALL: [UiTheme; 5] = [
        UiTheme::Monochrome,
        UiTheme::Purple,
        UiTheme::IceBlue,
        UiTheme::BitcoinGold,
        UiTheme::Crimson,
    ];

    fn label(self) -> &'static str {
        match self {
            UiTheme::Monochrome => "Monochrome",
            UiTheme::Purple => "Purple",
            UiTheme::IceBlue => "Ice Blue",
            UiTheme::BitcoinGold => "Bitcoin Gold",
            UiTheme::Crimson => "Crimson",
        }
    }

    fn accent(self) -> Color32 {
        match self {
            UiTheme::Monochrome => Color32::from_rgb(238, 240, 244),
            UiTheme::Purple => Color32::from_rgb(184, 107, 255),
            UiTheme::IceBlue => Color32::from_rgb(86, 204, 242),
            UiTheme::BitcoinGold => Color32::from_rgb(247, 147, 26),
            UiTheme::Crimson => Color32::from_rgb(255, 77, 109),
        }
    }
}

const BG_DARK: Color32 = Color32::from_rgb(11, 12, 16);
const SIDEBAR_BG: Color32 = Color32::from_rgba_premultiplied(15, 16, 21, 240);
const SURFACE_BG: Color32 = Color32::from_rgba_premultiplied(18, 20, 26, 228);
const CARD_BG: Color32 = Color32::from_rgba_premultiplied(24, 26, 34, 232);
const CARD_HOVER: Color32 = Color32::from_rgba_premultiplied(31, 34, 44, 240);
const BORDER_SUBTLE: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 18);
const BORDER_BRIGHT: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 52);
const TEXT_PRI: Color32 = Color32::from_rgb(242, 244, 248);
const TEXT_SEC: Color32 = Color32::from_rgb(138, 145, 158);
const TEXT_DIM: Color32 = Color32::from_rgb(86, 92, 104);

fn draw_star_emblem(painter: &egui::Painter, center: Pos2, radius: f32, thickness: f32, color: Color32, rot: f32) {
    for tri in 0..2 {
        let base = if tri == 0 { -PI / 2.0 } else { PI / 2.0 } + rot;
        let mut pts = [Pos2::ZERO; 3];
        for k in 0..3 {
            let a = base + (k as f32) * (2.0 * PI / 3.0);
            pts[k] = Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius);
        }
        for k in 0..3 {
            painter.line_segment([pts[k], pts[(k + 1) % 3]], Stroke::new(thickness, color));
        }
    }
}

fn fmt_downloads(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.0}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn pill_badge(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32, border: Color32) {
    egui::Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(8.0, 2.5))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(fg));
        });
}

fn toggle_card(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    subtitle: &str,
    val: &mut bool,
    enabled: bool,
    accent: Color32,
) -> bool {
    let desired = Vec2::new(width, 62.0);
    let (rect, resp) = ui.allocate_exact_size(
        desired,
        if enabled { egui::Sense::click() } else { egui::Sense::hover() },
    );
    let hovered = enabled && resp.hovered();
    let active_on = enabled && *val;

    let bg = if !enabled {
        Color32::from_rgba_unmultiplied(16, 17, 22, 160)
    } else if hovered {
        CARD_HOVER
    } else {
        CARD_BG
    };
    let border = if active_on {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if hovered { 150 } else { 85 })
    } else if hovered {
        BORDER_BRIGHT
    } else {
        BORDER_SUBTLE
    };

    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(8.0), bg);
    p.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, border));

    let text_clip = egui::Rect::from_min_max(rect.min, Pos2::new((rect.right() - 56.0).max(rect.left() + 14.0), rect.bottom()));
    let tp = p.with_clip_rect(text_clip);
    let title_col = if !enabled { TEXT_DIM } else { TEXT_PRI };
    let sub_col = if !enabled { TEXT_DIM } else { TEXT_SEC };
    tp.text(
        Pos2::new(rect.left() + 14.0, rect.top() + 20.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.5),
        title_col,
    );
    tp.text(
        Pos2::new(rect.left() + 14.0, rect.top() + 41.0),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(11.0),
        sub_col,
    );

    // Custom pill switch on right
    let sw_rect = egui::Rect::from_center_size(
        Pos2::new(rect.right() - 28.0, rect.center().y),
        Vec2::new(34.0, 18.0),
    );
    let track_col = if active_on {
        accent
    } else {
        Color32::from_rgb(42, 46, 56)
    };
    p.rect_filled(sw_rect, Rounding::same(9.0), track_col);
    let knob_x = if active_on {
        sw_rect.right() - 9.0
    } else {
        sw_rect.left() + 9.0
    };
    let knob_col = if active_on { BG_DARK } else { Color32::from_rgb(175, 180, 190) };
    p.circle_filled(Pos2::new(knob_x, sw_rect.center().y), 6.0, knob_col);

    if enabled && resp.clicked() {
        *val = !*val;
        return true;
    }
    false
}

struct App {
    root: PathBuf,
    instances: Vec<Instance>,
    sel: Option<usize>,
    settings: Settings,
    versions: Vec<String>,
    versions_status: String,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    log: Vec<String>,
    progress: f32,
    busy: bool,
    game_running: bool,
    form: Instance,
    show_form: bool,
    start: Instant,
    tab: Tab,
    mod_query: String,
    mod_kind: modrinth::Kind,
    hits: Vec<modrinth::Hit>,
    searching: bool,
    status: String,
    theme: UiTheme,
    splash_open: bool,
    splash_fade_start: Option<f32>,
    rpc: DiscordRpc,
    show_export_modal: bool,
    export_code_buf: String,
    show_import_modal: bool,
    import_code_buf: String,
    import_error: String,
    editing: bool,
    show_drive_modal: bool,
    drive_cfg: gdrive::DriveConfig,
    drive_status: String,
    drive_rx: Option<Receiver<Result<String, String>>>,
    show_settings_modal: bool,
    modpack_rx: Option<Receiver<Result<(Instance, String), String>>>,
    show_modpacks_modal: bool,
    mp_query: String,
    mp_hits: Vec<modrinth::Hit>,
    mp_rx: Option<Receiver<Result<Vec<modrinth::Hit>, String>>>,
    nav: NavPage,
    cluster_tab: ClusterTab,
    browser_kind: modrinth::Kind,
    browser_loader: ModLoader,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut v = egui::Visuals::dark();
        v.window_rounding = Rounding::same(10.0);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SEC);
        v.widgets.inactive.bg_fill = Color32::from_rgb(24, 26, 34);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRI);
        v.widgets.inactive.rounding = Rounding::same(6.0);
        v.widgets.hovered.bg_fill = Color32::from_rgb(34, 38, 48);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_BRIGHT);
        v.widgets.hovered.rounding = Rounding::same(6.0);
        v.widgets.active.bg_fill = Color32::from_rgb(46, 51, 64);
        v.widgets.active.rounding = Rounding::same(6.0);
        v.selection.bg_fill = Color32::from_rgb(65, 70, 84);
        v.panel_fill = Color32::TRANSPARENT;
        cc.egui_ctx.set_visuals(v);

        let root = root_dir();
        let (tx, rx) = channel();
        let tx2 = tx.clone();
        std::thread::spawn(move || match launch::list_release_versions() {
            Ok(v) => {
                let _ = tx2.send(Msg::Versions(v));
            }
            Err(e) => {
                let _ = tx2.send(Msg::VersionsErr(e.to_string()));
            }
        });
        let instances = Instance::load_all(&root);
        App {
            settings: Settings::load(&root),
            sel: if instances.is_empty() { None } else { Some(0) },
            show_form: instances.is_empty(),
            instances,
            root: root.clone(),
            versions: vec![],
            versions_status: "Cargando versiones...".into(),
            tx,
            rx,
            log: vec!["Abyssal Launcher listo.".into()],
            progress: 0.0,
            busy: false,
            game_running: false,
            form: Instance {
                name: "Abyssal 1.21.1".into(),
                mc_version: "1.21.1".into(),
                fabric: true,
                mod_loader: Some(ModLoader::Fabric),
                larp_client: true,
                perf_mods: true,
                auto_fps_cfg: true,
                shaders: false,
                ram_mb: 3072,
                preset: Preset::HorizonTurbo,
                win_width: 1280,
                win_height: 720,
                fullscreen: false,
                extra_jvm_args: String::new(),
                auto_server: String::new(),
                java_path_override: String::new(),
            },
            start: Instant::now(),
            tab: Tab::Play,
            mod_query: String::new(),
            mod_kind: modrinth::Kind::Mod,
            hits: vec![],
            searching: false,
            status: "Listo para jugar".into(),
            theme: UiTheme::IceBlue,
            splash_open: true,
            splash_fade_start: None,
            rpc: {
                updater::spawn_check();
                DiscordRpc::start()
            },
            show_export_modal: false,
            export_code_buf: String::new(),
            show_import_modal: false,
            import_code_buf: String::new(),
            import_error: String::new(),
            editing: false,
            show_drive_modal: false,
            drive_cfg: gdrive::DriveConfig::load(&root),
            drive_status: String::new(),
            drive_rx: None,
            show_settings_modal: false,
            modpack_rx: None,
            show_modpacks_modal: false,
            mp_query: String::new(),
            mp_hits: vec![],
            mp_rx: None,
            nav: NavPage::Home,
            cluster_tab: ClusterTab::General,
            browser_kind: modrinth::Kind::Modpack,
            browser_loader: ModLoader::Fabric,
        }
    }

    fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Log(s) => {
                    self.status = s.clone();
                    self.log.push(s);
                    if self.log.len() > 4000 {
                        self.log.drain(0..1000);
                    }
                }
                Msg::Progress(p) => self.progress = p,
                Msg::Versions(v) => {
                    self.versions_status = format!("{} releases", v.len());
                    self.versions = v;
                }
                Msg::VersionsErr(e) => self.versions_status = format!("Sin conexion: {e}"),
                Msg::Search(r) => {
                    self.searching = false;
                    match r {
                        Ok(h) => {
                            self.status = format!("{} resultados en Modrinth", h.len());
                            self.hits = h;
                        }
                        Err(e) => self.status = format!("Error de busqueda: {e}"),
                    }
                }
                Msg::Finished(r) => {
                    self.busy = false;
                    match r {
                        Ok(()) => {
                            self.game_running = true;
                            if let Some(inst) = self.sel.and_then(|i| self.instances.get(i)) {
                                self.rpc.set_state(RpcState::Playing {
                                    instance: inst.name.clone(),
                                    version: inst.mc_version.clone(),
                                });
                            }
                        }
                        Err(e) => {
                            self.status = format!("Error: {e}");
                            self.log.push(format!("[ERROR] {e}"));
                        }
                    }
                }
                Msg::GameExited(c) => {
                    self.game_running = false;
                    self.rpc.set_state(RpcState::Idle);
                    self.status = format!("Juego cerrado (codigo {c})");
                    self.log.push(format!("Minecraft cerrado (codigo {c})"));
                }
            }
        }
    }

    fn paint_waves_background(&self, ctx: &egui::Context, draw_waves: bool) {
        let t = self.start.elapsed().as_secs_f32();
        let rect = ctx.screen_rect();
        let p = ctx.layer_painter(egui::LayerId::background());

        p.rect_filled(rect, 0.0, BG_DARK);
        if !draw_waves {
            return;
        }

        let w = rect.width();
        let h = rect.height();

        // Abyssal aurora / nebula glow orbs
        let orbs = [
            (0.18 + (t * 0.17).sin() * 0.05, 0.22 + (t * 0.13).cos() * 0.05, 220.0, Color32::from_rgba_unmultiplied(0, 200, 255, 16)),
            (0.82 + (t * 0.14).cos() * 0.05, 0.72 + (t * 0.19).sin() * 0.05, 260.0, Color32::from_rgba_unmultiplied(138, 43, 226, 16)),
            (0.50 + (t * 0.11).sin() * 0.08, 0.48 + (t * 0.15).cos() * 0.06, 200.0, Color32::from_rgba_unmultiplied(0, 245, 212, 10)),
        ];
        for (fx, fy, r, col) in orbs {
            let center = Pos2::new(rect.left() + w * fx, rect.top() + h * fy);
            for ring in 1..=4 {
                let rr = r * (ring as f32 / 4.0);
                let a = (col.a() as f32 * (1.0 - (ring as f32 - 1.0) / 4.0)) as u8;
                p.circle_filled(center, rr, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a));
            }
        }

        // Subtle abyssal horizon grid
        let grid_col = Color32::from_rgba_unmultiplied(120, 160, 220, 8);
        let spacing = 48.0;
        let mut gx = rect.left() + (t * 6.0) % spacing;
        while gx < rect.right() {
            p.line_segment([Pos2::new(gx, rect.top()), Pos2::new(gx, rect.bottom())], Stroke::new(1.0, grid_col));
            gx += spacing;
        }
        let mut gy = rect.top() + (t * 4.0) % spacing;
        while gy < rect.bottom() {
            p.line_segment([Pos2::new(rect.left(), gy), Pos2::new(rect.right(), gy)], Stroke::new(1.0, grid_col));
            gy += spacing;
        }

        let bands = 6;
        let steps = 24;

        for side in 0..2 {
            for b in 0..bands {
                let depth = (bands - b) as f32 / bands as f32;
                let g = (18 + b * 4) as u8;
                let fill = Color32::from_rgba_unmultiplied(g, g + 4, g + 14, (28 + b * 7) as u8);
                let rim = if b % 2 == 0 {
                    Color32::from_rgba_unmultiplied(0, 210, 255, (14 + b * 3) as u8)
                } else {
                    Color32::from_rgba_unmultiplied(160, 100, 255, (12 + b * 3) as u8)
                };

                let mut poly = Vec::with_capacity(steps + 3);
                let mut line = Vec::with_capacity(steps + 1);

                for i in 0..=steps {
                    let fy = i as f32 / steps as f32;
                    let y = rect.top() + fy * h;
                    let wave = (fy * 4.4 + t * 0.40 + b as f32 * 0.65 + side as f32 * 2.1).sin() * 24.0
                        + (fy * 2.1 - t * 0.28 + b as f32).cos() * 12.0;
                    let edge_x = (w * 0.24) * depth + wave;
                    let px = if side == 0 {
                        rect.left() + edge_x.max(4.0)
                    } else {
                        rect.right() - edge_x.max(4.0)
                    };
                    let pt = Pos2::new(px, y);
                    poly.push(pt);
                    line.push(pt);
                }

                if side == 0 {
                    poly.push(Pos2::new(rect.left(), rect.bottom()));
                    poly.push(Pos2::new(rect.left(), rect.top()));
                } else {
                    poly.push(Pos2::new(rect.right(), rect.bottom()));
                    poly.push(Pos2::new(rect.right(), rect.top()));
                }

                p.add(Shape::convex_polygon(poly, fill, Stroke::NONE));
                p.add(Shape::line(line, Stroke::new(1.0_f32, rim)));
            }
        }

        for i in 0..12 {
            let seed = i as f32 * 13.7;
            let right = i % 2 == 1;
            let x = if right {
                rect.right() - w * (0.04 + (i % 4) as f32 * 0.045)
            } else {
                rect.left() + w * (0.04 + (i % 4) as f32 * 0.045)
            };
            let y = rect.top() + ((seed * 37.0 + t * (7.0 + (i % 3) as f32 * 3.0)) % (h + 40.0)) - 20.0;
            let a = (18.0 + 14.0 * (t * 1.4 + seed).sin()) as u8;
            draw_star_emblem(
                &p,
                Pos2::new(x, y),
                6.0 + (i % 3) as f32 * 2.0,
                1.1,
                Color32::from_rgba_unmultiplied(235, 238, 245, a),
                t * 0.25 + seed,
            );
        }
    }

    fn paint_splash(&mut self, ctx: &egui::Context) {
        let t = self.start.elapsed().as_secs_f32();
        self.paint_waves_background(ctx, false);

        let mut alpha = 1.0_f32;
        if let Some(fs) = self.splash_fade_start {
            let p = (t - fs) / 0.22;
            if p >= 1.0 {
                self.splash_open = false;
                return;
            }
            alpha = 1.0 - p;
        }

        let rect = ctx.screen_rect();
        let center = rect.center();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("splash")));

        let glow = Color32::from_rgba_unmultiplied(255, 255, 255, (18.0 * alpha) as u8);
        let star = Color32::from_rgba_unmultiplied(242, 244, 248, (240.0 * alpha) as u8);
        let sub_a = ((120.0 + 80.0 * (t * 2.4).sin()) * alpha) as u8;

        draw_star_emblem(&p, center - Vec2::new(0.0, 26.0), 34.0, 7.0, glow, 0.0);
        draw_star_emblem(&p, center - Vec2::new(0.0, 26.0), 32.0, 2.8, star, 0.0);

        p.text(
            center + Vec2::new(0.0, 28.0),
            Align2::CENTER_CENTER,
            "Abyssal Client",
            FontId::proportional(24.0),
            star,
        );
        p.text(
            center + Vec2::new(0.0, 56.0),
            Align2::CENTER_CENTER,
            "Press to enter",
            FontId::proportional(13.5),
            Color32::from_rgba_unmultiplied(165, 172, 185, sub_a),
        );

        let clicked = ctx.input(|i| i.pointer.any_pressed() || !i.keys_down.is_empty());
        if clicked && self.splash_fade_start.is_none() {
            self.splash_fade_start = Some(t);
        }
    }

    fn launch(&mut self, idx: usize) {
        if self.busy {
            return;
        }
        let inst = self.instances[idx].clone();
        let _ = inst.save(&self.root);

        let mut name = self.settings.username.trim().to_string();
        if name.is_empty() {
            name = "Player".into();
        }
        self.settings.username = name.clone();
        self.settings.save(&self.root);

        self.busy = true;
        self.progress = 0.0;
        self.status = format!("Preparando {}...", inst.name);
        self.log.push(format!("=== Iniciando '{}' ===", inst.name));
        let root = self.root.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let rep = Reporter(tx.clone());
            let la = launch::LaunchAccount::offline(&name);
            let r = launch::install_and_launch(&root, &inst, &la, &rep).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Finished(r));
        });
    }

    fn primary_button(&self, ui: &mut egui::Ui, text: &str, enabled: bool, width: f32) -> egui::Response {
        let accent = self.theme.accent();
        let b = egui::Button::new(RichText::new(text).strong().size(14.5).color(BG_DARK))
            .fill(if enabled { accent } else { Color32::from_rgb(65, 68, 76) })
            .min_size(Vec2::new(width, 40.0))
            .rounding(Rounding::same(8.0));
        ui.add_enabled(enabled, b)
    }

    fn ui_form(&mut self, ui: &mut egui::Ui) {
        let accent = self.theme.accent();
        ui.label(RichText::new("Crear nueva instancia").size(24.0).strong().color(TEXT_PRI));
        ui.label(RichText::new("Configura tu perfil con Fabric, Abyssal Client y optimizacion Horizon Turbo.").color(TEXT_SEC));
        ui.add_space(16.0);

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::none()
                .fill(CARD_BG)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(16.0))
                .show(ui, |ui| {
                    ui.columns(2, |cols| {
                        cols[0].label(RichText::new("NOMBRE DEL PERFIL").size(10.5).color(TEXT_SEC));
                        cols[0].add_space(4.0);
                        cols[0].add(egui::TextEdit::singleline(&mut self.form.name).desired_width(cols[0].available_width() - 12.0));

                        cols[1].label(RichText::new("VERSION DE MINECRAFT").size(10.5).color(TEXT_SEC));
                        cols[1].add_space(4.0);
                        cols[1].horizontal(|ui| {
                            egui::ComboBox::from_id_source("ver")
                                .selected_text(self.form.mc_version.clone())
                                .height(300.0)
                                .show_ui(ui, |ui| {
                                    for v in &self.versions {
                                        ui.selectable_value(&mut self.form.mc_version, v.clone(), v);
                                    }
                                });
                            ui.label(RichText::new(&self.versions_status).small().color(TEXT_SEC));
                        });
                    });
                });

            ui.add_space(12.0);
            let is_121 = self.form.mc_version == "1.21.1" || self.form.mc_version == "1.21";
            let card_w = (ui.available_width() - 10.0) * 0.5;

            ui.horizontal(|ui| {
                toggle_card(
                    ui,
                    card_w,
                    "Fabric Loader",
                    "Necesario para mods de rendimiento y cliente",
                    &mut self.form.fabric,
                    true,
                    accent,
                );
                ui.add_space(8.0);
                toggle_card(
                    ui,
                    card_w,
                    "Abyssal Client (1.21 / 1.21.1)",
                    "Menus oscuros, HUD, Bitcoin FX, ClickGUI",
                    &mut self.form.larp_client,
                    self.form.fabric && is_121,
                    accent,
                );
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                toggle_card(
                    ui,
                    card_w,
                    "Pack World-Record FPS",
                    "Sodium, Lithium, BadOptimizations, ScalableLux",
                    &mut self.form.perf_mods,
                    self.form.fabric,
                    accent,
                );
                ui.add_space(8.0);
                toggle_card(
                    ui,
                    card_w,
                    "Auto-Tuner FPS Maximo",
                    "VSync OFF, mipmap 0, sin AO/nubes, configs GPU",
                    &mut self.form.auto_fps_cfg,
                    true,
                    accent,
                );
            });
            ui.add_space(8.0);
            if !self.form.fabric || !self.form.perf_mods {
                self.form.shaders = false;
            }
            toggle_card(
                ui,
                ui.available_width(),
                "Shaders (Iris + Complementary Reimagined)",
                "Solo recomendado si tienes GPU dedicada (no Intel HD integrada)",
                &mut self.form.shaders,
                self.form.fabric && self.form.perf_mods,
                accent,
            );

            ui.add_space(12.0);
            egui::Frame::none()
                .fill(CARD_BG)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(16.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("MEMORIA RAM").size(11.0).color(TEXT_SEC));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(format!("{} MB ({:.1} GB)", self.form.ram_mb, self.form.ram_mb as f32 / 1024.0)).strong().color(accent));
                        });
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        for mb in [2048u32, 3072, 4096, 6144, 8192] {
                            let active = self.form.ram_mb == mb;
                            let r = ui.add(
                                egui::Button::new(
                                    RichText::new(format!("{} GB", mb as f32 / 1024.0))
                                        .size(12.0)
                                        .color(if active { BG_DARK } else { TEXT_PRI }),
                                )
                                .fill(if active { accent } else { Color32::from_rgb(30, 33, 42) })
                                .min_size(Vec2::new(62.0, 28.0))
                                .rounding(Rounding::same(6.0)),
                            );
                            if r.clicked() {
                                self.form.ram_mb = mb;
                            }
                        }
                        ui.add(egui::Slider::new(&mut self.form.ram_mb, 1024..=16384).step_by(512.0).show_value(false));
                    });
                    ui.add_space(8.0);
                    egui::ComboBox::from_label("Perfil JVM")
                        .selected_text(self.form.preset.label())
                        .show_ui(ui, |ui| {
                            for p in Preset::ALL {
                                ui.selectable_value(&mut self.form.preset, p, p.label());
                            }
                        });
                });

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                let valid = !self.form.name.trim().is_empty()
                    && !self.form.name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']);
                if self.primary_button(ui, "Crear instancia", valid, 190.0).clicked() {
                    let mut i = self.form.clone();
                    i.name = i.name.trim().to_string();
                    if let Err(e) = i.save(&self.root) {
                        self.log.push(format!("[ERROR] {e}"));
                    } else {
                        self.instances = Instance::load_all(&self.root);
                        self.sel = self.instances.iter().position(|x| x.name == i.name);
                        self.show_form = false;
                    }
                }
                if !self.instances.is_empty() && ui.add_sized([110.0, 40.0], egui::Button::new("Cancelar")).clicked() {
                    self.show_form = false;
                }
            });
        });
    }

    fn ui_mods(&mut self, ui: &mut egui::Ui, inst: &Instance) {
        let loader = if inst.fabric { Some("fabric") } else { None };
        let accent = self.theme.accent();
        let mut do_search = false;

        ui.horizontal(|ui| {
            for k in modrinth::Kind::ALL {
                let active = self.mod_kind == k;
                let r = ui.add(
                    egui::Button::new(
                        RichText::new(k.label())
                            .size(12.5)
                            .strong()
                            .color(if active { BG_DARK } else { TEXT_PRI }),
                    )
                    .fill(if active { accent } else { CARD_BG })
                    .min_size(Vec2::new(88.0, 30.0))
                    .rounding(Rounding::same(6.0)),
                );
                if r.clicked() {
                    self.mod_kind = k;
                    do_search = true;
                }
            }
            ui.add_space(6.0);
            let r = ui.add_sized(
                [ui.available_width() - 96.0, 30.0],
                egui::TextEdit::singleline(&mut self.mod_query).hint_text("Buscar en Modrinth (vacio = mas populares)"),
            );
            if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                || ui.add_enabled(!self.searching, egui::Button::new("Buscar").min_size(Vec2::new(84.0, 30.0))).clicked()
            {
                do_search = true;
            }
        });

        if do_search {
            self.searching = true;
            let (q, k, mc, ld, tx) = (
                self.mod_query.clone(),
                self.mod_kind,
                inst.mc_version.clone(),
                loader.map(String::from),
                self.tx.clone(),
            );
            std::thread::spawn(move || {
                let r = modrinth::search(&q, k, &mc, ld.as_deref()).map_err(|e| format!("{e:#}"));
                let _ = tx.send(Msg::Search(r));
            });
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "Filtrando para Minecraft {} · {}",
                    inst.mc_version,
                    if inst.fabric { "Fabric" } else { "Vanilla" }
                ))
                .small()
                .color(TEXT_SEC),
            );
            if self.searching {
                ui.spinner();
            } else {
                ui.label(RichText::new(format!("·  {}", self.status)).small().color(TEXT_SEC));
            }
        });
        ui.add_space(8.0);

        let mut to_install: Option<String> = None;
        let mut to_delete: Option<PathBuf> = None;
        let folder = inst.game_dir(&self.root).join(self.mod_kind.folder());

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for h in &self.hits {
                egui::Frame::none()
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&h.title).strong().size(14.5).color(TEXT_PRI));
                                    pill_badge(
                                        ui,
                                        &format!("{} dl", fmt_downloads(h.downloads)),
                                        TEXT_SEC,
                                        Color32::from_rgb(30, 33, 42),
                                        BORDER_SUBTLE,
                                    );
                                });
                                ui.label(RichText::new(format!("por {}", h.author)).small().color(TEXT_DIM));
                                ui.add(egui::Label::new(RichText::new(&h.description).color(TEXT_SEC).small()).wrap(true));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let btn = egui::Button::new(RichText::new("Instalar").strong().color(BG_DARK))
                                    .fill(accent)
                                    .min_size(Vec2::new(82.0, 30.0))
                                    .rounding(Rounding::same(6.0));
                                if ui.add(btn).clicked() {
                                    to_install = Some(h.slug.clone());
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }

            ui.add_space(8.0);
            ui.collapsing(format!("Archivos instalados en {}/", self.mod_kind.folder()), |ui| {
                if let Ok(rd) = std::fs::read_dir(&folder) {
                    for e in rd.flatten() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(e.file_name().to_string_lossy().to_string()).small().color(TEXT_PRI));
                            if ui.small_button("Eliminar").clicked() {
                                to_delete = Some(e.path());
                            }
                        });
                    }
                }
            });
        });

        if let Some(p) = to_delete {
            let _ = std::fs::remove_file(p);
        }
        if let Some(slug) = to_install {
            let (k, mc, ld, tx, gd) = (
                self.mod_kind,
                inst.mc_version.clone(),
                loader.map(String::from),
                self.tx.clone(),
                inst.game_dir(&self.root),
            );
            self.status = format!("Instalando {slug}...");
            std::thread::spawn(move || {
                let rep = Reporter(tx);
                let mut visited = std::collections::HashSet::new();
                match modrinth::install(&slug, k, &mc, ld.as_deref(), &gd, &mut visited, &rep) {
                    Ok(f) => rep.log(format!("Instalado: {f}")),
                    Err(e) => rep.log(format!("[ERROR] {slug}: {e:#}")),
                }
            });
        }
    }

    fn ui_console(&self, ui: &mut egui::Ui) {
        egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(9, 10, 14, 240))
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .rounding(Rounding::same(8.0))
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for l in &self.log {
                            let c = if l.contains("ERROR") || l.contains("Exception") {
                                Color32::from_rgb(235, 110, 115)
                            } else if l.contains("WARN") {
                                Color32::from_rgb(225, 190, 110)
                            } else {
                                Color32::from_rgb(195, 200, 210)
                            };
                            ui.label(RichText::new(l).font(FontId::monospace(11.5)).color(c));
                        }
                    });
            });
    }

    fn ui_detail(&mut self, ui: &mut egui::Ui, idx: usize) {
        let accent = self.theme.accent();
        let inst = self.instances[idx].clone();
        let mods_count = std::fs::read_dir(inst.game_dir(&self.root).join("mods"))
            .map(|r| r.flatten().count())
            .unwrap_or(0);

        // Hero Banner Card
        egui::Frame::none()
            .fill(CARD_BG)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .rounding(Rounding::same(10.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&inst.name).size(26.0).strong().color(TEXT_PRI));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            pill_badge(ui, &format!("MC {}", inst.mc_version), accent, Color32::from_rgb(30, 33, 42), BORDER_BRIGHT);
                            pill_badge(
                                ui,
                                if inst.fabric { "FABRIC" } else { "VANILLA" },
                                TEXT_PRI,
                                Color32::from_rgb(30, 33, 42),
                                BORDER_SUBTLE,
                            );
                            if inst.fabric && inst.larp_client {
                                pill_badge(ui, "ABYSSAL 1.0", accent, Color32::from_rgb(30, 33, 42), BORDER_SUBTLE);
                            }
                            pill_badge(
                                ui,
                                &format!("{} MB · {} MODS", inst.ram_mb, mods_count),
                                TEXT_SEC,
                                Color32::from_rgb(24, 26, 33),
                                BORDER_SUBTLE,
                            );
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = if self.game_running {
                            "En ejecucion"
                        } else if self.busy {
                            "Preparando..."
                        } else {
                            "Jugar ahora"
                        };
                        if self.primary_button(ui, label, !self.busy && !self.game_running, 160.0).clicked() {
                            self.launch(idx);
                        }
                    });
                });

                if self.busy {
                    ui.add_space(10.0);
                    ui.add(egui::ProgressBar::new(self.progress).fill(accent).show_percentage());
                }
            });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            for (tb, name) in [(Tab::Play, "Configuracion"), (Tab::Mods, "Modrinth"), (Tab::Console, "Consola")] {
                let active = self.tab == tb;
                let resp = ui.add(
                    egui::Button::new(
                        RichText::new(name)
                            .strong()
                            .size(13.5)
                            .color(if active { TEXT_PRI } else { TEXT_SEC }),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE),
                );
                if active {
                    let r = resp.rect;
                    ui.painter().line_segment(
                        [Pos2::new(r.left() + 4.0, r.bottom()), Pos2::new(r.right() - 4.0, r.bottom())],
                        Stroke::new(2.0_f32, accent),
                    );
                }
                if resp.clicked() {
                    self.tab = tb;
                }
                ui.add_space(10.0);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Eliminar").clicked() && !self.busy {
                    let _ = std::fs::remove_dir_all(inst.dir(&self.root));
                    self.instances = Instance::load_all(&self.root);
                    self.sel = if self.instances.is_empty() { None } else { Some(0) };
                    self.show_form = self.instances.is_empty();
                    return;
                }
                if ui.small_button("Abrir carpeta").clicked() {
                    let _ = std::process::Command::new("explorer").arg(inst.game_dir(&self.root)).spawn();
                }
            });
        });
        ui.separator();
        ui.add_space(6.0);

        if self.instances.get(idx).is_none() {
            return;
        }

        match self.tab {
            Tab::Mods => self.ui_mods(ui, &inst),
            Tab::Console => self.ui_console(ui),
            Tab::Play => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let mut changed = false;
                    let is_121 = self.instances[idx].mc_version == "1.21.1" || self.instances[idx].mc_version == "1.21";
                    let is_fabric = self.instances[idx].fabric;
                    let card_w = (ui.available_width() - 10.0) * 0.5;

                    ui.horizontal(|ui| {
                        changed |= toggle_card(
                            ui,
                            card_w,
                            "Abyssal Client",
                            "Menus oscuros, HUD, Bitcoin/Larp FX, ClickGUI",
                            &mut self.instances[idx].larp_client,
                            is_fabric && is_121,
                            accent,
                        );
                        ui.add_space(8.0);
                        changed |= toggle_card(
                            ui,
                            card_w,
                            "Pack World-Record FPS",
                            "Sodium, Lithium, BadOptimizations, ScalableLux",
                            &mut self.instances[idx].perf_mods,
                            is_fabric,
                            accent,
                        );
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        changed |= toggle_card(
                            ui,
                            card_w,
                            "Auto-Tuner FPS Maximo",
                            "VSync OFF, mipmap 0, sin AO/nubes, configs GPU",
                            &mut self.instances[idx].auto_fps_cfg,
                            true,
                            accent,
                        );
                        ui.add_space(8.0);
                        let perf_on = self.instances[idx].perf_mods;
                        changed |= toggle_card(
                            ui,
                            card_w,
                            "Shaders (Iris + Complementary)",
                            "Activar solo en PC con GPU dedicada",
                            &mut self.instances[idx].shaders,
                            is_fabric && perf_on,
                            accent,
                        );
                    });

                    ui.add_space(10.0);
                    egui::Frame::none()
                        .fill(CARD_BG)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(egui::Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("MEMORIA RAM").size(11.0).color(TEXT_SEC));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!("{} MB ({:.1} GB)", self.instances[idx].ram_mb, self.instances[idx].ram_mb as f32 / 1024.0))
                                            .strong()
                                            .color(accent),
                                    );
                                });
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                for mb in [2048u32, 3072, 4096, 6144, 8192] {
                                    let active = self.instances[idx].ram_mb == mb;
                                    let r = ui.add(
                                        egui::Button::new(
                                            RichText::new(format!("{} GB", mb as f32 / 1024.0))
                                                .size(12.0)
                                                .color(if active { BG_DARK } else { TEXT_PRI }),
                                        )
                                        .fill(if active { accent } else { Color32::from_rgb(30, 33, 42) })
                                        .min_size(Vec2::new(62.0, 28.0))
                                        .rounding(Rounding::same(6.0)),
                                    );
                                    if r.clicked() {
                                        self.instances[idx].ram_mb = mb;
                                        changed = true;
                                    }
                                }
                                changed |= ui
                                    .add(egui::Slider::new(&mut self.instances[idx].ram_mb, 1024..=16384).step_by(512.0).show_value(false))
                                    .changed();
                            });

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Perfil JVM:").color(TEXT_SEC));
                                egui::ComboBox::from_id_source("jvm_preset")
                                    .selected_text(self.instances[idx].preset.label())
                                    .width(260.0)
                                    .show_ui(ui, |ui| {
                                        for p in Preset::ALL {
                                            changed |= ui
                                                .selectable_value(&mut self.instances[idx].preset, p, p.label())
                                                .changed();
                                        }
                                    });
                            });
                        });

                    ui.add_space(10.0);
                    egui::Frame::none()
                        .fill(CARD_BG)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(egui::Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new("PERSONALIZACIÓN AVANZADA").size(11.0).color(TEXT_SEC));
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Mod Loader:").color(TEXT_SEC));
                                let cur_loader = self.instances[idx].loader();
                                egui::ComboBox::from_id_source("mod_loader_sel")
                                    .selected_text(cur_loader.label())
                                    .width(150.0)
                                    .show_ui(ui, |ui| {
                                        for l in ModLoader::ALL {
                                            if ui.selectable_label(cur_loader == l, l.label()).clicked() {
                                                self.instances[idx].set_loader(l);
                                                changed = true;
                                            }
                                        }
                                    });
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Ventana:").color(TEXT_SEC));
                                changed |= ui.add(egui::DragValue::new(&mut self.instances[idx].win_width).clamp_range(640..=3840).speed(10)).changed();
                                ui.label("×");
                                changed |= ui.add(egui::DragValue::new(&mut self.instances[idx].win_height).clamp_range(480..=2160).speed(10)).changed();
                                changed |= ui.checkbox(&mut self.instances[idx].fullscreen, "Pantalla completa").changed();
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Auto-conectar servidor:").color(TEXT_SEC));
                                changed |= ui
                                    .add(egui::TextEdit::singleline(&mut self.instances[idx].auto_server).hint_text("ej: play.tuserver.com").desired_width(240.0))
                                    .changed();
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Args JVM extra:").color(TEXT_SEC));
                                changed |= ui
                                    .add(egui::TextEdit::singleline(&mut self.instances[idx].extra_jvm_args).hint_text("-XX:+UnlockExperimentalVMOptions ...").desired_width(300.0))
                                    .changed();
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Java personalizado:").color(TEXT_SEC));
                                changed |= ui
                                    .add(egui::TextEdit::singleline(&mut self.instances[idx].java_path_override).hint_text("(vacío = automático)").desired_width(280.0))
                                    .changed();
                            });
                        });

                    if changed {
                        let _ = self.instances[idx].save(&self.root);
                    }

                    ui.add_space(10.0);
                    egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(14, 15, 20, 200))
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("●").color(accent));
                                ui.label(RichText::new(&self.status).small().color(TEXT_SEC));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new("Right Shift: ClickGUI  |  C: Zoom+").small().color(TEXT_DIM));
                                });
                            });
                        });
                });
            }
        }
    }
}

fn draw_grass_icon(p: &egui::Painter, rect: egui::Rect) {
    let dirt = Color32::from_rgb(107, 76, 53);
    let dirt_dark = Color32::from_rgb(86, 60, 42);
    let grass = Color32::from_rgb(142, 206, 92);
    let grass_dark = Color32::from_rgb(118, 179, 72);
    let r = (rect.width() * 0.14).clamp(4.0, 10.0);
    p.rect_filled(rect, Rounding::same(r), dirt);
    let top_h = rect.height() * 0.40;
    let top_rect = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_h));
    p.rect_filled(top_rect, Rounding { nw: r, ne: r, sw: 0.0, se: 0.0 }, grass);
    // Pixelated grass overhangs like Prism Launcher icon
    let step = rect.width() / 6.0;
    let drops = [0.16_f32, 0.06, 0.22, 0.10, 0.20, 0.08];
    for (i, d) in drops.iter().enumerate() {
        let x0 = rect.left() + i as f32 * step;
        let dr = egui::Rect::from_min_size(
            Pos2::new(x0, rect.top() + top_h - 1.0),
            Vec2::new(step + 0.5, rect.height() * d),
        );
        p.rect_filled(dr, Rounding::ZERO, if i % 2 == 0 { grass } else { grass_dark });
    }
    // Subtle dirt speckle
    let sp1 = egui::Rect::from_min_size(
        Pos2::new(rect.left() + rect.width() * 0.22, rect.top() + rect.height() * 0.68),
        Vec2::new(step * 0.9, step * 0.9),
    );
    let sp2 = egui::Rect::from_min_size(
        Pos2::new(rect.left() + rect.width() * 0.62, rect.top() + rect.height() * 0.74),
        Vec2::new(step * 0.85, step * 0.85),
    );
    p.rect_filled(sp1, Rounding::ZERO, dirt_dark);
    p.rect_filled(sp2, Rounding::ZERO, dirt_dark);
}

impl App {
    fn create_oneclient_preset(&mut self, name: &str, ram_mb: u32, perf: bool, client: bool, shaders: bool) {
        let mut final_name = name.to_string();
        let mut n = 2;
        while self.instances.iter().any(|i| i.name.eq_ignore_ascii_case(&final_name)) {
            final_name = format!("{name} {n}");
            n += 1;
        }
        let inst = Instance {
            name: final_name.clone(),
            mc_version: "1.21.1".to_string(),
            fabric: true,
            mod_loader: Some(ModLoader::Fabric),
            larp_client: client,
            perf_mods: perf,
            auto_fps_cfg: true,
            shaders,
            ram_mb,
            preset: Preset::HorizonTurbo,
            win_width: 1280,
            win_height: 720,
            fullscreen: false,
            extra_jvm_args: String::new(),
            auto_server: String::new(),
            java_path_override: String::new(),
        };
        let _ = inst.save(&self.root);
        self.instances.push(inst);
        self.sel = Some(self.instances.len() - 1);
        self.status = format!("Cluster '{final_name}' creado (Fabric 1.21.1)");
    }

    fn trigger_drive_upload(&mut self, inst: &Instance) {
        if !self.drive_cfg.is_linked() {
            self.nav = NavPage::Cloud;
            return;
        }
        let root = self.root.clone();
        let name = inst.name.clone();
        let game_dir = self.root.join("instances").join(&inst.name).join(".minecraft");
        let (tx, rx) = channel();
        self.drive_rx = Some(rx);
        self.drive_status = format!("Comprimiendo y subiendo mundos de '{name}'...");
        self.status = self.drive_status.clone();
        std::thread::spawn(move || {
            let r = gdrive::upload_worlds(&root, &name, &game_dir).map_err(|e| format!("{e:#}"));
            let _ = tx.send(r);
        });
    }

    fn count_mods(&self, inst: &Instance) -> (usize, usize) {
        let dir = inst.game_dir(&self.root).join("mods");
        let mut enabled = 0;
        let mut disabled = 0;
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if n.ends_with(".jar") {
                    enabled += 1;
                } else if n.ends_with(".jar.disabled") {
                    disabled += 1;
                }
            }
        }
        (enabled, disabled)
    }

    fn ui_one_home(&mut self, ui: &mut egui::Ui, accent: Color32) {
        let glass = Color32::from_rgba_unmultiplied(18, 22, 32, 220);
        let stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22));
        let poly_blue = accent;

        // Hero Banner (OneLauncher signature featured cluster banner)
        egui::Frame::none()
            .fill(glass)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(poly_blue.r(), poly_blue.g(), poly_blue.b(), 80)))
            .rounding(Rounding::same(14.0))
            .inner_margin(egui::Margin::same(22.0))
            .show(ui, |ui| {
                if let Some(idx) = self.sel {
                    if let Some(inst) = self.instances.get(idx).cloned() {
                        let (en_mods, _) = self.count_mods(&inst);
                        ui.horizontal(|ui| {
                            let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(74.0), egui::Sense::hover());
                            draw_grass_icon(ui.painter(), icon_r);
                            ui.add_space(14.0);
                            ui.vertical(|ui| {
                                ui.label(RichText::new("CLUSTER ACTIVO").size(10.5).strong().color(poly_blue));
                                ui.label(RichText::new(&inst.name).size(24.0).strong().color(TEXT_PRI));
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Minecraft {}  ·  {}  ·  {} mods  ·  {:.1} GB RAM",
                                        inst.mc_version,
                                        if inst.fabric { "Fabric" } else { "Vanilla" },
                                        en_mods,
                                        inst.ram_mb as f32 / 1024.0
                                    ))
                                    .size(12.5)
                                    .color(TEXT_SEC),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let play_lbl = if self.game_running {
                                    "En ejecución..."
                                } else if self.busy {
                                    "Preparando..."
                                } else {
                                    "▶  JUGAR"
                                };
                                let play_btn = egui::Button::new(
                                    RichText::new(play_lbl).size(15.0).strong().color(Color32::from_rgb(10, 14, 20)),
                                )
                                .fill(poly_blue)
                                .rounding(Rounding::same(10.0))
                                .min_size(Vec2::new(148.0, 44.0));
                                if ui.add_enabled(!self.busy && !self.game_running, play_btn).clicked() {
                                    self.launch(idx);
                                }
                                ui.add_space(8.0);
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("⚙ Configurar").size(13.0))
                                            .rounding(Rounding::same(10.0))
                                            .min_size(Vec2::new(112.0, 44.0)),
                                    )
                                    .clicked()
                                {
                                    self.editing = true;
                                    self.cluster_tab = ClusterTab::General;
                                }
                            });
                        });
                    }
                } else {
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Bienvenido a Abyssal Launcher").size(22.0).strong().color(TEXT_PRI));
                        ui.add_space(6.0);
                        ui.label(RichText::new("Crea tu primer cluster o elige un preset de OneClient abajo.").color(TEXT_SEC));
                    });
                }
            });

        ui.add_space(18.0);
        ui.label(RichText::new("PRESETS ONECLIENT EN 1 CLIC (FABRIC 1.21.1)").size(11.0).strong().color(TEXT_DIM));
        ui.add_space(8.0);

        ui.columns(3, |cols| {
            let presets = [
                ("⚡ Ultra FPS", "Sodium + Lithium + FerriteCore + Abyssal HUD", 3072u32, true, true, false),
                ("⚔ PvP Competitive", "Crosshair custom, HitFX, Zoom+, 0 bloat", 4096u32, true, true, false),
                ("🌲 Survival + Shaders", "Iris + Complementary + e4mc para jugar con amigos", 6144u32, true, true, true),
            ];
            for (ci, (title, desc, ram, perf, cli, sh)) in presets.iter().enumerate() {
                egui::Frame::none()
                    .fill(glass)
                    .stroke(stroke)
                    .rounding(Rounding::same(12.0))
                    .inner_margin(egui::Margin::same(14.0))
                    .show(&mut cols[ci], |ui| {
                        ui.label(RichText::new(*title).size(14.5).strong().color(TEXT_PRI));
                        ui.add_space(4.0);
                        ui.label(RichText::new(*desc).size(11.5).color(TEXT_SEC));
                        ui.add_space(10.0);
                        if ui
                            .add_sized([ui.available_width(), 28.0], egui::Button::new("+ Crear Cluster"))
                            .clicked()
                        {
                            self.create_oneclient_preset(title.trim_start_matches(|c: char| !c.is_ascii_alphanumeric()), *ram, *perf, *cli, *sh);
                        }
                    });
            }
        });

        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("TUS CLUSTERS").size(11.0).strong().color(TEXT_DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Ver todos →").clicked() {
                    self.nav = NavPage::Clusters;
                }
            });
        });
        ui.add_space(8.0);
        self.ui_cluster_cards_grid(ui, accent);
    }

    fn ui_cluster_cards_grid(&mut self, ui: &mut egui::Ui, accent: Color32) {
        let glass = Color32::from_rgba_unmultiplied(18, 22, 32, 220);
        let mut launch_idx: Option<usize> = None;
        let mut edit_idx: Option<usize> = None;
        let mut delete_idx: Option<usize> = None;
        let mut copy_idx: Option<usize> = None;
        let mut export_idx: Option<usize> = None;
        let mut drive_idx: Option<usize> = None;

        let count = self.instances.len();
        let avail_w = ui.available_width().max(240.0);
        let card_w = 248.0_f32;
        let cols = ((avail_w / (card_w + 12.0)).floor() as usize).max(1);

        for row_start in (0..count).step_by(cols) {
            ui.horizontal(|ui| {
                for i in row_start..(row_start + cols).min(count) {
                    let inst = self.instances[i].clone();
                    let selected = self.sel == Some(i);
                    let (en_mods, _) = self.count_mods(&inst);
                    let border_col = if selected {
                        accent
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                    };
                    egui::Frame::none()
                        .fill(glass)
                        .stroke(Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, border_col))
                        .rounding(Rounding::same(12.0))
                        .inner_margin(egui::Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.set_width(card_w - 24.0);
                            ui.horizontal(|ui| {
                                let (ir, ir_resp) = ui.allocate_exact_size(Vec2::splat(42.0), egui::Sense::click());
                                draw_grass_icon(ui.painter(), ir);
                                if ir_resp.clicked() {
                                    self.sel = Some(i);
                                }
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    if ui
                                        .add(egui::Label::new(RichText::new(&inst.name).size(14.0).strong().color(TEXT_PRI)).sense(egui::Sense::click()))
                                        .clicked()
                                    {
                                        self.sel = Some(i);
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "{} · {} · {} mods",
                                            inst.mc_version,
                                            if inst.fabric { "Fabric" } else { "Vanilla" },
                                            en_mods
                                        ))
                                        .size(11.0)
                                        .color(TEXT_SEC),
                                    );
                                });
                            });
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(
                                        !self.busy && !self.game_running,
                                        egui::Button::new(RichText::new("▶ Jugar").size(12.0).color(Color32::from_rgb(10, 14, 20)))
                                            .fill(accent)
                                            .rounding(Rounding::same(6.0)),
                                    )
                                    .clicked()
                                {
                                    launch_idx = Some(i);
                                }
                                if ui.small_button("⚙ Editar").clicked() {
                                    edit_idx = Some(i);
                                }
                                if ui.small_button("📤").on_hover_text("Exportar código ABYSSAL-PACK").clicked() {
                                    export_idx = Some(i);
                                }
                                if ui.small_button("☁").on_hover_text("Guardar mundos en Google Drive").clicked() {
                                    drive_idx = Some(i);
                                }
                                if ui.small_button("📋").on_hover_text("Duplicar cluster").clicked() {
                                    copy_idx = Some(i);
                                }
                                if ui.small_button("🗑").on_hover_text("Eliminar cluster").clicked() {
                                    delete_idx = Some(i);
                                }
                            });
                        });
                    ui.add_space(8.0);
                }
            });
            ui.add_space(10.0);
        }

        if let Some(i) = launch_idx {
            self.sel = Some(i);
            self.launch(i);
        }
        if let Some(i) = edit_idx {
            self.sel = Some(i);
            self.editing = true;
            self.cluster_tab = ClusterTab::General;
        }
        if let Some(i) = export_idx {
            if let Some(inst) = self.instances.get(i) {
                let gd = inst.game_dir(&self.root);
                match modpack::export_code(inst, &gd) {
                    Ok(code) => {
                        self.export_code_buf = code;
                        self.show_export_modal = true;
                    }
                    Err(e) => self.status = format!("Error exportando: {e}"),
                }
            }
        }
        if let Some(i) = drive_idx {
            if let Some(inst) = self.instances.get(i).cloned() {
                self.trigger_drive_upload(&inst);
            }
        }
        if let Some(i) = copy_idx {
            if let Some(inst) = self.instances.get(i).cloned() {
                let mut copy = inst;
                copy.name = format!("{} (copia)", copy.name);
                let _ = copy.save(&self.root);
                self.instances.push(copy);
                self.sel = Some(self.instances.len() - 1);
            }
        }
        if let Some(i) = delete_idx {
            if !self.busy && !self.game_running {
                let name = self.instances[i].name.clone();
                let _ = std::fs::remove_dir_all(self.root.join("instances").join(&name));
                self.instances.remove(i);
                self.sel = if self.instances.is_empty() { None } else { Some(0) };
                self.editing = false;
                self.status = format!("Cluster '{name}' eliminado");
            }
        }
    }

    fn ui_cluster_installed_mods(&mut self, ui: &mut egui::Ui, inst: &Instance) {
        let mods_dir = inst.game_dir(&self.root).join("mods");
        let _ = std::fs::create_dir_all(&mods_dir);
        ui.horizontal(|ui| {
            ui.label(RichText::new("MODS INSTALADOS (activar/desactivar en 1 clic)").size(11.5).strong().color(TEXT_DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("📁 Abrir carpeta mods").clicked() {
                    let _ = std::process::Command::new("explorer").arg(&mods_dir).spawn();
                }
                if ui.button("+ Instalar desde Modrinth").clicked() {
                    self.editing = false;
                    self.nav = NavPage::Browser;
                    self.browser_kind = modrinth::Kind::Mod;
                }
            });
        });
        ui.add_space(8.0);

        let mut entries: Vec<(String, PathBuf, bool)> = vec![];
        if let Ok(rd) = std::fs::read_dir(&mods_dir) {
            for e in rd.flatten() {
                let p = e.path();
                let n = e.file_name().to_string_lossy().to_string();
                if n.ends_with(".jar") {
                    entries.push((n, p, true));
                } else if n.ends_with(".jar.disabled") {
                    entries.push((n, p, false));
                }
            }
        }
        entries.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

        if entries.is_empty() {
            ui.label(RichText::new("No hay mods instalados todavía.").color(TEXT_SEC));
            return;
        }

        for (name, path, enabled) in entries {
            let display = name.trim_end_matches(".disabled");
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(24, 28, 40, 210))
                .rounding(Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let mut on = enabled;
                        if ui.checkbox(&mut on, "").changed() {
                            let target = if on {
                                path.with_file_name(display)
                            } else {
                                path.with_file_name(format!("{display}.disabled"))
                            };
                            let _ = std::fs::rename(&path, &target);
                        }
                        ui.label(
                            RichText::new(display)
                                .size(13.0)
                                .color(if enabled { TEXT_PRI } else { TEXT_DIM }),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("🗑").clicked() {
                                let _ = std::fs::remove_file(&path);
                            }
                        });
                    });
                });
            ui.add_space(4.0);
        }
    }

    fn ui_cluster_worlds(&mut self, ui: &mut egui::Ui, inst: &Instance) {
        let saves_dir = inst.game_dir(&self.root).join("saves");
        ui.horizontal(|ui| {
            ui.label(RichText::new("MUNDOS DEL CLUSTER").size(11.5).strong().color(TEXT_DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(self.drive_rx.is_none(), egui::Button::new("☁ Subir todos a Google Drive")).clicked() {
                    self.trigger_drive_upload(inst);
                }
                if ui.button("📁 Abrir saves/").clicked() {
                    let _ = std::fs::create_dir_all(&saves_dir);
                    let _ = std::process::Command::new("explorer").arg(&saves_dir).spawn();
                }
            });
        });
        ui.add_space(8.0);

        let mut worlds = vec![];
        if let Ok(rd) = std::fs::read_dir(&saves_dir) {
            for e in rd.flatten() {
                if e.path().is_dir() {
                    worlds.push((e.file_name().to_string_lossy().to_string(), e.path()));
                }
            }
        }
        worlds.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        if worlds.is_empty() {
            ui.label(RichText::new("Todavía no creaste mundos en este cluster.").color(TEXT_SEC));
            return;
        }
        for (wname, wpath) in worlds {
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(24, 28, 40, 210))
                .rounding(Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("🌍  {wname}")).size(13.5).strong().color(TEXT_PRI));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("📁 Abrir").clicked() {
                                let _ = std::process::Command::new("explorer").arg(&wpath).spawn();
                            }
                        });
                    });
                });
            ui.add_space(5.0);
        }
    }

    fn ui_cluster_screenshots(&mut self, ui: &mut egui::Ui, inst: &Instance) {
        let ss_dir = inst.game_dir(&self.root).join("screenshots");
        ui.horizontal(|ui| {
            ui.label(RichText::new("CAPTURAS DE PANTALLA").size(11.5).strong().color(TEXT_DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("📁 Abrir screenshots/").clicked() {
                    let _ = std::fs::create_dir_all(&ss_dir);
                    let _ = std::process::Command::new("explorer").arg(&ss_dir).spawn();
                }
            });
        });
        ui.add_space(8.0);
        let mut files = vec![];
        if let Ok(rd) = std::fs::read_dir(&ss_dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.to_lowercase().ends_with(".png") {
                    files.push((n, e.path()));
                }
            }
        }
        files.sort_by(|a, b| b.0.cmp(&a.0));
        if files.is_empty() {
            ui.label(RichText::new("No hay capturas guardadas todavía (pulsa F2 en el juego).").color(TEXT_SEC));
            return;
        }
        for (fname, fpath) in files.into_iter().take(40) {
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(24, 28, 40, 210))
                .rounding(Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("🖼  {fname}")).size(12.5).color(TEXT_PRI));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Abrir").clicked() {
                                let _ = std::process::Command::new("cmd")
                                    .args(["/C", "start", "", &fpath.to_string_lossy()])
                                    .spawn();
                            }
                        });
                    });
                });
            ui.add_space(4.0);
        }
    }

    fn ui_one_browser(&mut self, ui: &mut egui::Ui, accent: Color32) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("EXPLORAR MODRINTH").size(16.0).strong().color(TEXT_PRI));
            ui.add_space(14.0);
            for k in modrinth::Kind::ALL {
                let active = self.browser_kind == k;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(k.label())
                                .size(12.5)
                                .color(if active { Color32::from_rgb(10, 14, 20) } else { TEXT_PRI }),
                        )
                        .fill(if active { accent } else { Color32::from_rgb(28, 32, 44) })
                        .rounding(Rounding::same(8.0)),
                    )
                    .clicked()
                {
                    self.browser_kind = k;
                    self.mp_hits.clear();
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Loader:").size(11.5).color(TEXT_DIM));
            for l in ModLoader::ALL {
                let active = self.browser_loader == l;
                let lbl = if l == ModLoader::Vanilla { "Todos" } else { l.label() };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(lbl)
                                .size(11.5)
                                .color(if active { Color32::from_rgb(10, 14, 20) } else { TEXT_PRI }),
                        )
                        .fill(if active { accent } else { Color32::from_rgb(28, 32, 44) })
                        .rounding(Rounding::same(6.0)),
                    )
                    .clicked()
                {
                    self.browser_loader = l;
                    self.mp_hits.clear();
                }
            }
        });
        ui.add_space(8.0);

        let target_mc = self
            .sel
            .and_then(|i| self.instances.get(i))
            .map(|i| i.mc_version.clone())
            .unwrap_or_else(|| "1.21.1".into());
        let kind = self.browser_kind;
        let loader_slug = self.browser_loader.modrinth_slug();

        ui.horizontal(|ui| {
            let enter = ui
                .add(
                    egui::TextEdit::singleline(&mut self.mp_query)
                        .hint_text("Buscar en Modrinth (Sodium, Create, Cobblemon, NeoForge, Forge...)")
                        .desired_width(420.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button("🔍 Buscar").clicked() || enter || (self.mp_hits.is_empty() && self.mp_rx.is_none()))
                && self.mp_rx.is_none()
            {
                let q = self.mp_query.clone();
                let mc = target_mc.clone();
                let (tx, rx) = channel();
                self.mp_rx = Some(rx);
                std::thread::spawn(move || {
                    let r = modrinth::search(&q, kind, &mc, loader_slug).map_err(|e| format!("{e:#}"));
                    let _ = tx.send(r);
                });
            }
        });
        ui.add_space(8.0);
        if self.mp_rx.is_some() {
            ui.label(RichText::new("Buscando en Modrinth...").color(TEXT_SEC));
        }
        if self.modpack_rx.is_some() {
            ui.colored_label(accent, "Descargando e instalando modpack en segundo plano...");
        }
        ui.separator();
        ui.add_space(6.0);

        let hits = self.mp_hits.clone();
        let installing = self.modpack_rx.is_some();
        for h in hits {
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(20, 24, 35, 220))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&h.title).strong().size(14.0).color(TEXT_PRI));
                            ui.label(RichText::new(format!("por {} · {} descargas", h.author, h.downloads)).size(10.5).color(TEXT_DIM));
                            ui.label(RichText::new(&h.description).size(11.5).color(TEXT_SEC));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if kind == modrinth::Kind::Modpack {
                                if ui.add_enabled(!installing, egui::Button::new("⬇ Instalar Modpack")).clicked() {
                                    let root = self.root.clone();
                                    let slug = h.slug.clone();
                                    let title = h.title.clone();
                                    let (tx, rx) = channel();
                                    self.modpack_rx = Some(rx);
                                    self.status = format!("Instalando modpack '{title}'...");
                                    std::thread::spawn(move || {
                                        let r = modrinth::install_modpack(&slug, &title, loader_slug, &root)
                                            .map(|(inst, n)| (inst, format!("Modpack '{title}' instalado ({n} archivos)")))
                                            .map_err(|e| format!("{e:#}"));
                                        let _ = tx.send(r);
                                    });
                                }
                            } else if let Some(inst) = self.sel.and_then(|i| self.instances.get(i)).cloned() {
                                if ui.button("⬇ Instalar en cluster").clicked() {
                                    let slug = h.slug.clone();
                                    let mc = inst.mc_version.clone();
                                    let gd = inst.game_dir(&self.root);
                                    let tx = self.tx.clone();
                                    let l_slug = loader_slug.or_else(|| inst.loader().modrinth_slug());
                                    self.status = format!("Instalando '{}' en '{}'...", h.title, inst.name);
                                    std::thread::spawn(move || {
                                        let rep = Reporter(tx);
                                        let mut vis = std::collections::HashSet::new();
                                        match modrinth::install(&slug, kind, &mc, l_slug, &gd, &mut vis, &rep) {
                                            Ok(f) => rep.log(format!("Instalado: {f}")),
                                            Err(e) => rep.log(format!("[ERROR] {slug}: {e}")),
                                        }
                                    });
                                }
                            }
                        });
                    });
                });
            ui.add_space(6.0);
        }
    }

    fn ui_one_cloud(&mut self, ui: &mut egui::Ui, accent: Color32) {
        let glass = Color32::from_rgba_unmultiplied(18, 22, 32, 220);
        ui.label(RichText::new("GOOGLE DRIVE — MUNDOS EN LA NUBE").size(16.0).strong().color(TEXT_PRI));
        ui.add_space(10.0);
        egui::Frame::none()
            .fill(glass)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22)))
            .rounding(Rounding::same(12.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                let busy = self.drive_rx.is_some();
                if self.drive_cfg.is_linked() {
                    ui.colored_label(
                        Color32::from_rgb(137, 209, 91),
                        format!("● Cuenta vinculada: {}", self.drive_cfg.account_email),
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new("Elige cualquier cluster abajo para subir un backup .zip de su carpeta saves/.").color(TEXT_SEC));
                    ui.add_space(10.0);
                    if ui.button("Cerrar sesión de Google").clicked() {
                        self.drive_cfg.access_token.clear();
                        self.drive_cfg.refresh_token.clear();
                        self.drive_cfg.account_email.clear();
                        self.drive_cfg.save(&self.root);
                        self.drive_status = "Sesión cerrada.".into();
                    }
                } else {
                    ui.label("Inicia sesión con tu cuenta de Google en el navegador para respaldar tus mundos en Drive.");
                    ui.add_space(10.0);
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(RichText::new("🔗 Iniciar sesión con Google").strong().color(Color32::from_rgb(10, 14, 20)))
                                .fill(accent)
                                .rounding(Rounding::same(8.0))
                                .min_size(Vec2::new(210.0, 36.0)),
                        )
                        .clicked()
                    {
                        let root = self.root.clone();
                        let (tx, rx) = channel();
                        self.drive_rx = Some(rx);
                        self.drive_status = "Abriendo navegador para iniciar sesión en Google...".into();
                        std::thread::spawn(move || {
                            let r = gdrive::link_account(&root)
                                .map(|c| format!("Cuenta vinculada: {}", c.account_email))
                                .map_err(|e| format!("{e:#}"));
                            let _ = tx.send(r);
                        });
                    }
                }
                if !self.drive_status.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(&self.drive_status).color(Color32::from_rgb(160, 215, 255)));
                }
            });

        if self.drive_cfg.is_linked() {
            ui.add_space(14.0);
            let list = self.instances.clone();
            let busy = self.drive_rx.is_some();
            for inst in list {
                egui::Frame::none()
                    .fill(glass)
                    .rounding(Rounding::same(10.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&inst.name).strong().color(TEXT_PRI));
                            ui.label(RichText::new(format!("MC {}", inst.mc_version)).color(TEXT_DIM));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add_enabled(!busy, egui::Button::new("☁ Subir mundos")).clicked() {
                                    self.trigger_drive_upload(&inst);
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        }
    }

    fn ui_one_settings(&mut self, ui: &mut egui::Ui) {
        let glass = Color32::from_rgba_unmultiplied(18, 22, 32, 220);
        ui.label(RichText::new("AJUSTES DE ABYSSAL LAUNCHER").size(16.0).strong().color(TEXT_PRI));
        ui.add_space(10.0);
        egui::Frame::none()
            .fill(glass)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22)))
            .rounding(Rounding::same(12.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.label(RichText::new("CUENTA DE JUGADOR (OFFLINE)").size(11.0).color(TEXT_DIM));
                ui.add_space(4.0);
                if ui
                    .add(egui::TextEdit::singleline(&mut self.settings.username).desired_width(280.0))
                    .changed()
                {
                    self.settings.save(&self.root);
                }
                ui.add_space(14.0);
                ui.label(RichText::new("COLOR DE ACENTO POLYGLASS").size(11.0).color(TEXT_DIM));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    for th in UiTheme::ALL {
                        let active = self.theme == th;
                        let (dot_r, dot_resp) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
                        if active {
                            ui.painter().circle_stroke(dot_r.center(), 11.0, Stroke::new(1.8_f32, TEXT_PRI));
                        }
                        ui.painter().circle_filled(dot_r.center(), 8.0, th.accent());
                        if dot_resp.on_hover_text(th.label()).clicked() {
                            self.theme = th;
                        }
                    }
                });
                ui.add_space(14.0);
                ui.label(RichText::new("ESTADO DEL SISTEMA").size(11.0).color(TEXT_DIM));
                ui.add_space(4.0);
                ui.label(RichText::new("• Discord Rich Presence: Activo (IPC directo)").color(TEXT_SEC));
                ui.label(RichText::new(format!("• Auto-Updater: v{} (GitHub Releases)", env!("CARGO_PKG_VERSION"))).color(TEXT_SEC));
                ui.add_space(8.0);
                if ui.button("📁 Abrir carpeta de datos de Abyssal").clicked() {
                    let _ = std::process::Command::new("explorer").arg(&self.root).spawn();
                }
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain();

        if self.splash_open {
            self.paint_splash(ctx);
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
            return;
        }

        // Poll background modpack import / Modrinth modpack install
        if let Some(rx) = &self.modpack_rx {
            if let Ok(res) = rx.try_recv() {
                match res {
                    Ok((inst, msg)) => {
                        self.instances.push(inst);
                        self.sel = Some(self.instances.len() - 1);
                        self.status = msg;
                        self.show_import_modal = false;
                        self.show_modpacks_modal = false;
                    }
                    Err(e) => {
                        self.import_error = e.clone();
                        self.status = format!("Error modpack: {e}");
                    }
                }
                self.modpack_rx = None;
            }
        }
        if let Some(rx) = &self.mp_rx {
            if let Ok(res) = rx.try_recv() {
                match res {
                    Ok(hits) => self.mp_hits = hits,
                    Err(e) => self.status = format!("Error buscando modpacks: {e}"),
                }
                self.mp_rx = None;
            }
        }

        // Poll background Google Drive tasks
        if let Some(rx) = &self.drive_rx {
            if let Ok(res) = rx.try_recv() {
                match res {
                    Ok(msg) => {
                        self.drive_cfg = gdrive::DriveConfig::load(&self.root);
                        self.drive_status = msg.clone();
                        self.status = msg;
                    }
                    Err(e) => {
                        self.drive_status = format!("Error: {e}");
                        self.status = format!("Google Drive: {e}");
                    }
                }
                self.drive_rx = None;
            }
        }

        self.paint_waves_background(ctx, true);
        let accent = self.theme.accent();
        let rail_bg = Color32::from_rgba_unmultiplied(12, 15, 22, 245);
        let rail_border = Color32::from_rgba_unmultiplied(255, 255, 255, 18);

        // OneLauncher Left Navigation Rail
        egui::SidePanel::left("one_rail")
            .exact_width(214.0)
            .frame(
                egui::Frame::none()
                    .fill(rail_bg)
                    .stroke(Stroke::new(1.0_f32, rail_border))
                    .inner_margin(egui::Margin::same(14.0)),
            )
            .show(ctx, |ui| {
                // Polyfrost/OneLauncher Brand Header
                let (br, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::hover());
                draw_star_emblem(ui.painter(), Pos2::new(br.left() + 14.0, br.center().y), 12.0, 2.0, accent, 0.0);
                ui.painter().text(
                    Pos2::new(br.left() + 34.0, br.center().y - 6.0),
                    Align2::LEFT_CENTER,
                    "Abyssal Launcher",
                    FontId::proportional(17.5),
                    TEXT_PRI,
                );
                ui.painter().text(
                    Pos2::new(br.left() + 34.0, br.center().y + 10.0),
                    Align2::LEFT_CENTER,
                    "HORIZON EDITION",
                    FontId::monospace(9.0),
                    accent,
                );

                ui.add_space(16.0);
                ui.label(RichText::new("NAVEGACIÓN").size(10.0).strong().color(TEXT_DIM));
                ui.add_space(6.0);

                let nav_items = [
                    (NavPage::Home, "🏠  Inicio"),
                    (NavPage::Clusters, "📦  Clusters"),
                    (NavPage::Browser, "🌐  Explorar Modrinth"),
                    (NavPage::Cloud, "☁  Google Drive"),
                    (NavPage::Settings, "⚙  Ajustes"),
                ];
                for (page, label) in nav_items {
                    let active = self.nav == page && !self.editing && !self.show_form;
                    let fill = if active {
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 34)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let txt_col = if active { accent } else { Color32::from_rgb(200, 206, 218) };
                    let resp = ui.add(
                        egui::Button::new(RichText::new(label).size(13.5).color(txt_col))
                            .fill(fill)
                            .stroke(if active {
                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90))
                            } else {
                                Stroke::NONE
                            })
                            .rounding(Rounding::same(9.0))
                            .min_size(Vec2::new(ui.available_width(), 34.0)),
                    );
                    if resp.clicked() {
                        self.nav = page;
                        self.editing = false;
                        self.show_form = false;
                    }
                    ui.add_space(4.0);
                }

                ui.add_space(14.0);
                ui.label(RichText::new("ACCIONES RÁPIDAS").size(10.0).strong().color(TEXT_DIM));
                ui.add_space(6.0);
                if ui
                    .add_sized([ui.available_width(), 30.0], egui::Button::new("+ Nuevo Cluster"))
                    .clicked()
                {
                    self.show_form = true;
                    self.editing = false;
                }
                ui.add_space(4.0);
                if ui
                    .add_sized([ui.available_width(), 30.0], egui::Button::new("📦 Importar Código"))
                    .clicked()
                {
                    self.import_code_buf.clear();
                    self.import_error.clear();
                    self.show_import_modal = true;
                }

                // Bottom Account & Status Card (OneLauncher signature)
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(22, 26, 38, 225))
                        .stroke(Stroke::new(1.0_f32, rail_border))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(egui::Margin::same(10.0))
                        .show(ui, |ui| {
                            if self.busy {
                                ui.add(egui::ProgressBar::new(self.progress).desired_width(ui.available_width()));
                                ui.add_space(4.0);
                            }
                            ui.label(RichText::new(&self.status).size(10.5).color(TEXT_SEC));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let uname = if self.settings.username.trim().is_empty() {
                                    "Jugador"
                                } else {
                                    self.settings.username.as_str()
                                };
                                ui.label(RichText::new(format!("👤 {uname}")).strong().size(12.5).color(TEXT_PRI));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let dot_col = if self.drive_cfg.is_linked() {
                                        Color32::from_rgb(137, 209, 91)
                                    } else {
                                        TEXT_DIM
                                    };
                                    ui.label(RichText::new("☁").color(dot_col))
                                        .on_hover_text(if self.drive_cfg.is_linked() {
                                            format!("Drive: {}", self.drive_cfg.account_email)
                                        } else {
                                            "Google Drive sin vincular".into()
                                        });
                                });
                            });
                        });
                });
            });

        // OneLauncher Main Canvas
        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin::same(20.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.show_form {
                        ui.horizontal(|ui| {
                            if ui.button("← Volver").clicked() {
                                self.show_form = false;
                            }
                        });
                        ui.add_space(8.0);
                        self.ui_form(ui);
                    } else if self.editing {
                        if let Some(i) = self.sel {
                            let inst_clone = self.instances.get(i).cloned();
                            if let Some(inst) = inst_clone {
                                ui.horizontal(|ui| {
                                    if ui.button("← Volver").clicked() {
                                        self.editing = false;
                                    }
                                    ui.add_space(8.0);
                                    ui.label(RichText::new(&inst.name).size(17.0).strong().color(TEXT_PRI));
                                    ui.add_space(12.0);
                                    let tabs = [
                                        (ClusterTab::General, "⚙ General"),
                                        (ClusterTab::InstalledMods, "🧩 Mods"),
                                        (ClusterTab::Worlds, "🌍 Mundos"),
                                        (ClusterTab::Screenshots, "🖼 Capturas"),
                                        (ClusterTab::Console, "🖥 Consola"),
                                    ];
                                    for (t, lbl) in tabs {
                                        let active = self.cluster_tab == t;
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(lbl)
                                                        .size(12.0)
                                                        .color(if active { Color32::from_rgb(10, 14, 20) } else { TEXT_PRI }),
                                                )
                                                .fill(if active { accent } else { Color32::from_rgb(28, 32, 44) })
                                                .rounding(Rounding::same(8.0)),
                                            )
                                            .clicked()
                                        {
                                            self.cluster_tab = t;
                                        }
                                    }
                                });
                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(10.0);
                                match self.cluster_tab {
                                    ClusterTab::General => self.ui_detail(ui, i),
                                    ClusterTab::InstalledMods => self.ui_cluster_installed_mods(ui, &inst),
                                    ClusterTab::Worlds => self.ui_cluster_worlds(ui, &inst),
                                    ClusterTab::Screenshots => self.ui_cluster_screenshots(ui, &inst),
                                    ClusterTab::Console => self.ui_console(ui),
                                }
                            }
                        } else {
                            self.editing = false;
                        }
                    } else {
                        match self.nav {
                            NavPage::Home => self.ui_one_home(ui, accent),
                            NavPage::Clusters => {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("TUS CLUSTERS").size(16.0).strong().color(TEXT_PRI));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.button("+ Nuevo Cluster").clicked() {
                                            self.show_form = true;
                                        }
                                        if ui.button("📦 Importar Código").clicked() {
                                            self.import_code_buf.clear();
                                            self.import_error.clear();
                                            self.show_import_modal = true;
                                        }
                                    });
                                });
                                ui.add_space(12.0);
                                self.ui_cluster_cards_grid(ui, accent);
                            }
                            NavPage::Browser => self.ui_one_browser(ui, accent),
                            NavPage::Cloud => self.ui_one_cloud(ui, accent),
                            NavPage::Settings => self.ui_one_settings(ui),
                        }
                    }
                });
            });

        // Modpack Export Modal
        if self.show_export_modal {
            let mut open = true;
            egui::Window::new("Exportar Modpack Local")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Copia este código y mándaselo a tu amigo:");
                    ui.add_space(6.0);
                    ui.add(egui::TextEdit::multiline(&mut self.export_code_buf).desired_rows(4).desired_width(380.0));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("📋 Copiar código").clicked() {
                            ctx.copy_text(self.export_code_buf.clone());
                            self.status = "Código de modpack copiado al portapapeles".into();
                        }
                        if ui.button("Cerrar").clicked() {
                            self.show_export_modal = false;
                        }
                    });
                });
            if !open {
                self.show_export_modal = false;
            }
        }

        // Modpack Import Modal
        if self.show_import_modal {
            let mut open = true;
            egui::Window::new("Importar Modpack por Código")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Pega el código ABYSSAL-PACK:... que te pasaron:");
                    ui.add_space(6.0);
                    ui.add(egui::TextEdit::multiline(&mut self.import_code_buf).desired_rows(4).desired_width(380.0));
                    if !self.import_error.is_empty() {
                        ui.colored_label(Color32::from_rgb(255, 100, 100), &self.import_error);
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let importing = self.modpack_rx.is_some();
                        if ui.add_enabled(!importing, egui::Button::new(if importing { "Descargando mods..." } else { "📦 Importar y descargar mods" })).clicked() {
                            let root = self.root.clone();
                            let code = self.import_code_buf.clone();
                            let (tx, rx) = channel();
                            self.modpack_rx = Some(rx);
                            self.import_error.clear();
                            self.status = "Importando modpack y descargando mods desde Modrinth...".into();
                            std::thread::spawn(move || {
                                let r = modpack::import_and_install(&root, &code)
                                    .map(|(inst, n)| {
                                        let msg = format!("Modpack '{}' importado ({n} mods descargados)", inst.name);
                                        (inst, msg)
                                    })
                                    .map_err(|e| format!("{e:#}"));
                                let _ = tx.send(r);
                            });
                        }
                        if ui.button("Cancelar").clicked() {
                            self.show_import_modal = false;
                        }
                    });
                });
            if !open {
                self.show_import_modal = false;
            }
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(24));
    }
}

fn selftest(mc: &str) {
    let root = root_dir();
    let inst = Instance {
        name: format!("selftest-{mc}"),
        mc_version: mc.to_string(),
        fabric: true,
        mod_loader: Some(ModLoader::Fabric),
        larp_client: true,
        perf_mods: true,
        auto_fps_cfg: true,
        shaders: false,
        ram_mb: 2048,
        preset: Preset::HorizonTurbo,
        win_width: 1280,
        win_height: 720,
        fullscreen: false,
        extra_jvm_args: String::new(),
        auto_server: String::new(),
        java_path_override: String::new(),
    };
    let _ = inst.save(&root);
    let (tx, rx) = channel();
    let tx2 = tx.clone();
    std::thread::spawn(move || {
        let rep = Reporter(tx2.clone());
        let acc = launch::LaunchAccount::offline("TestUser");
        let r = launch::install_and_launch(&root, &inst, &acc, &rep).map_err(|e| format!("{e:#}"));
        let _ = tx2.send(Msg::Finished(r));
    });
    let mut finished_at: Option<Instant> = None;
    loop {
        match rx.recv_timeout(std::time::Duration::from_secs(1)) {
            Ok(Msg::Log(s)) => println!("{s}"),
            Ok(Msg::Finished(r)) => {
                println!("FINISHED: {r:?}");
                if r.is_err() {
                    return;
                }
                finished_at = Some(Instant::now());
            }
            Ok(Msg::GameExited(c)) => {
                println!("GAME EXITED: {c}");
                return;
            }
            _ => {}
        }
        if let Some(t) = finished_at {
            if t.elapsed().as_secs() > 75 {
                println!("SELFTEST: el juego sigue vivo tras 75s");
                return;
            }
        }
    }
}

fn headless_launch(inst_name: &str, username: &str) {
    let root = root_dir();
    let log_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("abyssal_headless.log")))
        .unwrap_or_else(|| root.join("abyssal_headless.log"));
    let write_log = |msg: &str| {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log_path) {
            use std::io::Write;
            let _ = writeln!(f, "{msg}");
        }
    };
    let _ = std::fs::write(&log_path, "=== Abyssal Headless Launch ===\n");

    let instances = Instance::load_all(&root);
    let inst = instances
        .into_iter()
        .find(|i| i.name.eq_ignore_ascii_case(inst_name))
        .unwrap_or_else(|| {
            let new_inst = Instance {
                name: inst_name.to_string(),
                mc_version: "1.21.1".to_string(),
                fabric: true,
                mod_loader: Some(ModLoader::Fabric),
                larp_client: true,
                perf_mods: true,
                auto_fps_cfg: true,
                shaders: false,
                ram_mb: 2048,
                preset: Preset::HorizonTurbo,
                win_width: 1280,
                win_height: 720,
                fullscreen: false,
                extra_jvm_args: String::new(),
                auto_server: String::new(),
                java_path_override: String::new(),
            };
            let _ = new_inst.save(&root);
            new_inst
        });

    let (tx, rx) = channel();
    let tx2 = tx.clone();
    let user_owned = username.to_string();
    std::thread::spawn(move || {
        let rep = Reporter(tx2.clone());
        let acc = launch::LaunchAccount::offline(&user_owned);
        let r = launch::install_and_launch(&root, &inst, &acc, &rep).map_err(|e| format!("{e:#}"));
        let _ = tx2.send(Msg::Finished(r));
    });

    loop {
        match rx.recv_timeout(std::time::Duration::from_secs(1)) {
            Ok(Msg::Log(s)) => {
                println!("{s}");
                write_log(&s);
            }
            Ok(Msg::Finished(r)) => {
                let line = format!("FINISHED: {r:?}");
                println!("{line}");
                write_log(&line);
                if r.is_err() {
                    return;
                }
            }
            Ok(Msg::GameExited(c)) => {
                let line = format!("GAME EXITED: {c}");
                println!("{line}");
                write_log(&line);
                return;
            }
            _ => {}
        }
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--launch") {
        let inst_name = args.get(i + 1).map(|s| s.as_str()).unwrap_or("AbyssalPS4");
        let user = args.get(i + 2).map(|s| s.as_str()).unwrap_or("Player");
        headless_launch(inst_name, user);
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--selftest") {
        selftest(args.get(i + 1).map(|s| s.as_str()).unwrap_or("1.21.1"));
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 690.0])
            .with_min_inner_size([840.0, 540.0])
            .with_title("Abyssal Client Launcher"),
        ..Default::default()
    };
    eframe::run_native("Abyssal Client Launcher", options, Box::new(|cc| Box::new(App::new(cc))))
}
