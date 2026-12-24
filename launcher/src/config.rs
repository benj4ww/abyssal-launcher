use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn root_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let p = base.join("AbyssalLauncher");
    let _ = fs::create_dir_all(&p);
    p
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Preset {
    #[default]
    HorizonTurbo,
    G1Tuned,
    Zgc,
    Vanilla,
}

impl Preset {
    pub const ALL: [Preset; 4] = [Preset::HorizonTurbo, Preset::G1Tuned, Preset::Zgc, Preset::Vanilla];

    pub fn label(self) -> &'static str {
        match self {
            Preset::HorizonTurbo => "Horizon Turbo (Ultra FPS + PreTouch)",
            Preset::G1Tuned => "G1GC afinado",
            Preset::Zgc => "ZGC baja latencia (Java 21+)",
            Preset::Vanilla => "Vanilla (sin flags extra)",
        }
    }

    /// Flags de JVM segun preset y version mayor de Java.
    pub fn jvm_flags(self, java_major: u32) -> Vec<String> {
        let g1 = [
            "-XX:+UseG1GC",
            "-XX:+ParallelRefProcEnabled",
            "-XX:MaxGCPauseMillis=200",
            "-XX:+UnlockExperimentalVMOptions",
            "-XX:+DisableExplicitGC",
            "-XX:G1NewSizePercent=30",
            "-XX:G1MaxNewSizePercent=40",
            "-XX:G1HeapRegionSize=8M",
            "-XX:G1ReservePercent=20",
            "-XX:G1HeapWastePercent=5",
            "-XX:G1MixedGCCountTarget=4",
            "-XX:InitiatingHeapOccupancyPercent=15",
            "-XX:G1MixedGCLiveThresholdPercent=90",
            "-XX:G1RSetUpdatingPauseTimePercent=5",
            "-XX:SurvivorRatio=32",
            "-XX:+PerfDisableSharedMem",
            "-XX:MaxTenuringThreshold=1",
        ];
        let turbo = [
            "-XX:+UseG1GC",
            "-XX:+AlwaysPreTouch",
            "-XX:+UseStringDeduplication",
            "-XX:+ParallelRefProcEnabled",
            "-XX:MaxGCPauseMillis=150",
            "-XX:+UnlockExperimentalVMOptions",
            "-XX:+DisableExplicitGC",
            "-XX:G1NewSizePercent=30",
            "-XX:G1MaxNewSizePercent=40",
            "-XX:G1HeapRegionSize=16M",
            "-XX:G1ReservePercent=20",
            "-XX:G1HeapWastePercent=5",
            "-XX:G1MixedGCCountTarget=4",
            "-XX:InitiatingHeapOccupancyPercent=15",
            "-XX:G1MixedGCLiveThresholdPercent=90",
            "-XX:G1RSetUpdatingPauseTimePercent=5",
            "-XX:SurvivorRatio=32",
            "-XX:+PerfDisableSharedMem",
            "-XX:MaxTenuringThreshold=1",
            "-Dsun.rmi.dgc.server.gcInterval=2147483646",
        ];
        match self {
            Preset::Vanilla => vec![],
            Preset::HorizonTurbo => turbo.iter().map(|s| s.to_string()).collect(),
            Preset::G1Tuned => g1.iter().map(|s| s.to_string()).collect(),
            Preset::Zgc => {
                if java_major >= 21 {
                    let mut v = vec!["-XX:+UseZGC".to_string(), "-XX:+DisableExplicitGC".to_string()];
                    if java_major < 23 {
                        v.push("-XX:+ZGenerational".to_string());
                    }
                    v
                } else {
                    g1.iter().map(|s| s.to_string()).collect()
                }
            }
        }
    }
}

fn d_ram() -> u32 {
    4096
}

fn d_true() -> bool {
    true
}

fn d_win_w() -> u32 {
    1280
}

fn d_win_h() -> u32 {
    720
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ModLoader {
    Vanilla,
    #[default]
    Fabric,
    Quilt,
    NeoForge,
    Forge,
}

impl ModLoader {
    pub const ALL: [ModLoader; 5] = [
        ModLoader::Fabric,
        ModLoader::Quilt,
        ModLoader::NeoForge,
        ModLoader::Forge,
        ModLoader::Vanilla,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ModLoader::Vanilla => "Vanilla",
            ModLoader::Fabric => "Fabric",
            ModLoader::Quilt => "Quilt",
            ModLoader::NeoForge => "NeoForge",
            ModLoader::Forge => "Forge",
        }
    }

    pub fn modrinth_slug(self) -> Option<&'static str> {
        match self {
            ModLoader::Vanilla => None,
            ModLoader::Fabric => Some("fabric"),
            ModLoader::Quilt => Some("quilt"),
            ModLoader::NeoForge => Some("neoforge"),
            ModLoader::Forge => Some("forge"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Instance {
    pub name: String,
    pub mc_version: String,
    #[serde(default)]
    pub fabric: bool,
    #[serde(default)]
    pub mod_loader: Option<ModLoader>,
    #[serde(default = "d_true")]
    pub larp_client: bool,
    #[serde(default)]
    pub perf_mods: bool,
    #[serde(default = "d_true")]
    pub auto_fps_cfg: bool,
    #[serde(default)]
    pub shaders: bool,
    #[serde(default = "d_ram")]
    pub ram_mb: u32,
    #[serde(default)]
    pub preset: Preset,
    #[serde(default = "d_win_w")]
    pub win_width: u32,
    #[serde(default = "d_win_h")]
    pub win_height: u32,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default)]
    pub extra_jvm_args: String,
    #[serde(default)]
    pub auto_server: String,
    #[serde(default)]
    pub java_path_override: String,
}

impl Instance {
    pub fn loader(&self) -> ModLoader {
        self.mod_loader.unwrap_or(if self.fabric { ModLoader::Fabric } else { ModLoader::Vanilla })
    }

    pub fn set_loader(&mut self, l: ModLoader) {
        self.mod_loader = Some(l);
        self.fabric = l == ModLoader::Fabric;
    }

    pub fn dir(&self, root: &Path) -> PathBuf {
        root.join("instances").join(&self.name)
    }

    pub fn game_dir(&self, root: &Path) -> PathBuf {
        self.dir(root).join(".minecraft")
    }

    pub fn save(&self, root: &Path) -> anyhow::Result<()> {
        let d = self.dir(root);
        fs::create_dir_all(&d)?;
        fs::write(d.join("instance.json"), serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn load_all(root: &Path) -> Vec<Instance> {
        let mut out = vec![];
        if let Ok(rd) = fs::read_dir(root.join("instances")) {
            for e in rd.flatten() {
                if let Ok(s) = fs::read_to_string(e.path().join("instance.json")) {
                    if let Ok(i) = serde_json::from_str::<Instance>(&s) {
                        out.push(i);
                    }
                }
            }
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AuthMode {
    #[default]
    Offline,
    Microsoft,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct MicrosoftAccount {
    pub username: String,
    pub uuid: String,
    pub mc_access_token: String,
    pub ms_refresh_token: String,
    pub expires_at_unix: u64,
    pub client_id: String,
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Settings {
    pub username: String,
    #[serde(default)]
    pub auth_mode: AuthMode,
    #[serde(default)]
    pub azure_client_id: String,
    #[serde(default)]
    pub ms_account: Option<MicrosoftAccount>,
}

impl Settings {
    pub fn load(root: &Path) -> Self {
        fs::read_to_string(root.join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| Settings {
                username: "Player".into(),
                auth_mode: AuthMode::Offline,
                azure_client_id: String::new(),
                ms_account: None,
            })
    }

    pub fn save(&self, root: &Path) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(root.join("settings.json"), s);
        }
    }
}

pub enum Msg {
    Log(String),
    Progress(f32),
    Versions(Vec<String>),
    VersionsErr(String),
    Search(Result<Vec<crate::modrinth::Hit>, String>),
    Finished(Result<(), String>),
    GameExited(i32),
}
