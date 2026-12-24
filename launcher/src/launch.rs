use crate::config::*;
use crate::net::*;
use anyhow::{anyhow, bail, Context, Result};
use rayon::prelude::*;
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
const ABYSSAL_CLIENT_JAR: &[u8] = include_bytes!("../../larp-mod/build/libs/abyssal-client-1.0.0.jar");

pub fn list_release_versions() -> Result<Vec<String>> {
    let m = get_json(MANIFEST)?;
    Ok(m["versions"]
        .as_array()
        .ok_or_else(|| anyhow!("manifest invalido"))?
        .iter()
        .filter(|v| v["type"] == "release")
        .filter_map(|v| v["id"].as_str().map(String::from))
        .collect())
}

struct Job {
    url: String,
    path: PathBuf,
    sha1: Option<String>,
}

fn run_jobs(jobs: &[Job], threads: usize, rep: &Reporter, base: f32, span: f32, fatal: bool) -> Result<()> {
    if jobs.is_empty() {
        rep.progress(base + span);
        return Ok(());
    }
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
    let done = AtomicUsize::new(0);
    let total = jobs.len();
    let fails: Vec<String> = pool.install(|| {
        jobs.par_iter()
            .filter_map(|j| {
                let r = download(&j.url, &j.path, j.sha1.as_deref());
                let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                if d % 20 == 0 || d == total {
                    rep.progress(base + span * d as f32 / total as f32);
                }
                r.err().map(|e| format!("{}: {e}", j.url))
            })
            .collect()
    });
    if !fails.is_empty() {
        if fatal {
            bail!("fallaron {} descargas, ej: {}", fails.len(), fails[0]);
        } else {
            rep.log(format!("[WARN] {} archivos no se pudieron descargar (ej: {})", fails.len(), fails[0]));
        }
    }
    Ok(())
}

fn rules_ok(rules: Option<&Value>) -> bool {
    let Some(arr) = rules.and_then(|r| r.as_array()) else {
        return true;
    };
    let mut allowed = false;
    for r in arr {
        let allow = r["action"].as_str() == Some("allow");
        let mut m = true;
        if let Some(os) = r.get("os") {
            if let Some(n) = os.get("name").and_then(|x| x.as_str()) {
                if n != "windows" {
                    m = false;
                }
            }
            if let Some(a) = os.get("arch").and_then(|x| x.as_str()) {
                if a == "x86" {
                    m = false;
                }
            }
        }
        if r.get("features").is_some() {
            m = false;
        }
        if m {
            allowed = allow;
        }
    }
    allowed
}

fn maven_path(name: &str) -> String {
    let name = name.split('@').next().unwrap_or(name);
    let p: Vec<&str> = name.split(':').collect();
    let (g, a, v) = (p[0], p[1], p[2]);
    let file = if p.len() > 3 {
        format!("{a}-{v}-{}.jar", p[3])
    } else {
        format!("{a}-{v}.jar")
    };
    format!("{}/{a}/{v}/{file}", g.replace('.', "/"))
}

fn collect_args(v: &Value, key: &str, out: &mut Vec<String>) {
    let Some(arr) = v.pointer(&format!("/arguments/{key}")).and_then(|a| a.as_array()) else {
        return;
    };
    for a in arr {
        if let Some(s) = a.as_str() {
            out.push(s.to_string());
        } else if rules_ok(a.get("rules")) {
            match &a["value"] {
                Value::String(s) => out.push(s.clone()),
                Value::Array(l) => out.extend(l.iter().filter_map(|x| x.as_str().map(String::from))),
                _ => {}
            }
        }
    }
}

fn offline_uuid(name: &str) -> String {
    let mut b = md5::compute(format!("OfflinePlayer:{name}")).0;
    b[6] = (b[6] & 0x0f) | 0x30;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex(&b);
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

fn ensure_java(root: &Path, major: u32, rep: &Reporter) -> Result<PathBuf> {
    let rt = root.join("runtimes");
    let dir = rt.join(format!("java-{major}"));
    let exe = dir.join("bin").join("java.exe");
    if exe.exists() {
        return Ok(exe);
    }
    rep.log(format!("Descargando Java {major} (Temurin)..."));
    fs::create_dir_all(&rt)?;
    let zip_path = rt.join(format!("java-{major}.zip"));
    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/{major}/ga/windows/x64/jre/hotspot/normal/eclipse"
    );
    download(&url, &zip_path, None)?;
    let tmp = rt.join(format!("java-{major}.tmp"));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    unzip(&zip_path, &tmp, false)?;
    let inner = fs::read_dir(&tmp)?
        .flatten()
        .find(|e| e.path().is_dir())
        .ok_or_else(|| anyhow!("zip de Java vacio"))?
        .path();
    let _ = fs::remove_dir_all(&dir);
    fs::rename(&inner, &dir)?;
    let _ = fs::remove_dir_all(&tmp);
    let _ = fs::remove_file(&zip_path);
    if !exe.exists() {
        bail!("no se encontro java.exe tras instalar el runtime");
    }
    Ok(exe)
}

/// Descarga la ultima version estable de un proyecto de Modrinth compatible.
fn install_modrinth(slug: &str, mc: &str, loader: Option<&str>, dest_dir: &Path) -> Result<String> {
    let mut req = agent()
        .get(&format!("https://api.modrinth.com/v2/project/{slug}/version"))
        .query("game_versions", &format!("[\"{mc}\"]"));
    if let Some(l) = loader {
        req = req.query("loaders", &format!("[\"{l}\"]"));
    }
    let v: Value = req.call()?.into_json()?;
    let arr = v.as_array().ok_or_else(|| anyhow!("respuesta invalida"))?;
    let ver = arr
        .iter()
        .find(|x| x["version_type"] == "release")
        .or_else(|| arr.first())
        .ok_or_else(|| anyhow!("sin version para {mc}"))?;
    let files = ver["files"].as_array().ok_or_else(|| anyhow!("sin archivos"))?;
    let file = files
        .iter()
        .find(|f| f["primary"] == true)
        .or_else(|| files.first())
        .ok_or_else(|| anyhow!("sin archivos"))?;
    let url = file["url"].as_str().ok_or_else(|| anyhow!("sin url"))?;
    let fname = file["filename"].as_str().ok_or_else(|| anyhow!("sin nombre"))?;
    let sha1 = file.pointer("/hashes/sha1").and_then(|x| x.as_str());
    download(url, &dest_dir.join(fname), sha1)?;
    Ok(fname.to_string())
}

const PERF_MODS: &[&str] = &[
    "fabric-api",
    "sodium",
    "lithium",
    "ferrite-core",
    "entityculling",
    "immediatelyfast",
    "modernfix",
    "moreculling",
    "dynamic-fps",
    "noisium",
    "badoptimizations",
    "threadtweak",
    "cull-leaves",
    "scalablelux",
    "sodium-extra",
    "reeses-sodium-options",
    "e4mc",
];

fn patch_option(lines: &mut Vec<String>, key: &str, val: &str) {
    let prefix = format!("{key}:");
    if let Some(line) = lines.iter_mut().find(|l| l.starts_with(&prefix)) {
        *line = format!("{key}:{val}");
    } else {
        lines.push(format!("{key}:{val}"));
    }
}

/// Escribe y ajusta configs de maximo rendimiento (VSync OFF, mipmap 0, sin sombras/AO/nubes, Sodium & ImmediatelyFast).
fn tune_options(game_dir: &Path, force_fps: bool, rep: &Reporter) {
    let p = game_dir.join("options.txt");
    if !p.exists() {
        let opts = "onboardAccessibility:false\nrenderDistance:6\nsimulationDistance:5\ngraphicsMode:0\nmaxFps:260\nenableVsync:false\nparticles:2\nentityShadows:false\nao:false\nbiomeBlendRadius:0\nrenderClouds:\"false\"\nmipmapLevels:0\nentityDistanceScaling:0.6\nshowAutosaveIndicator:false\n";
        if fs::write(&p, opts).is_ok() {
            rep.log("Ajustes de FPS aplicados (distancia 6, VSync OFF, mipmap 0)");
        }
    } else if force_fps {
        if let Ok(raw) = fs::read_to_string(&p) {
            let mut lines: Vec<String> = raw.lines().map(String::from).collect();
            patch_option(&mut lines, "enableVsync", "false");
            patch_option(&mut lines, "maxFps", "260");
            patch_option(&mut lines, "graphicsMode", "0");
            patch_option(&mut lines, "ao", "false");
            patch_option(&mut lines, "entityShadows", "false");
            patch_option(&mut lines, "biomeBlendRadius", "0");
            patch_option(&mut lines, "mipmapLevels", "0");
            patch_option(&mut lines, "renderClouds", "\"false\"");
            patch_option(&mut lines, "particles", "2");
            patch_option(&mut lines, "entityDistanceScaling", "0.6");
            patch_option(&mut lines, "simulationDistance", "5");
            let _ = fs::write(&p, lines.join("\n") + "\n");
            rep.log("options.txt optimizado al maximo (VSync OFF, AO OFF, nubes OFF, mipmap 0)");
        }
    }

    let cfg_dir = game_dir.join("config");
    let _ = fs::create_dir_all(&cfg_dir);

    let sodium_cfg = cfg_dir.join("sodium-options.json");
    if force_fps || !sodium_cfg.exists() {
        let s = r#"{
  "quality": {
    "weather_quality": "FAST",
    "leaves_quality": "FAST",
    "enable_vignette": false
  },
  "advanced": {
    "enable_memory_tracing": false,
    "use_advanced_staging_buffers": true,
    "cpu_render_ahead_limit": 2
  },
  "performance": {
    "chunk_builder_threads": 0,
    "chunk_build_defer_mode": "ALWAYS",
    "animate_only_visible_textures": true,
    "use_entity_culling": true,
    "use_fog_occlusion": true,
    "use_block_face_culling": true,
    "use_compact_vertex_format": true,
    "use_no_error_g_l_context": true
  }
}"#;
        let _ = fs::write(sodium_cfg, s);
    }

    let if_cfg = cfg_dir.join("immediatelyfast.json");
    if force_fps || !if_cfg.exists() {
        let s = r#"{
  "font_atlas_resizing": true,
  "map_atlas_generation": true,
  "hud_batching": true,
  "fast_text_lookup": true,
  "fast_buffer_upload": true,
  "experimental_screen_batching": true
}"#;
        let _ = fs::write(if_cfg, s);
    }

    let ec_cfg = cfg_dir.join("entityculling.json");
    if force_fps || !ec_cfg.exists() {
        let s = r#"{
  "configVersion": 7,
  "renderNametagsThroughWalls": false,
  "tracingDistance": 64,
  "sleepDelay": 10,
  "hitboxLimit": 50,
  "skipMarkerArmorStands": true,
  "tickCulling": true
}"#;
        let _ = fs::write(ec_cfg, s);
    }
}

fn install_mods(inst: &Instance, game_dir: &Path, rep: &Reporter) {
    let mods_dir = game_dir.join("mods");
    let _ = fs::create_dir_all(&mods_dir);
    let mut list: Vec<&str> = PERF_MODS.to_vec();
    if inst.shaders {
        list.push("iris");
    }
    let mut visited = std::collections::HashSet::new();
    for (i, slug) in list.iter().enumerate() {
        match crate::modrinth::install(
            slug,
            crate::modrinth::Kind::Mod,
            &inst.mc_version,
            Some("fabric"),
            game_dir,
            &mut visited,
            rep,
        ) {
            Ok(f) => rep.log(format!("  mod {slug}: {f}")),
            Err(e) => rep.log(format!("[WARN] mod {slug} omitido: {e}")),
        }
        rep.progress(0.88 + 0.08 * (i + 1) as f32 / list.len() as f32);
    }
    if inst.shaders {
        let sp_dir = game_dir.join("shaderpacks");
        let _ = fs::create_dir_all(&sp_dir);
        match install_modrinth("complementary-reimagined", &inst.mc_version, None, &sp_dir) {
            Ok(f) => {
                rep.log(format!("  shader pack: {f}"));
                let cfg = game_dir.join("config");
                let _ = fs::create_dir_all(&cfg);
                let props = cfg.join("iris.properties");
                if !props.exists() {
                    let _ = fs::write(props, format!("enableShaders=true\nshaderPack={f}\n"));
                }
            }
            Err(e) => rep.log(format!("[WARN] shader pack omitido: {e}")),
        }
    }
}

pub struct LaunchAccount {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
}

impl LaunchAccount {
    pub fn offline(username: &str) -> Self {
        Self {
            username: username.to_string(),
            uuid: offline_uuid(username),
            access_token: "0".to_string(),
            user_type: "legacy".to_string(),
        }
    }
}

pub fn install_and_launch(root: &Path, inst: &Instance, acc: &LaunchAccount, rep: &Reporter) -> Result<()> {
    let mc = inst.mc_version.as_str();
    let game_dir = inst.game_dir(root);
    fs::create_dir_all(&game_dir)?;

    // 1) Version JSON + client jar
    rep.log(format!("Resolviendo Minecraft {mc}..."));
    let manifest = get_json(MANIFEST)?;
    let entry = manifest["versions"]
        .as_array()
        .and_then(|a| a.iter().find(|v| v["id"] == mc))
        .ok_or_else(|| anyhow!("version {mc} no existe"))?;
    let vdir = root.join("versions").join(mc);
    let vjson_path = vdir.join(format!("{mc}.json"));
    download(
        entry["url"].as_str().context("url")?,
        &vjson_path,
        entry["sha1"].as_str(),
    )?;
    let vj: Value = serde_json::from_str(&fs::read_to_string(&vjson_path)?)?;

    let client = &vj["downloads"]["client"];
    let client_jar = vdir.join(format!("{mc}.jar"));
    download(client["url"].as_str().context("client url")?, &client_jar, client["sha1"].as_str())?;
    rep.progress(0.04);

    // 2) Fabric (opcional)
    let mut fabric: Option<Value> = None;
    match inst.loader() {
        ModLoader::Fabric => {
            rep.log("Instalando Fabric Loader...");
            let loaders = get_json(&format!("https://meta.fabricmc.net/v2/versions/loader/{mc}"))?;
            let arr = loaders.as_array().ok_or_else(|| anyhow!("Fabric no soporta {mc}"))?;
            let pick = arr
                .iter()
                .find(|l| l["loader"]["stable"] == true)
                .or_else(|| arr.first())
                .ok_or_else(|| anyhow!("Fabric no soporta {mc}"))?;
            let lv = pick["loader"]["version"].as_str().context("loader version")?;
            rep.log(format!("  Fabric loader {lv}"));
            fabric = Some(get_json(&format!(
                "https://meta.fabricmc.net/v2/versions/loader/{mc}/{lv}/profile/json"
            ))?);
        }
        ModLoader::Quilt => {
            rep.log("Instalando Quilt Loader...");
            let loaders = get_json(&format!("https://meta.quiltmc.org/v3/versions/loader/{mc}"))?;
            let arr = loaders.as_array().ok_or_else(|| anyhow!("Quilt no soporta {mc}"))?;
            let pick = arr.first().ok_or_else(|| anyhow!("Quilt no soporta {mc}"))?;
            let lv = pick["loader"]["version"].as_str().context("quilt loader version")?;
            rep.log(format!("  Quilt loader {lv}"));
            fabric = Some(get_json(&format!(
                "https://meta.quiltmc.org/v3/versions/loader/{mc}/{lv}/profile/json"
            ))?);
        }
        ModLoader::NeoForge | ModLoader::Forge => {
            rep.log(format!(
                "[INFO] {} seleccionado: los mods/modpacks se descargan en mods/, pero el arranque directo usa Vanilla/Fabric hasta instalar el perfil {}.",
                inst.loader().label(),
                inst.loader().label()
            ));
        }
        ModLoader::Vanilla => {}
    }

    // 3) Librerias
    rep.log("Descargando librerias...");
    let libs_root = root.join("libraries");
    let natives_dir = vdir.join("natives");
    let _ = fs::create_dir_all(&natives_dir);
    let mut jobs: Vec<Job> = vec![];
    let mut natives_jars: Vec<PathBuf> = vec![];
    let mut classpath: Vec<PathBuf> = vec![];

    let mut add_lib = |path: PathBuf, url: String, sha1: Option<String>, cp: bool, jobs: &mut Vec<Job>| {
        if cp && !classpath.contains(&path) {
            classpath.push(path.clone());
        }
        jobs.push(Job { url, path, sha1 });
    };

    // Fabric primero para que gane en el classpath
    if let Some(f) = &fabric {
        for lib in f["libraries"].as_array().into_iter().flatten() {
            let name = lib["name"].as_str().unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let base = lib["url"].as_str().unwrap_or("https://maven.fabricmc.net/");
            let rel = maven_path(name);
            let url = format!("{}{}", if base.ends_with('/') { base.to_string() } else { format!("{base}/") }, rel);
            add_lib(
                libs_root.join(&rel),
                url,
                lib["sha1"].as_str().map(String::from),
                true,
                &mut jobs,
            );
        }
    }
    for lib in vj["libraries"].as_array().into_iter().flatten() {
        if !rules_ok(lib.get("rules")) {
            continue;
        }
        if let Some(art) = lib.pointer("/downloads/artifact") {
            if let (Some(p), Some(u)) = (art["path"].as_str(), art["url"].as_str()) {
                add_lib(libs_root.join(p), u.to_string(), art["sha1"].as_str().map(String::from), true, &mut jobs);
            }
        }
        if let Some(nat) = lib.pointer("/natives/windows").and_then(|n| n.as_str()) {
            let key = nat.replace("${arch}", "64");
            if let Some(c) = lib.pointer(&format!("/downloads/classifiers/{key}")) {
                if let (Some(p), Some(u)) = (c["path"].as_str(), c["url"].as_str()) {
                    let path = libs_root.join(p);
                    natives_jars.push(path.clone());
                    add_lib(path, u.to_string(), c["sha1"].as_str().map(String::from), false, &mut jobs);
                }
            }
        }
    }
    run_jobs(&jobs, 12, rep, 0.04, 0.20, true)?;
    for nj in &natives_jars {
        let _ = unzip(nj, &natives_dir, true);
    }

    // 4) Assets
    rep.log("Descargando assets (sonidos, idiomas)...");
    let ai = &vj["assetIndex"];
    let ai_id = ai["id"].as_str().context("assetIndex id")?;
    let assets_root = root.join("assets");
    let idx_path = assets_root.join("indexes").join(format!("{ai_id}.json"));
    download(ai["url"].as_str().context("assetIndex url")?, &idx_path, ai["sha1"].as_str())?;
    let idx: Value = serde_json::from_str(&fs::read_to_string(&idx_path)?)?;
    let mut ajobs = vec![];
    if let Some(objs) = idx["objects"].as_object() {
        for (_, o) in objs {
            if let Some(h) = o["hash"].as_str() {
                let p2 = &h[..2];
                ajobs.push(Job {
                    url: format!("https://resources.download.minecraft.net/{p2}/{h}"),
                    path: assets_root.join("objects").join(p2).join(h),
                    sha1: None,
                });
            }
        }
    }
    run_jobs(&ajobs, 24, rep, 0.24, 0.60, false)?;

    // 5) Java
    let java_major = vj
        .pointer("/javaVersion/majorVersion")
        .and_then(|x| x.as_u64())
        .unwrap_or(8) as u32;
    let java = ensure_java(root, java_major, rep)?;
    rep.progress(0.87);

    // 6) Mods de rendimiento + shaders + Abyssal Client
    let mods_dir = game_dir.join("mods");
    // krypton rompe la conexion con e4mc ("Desconectado" al entrar a un mundo) y
    // fastquit deja servidores integrados vivos que bloquean los mundos: se eliminan siempre.
    if let Ok(rd) = fs::read_dir(&mods_dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if n.starts_with("krypton-") || n.starts_with("fastquit-") {
                let _ = fs::remove_file(e.path());
                rep.log(format!("Eliminado mod conflictivo: {n}"));
            }
        }
    }
    let abyssal_jar = mods_dir.join("abyssal-client-1.0.0.jar");
    let abyssal_compat = inst.fabric && (inst.mc_version == "1.21.1" || inst.mc_version == "1.21");
    if abyssal_compat && inst.larp_client {
        let _ = fs::create_dir_all(&mods_dir);
        if fs::write(&abyssal_jar, ABYSSAL_CLIENT_JAR).is_ok() {
            rep.log("Abyssal Client integrado en mods/abyssal-client-1.0.0.jar");
        }
        // Limpiar mods pesados/conflictivos previos (larp-client viejo, zoomify, c2me, exordium)
        if let Ok(rd) = fs::read_dir(&mods_dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if n.starts_with("larp-client-")
                    || n.starts_with("zoomify-")
                    || n.starts_with("c2me-")
                    || n.starts_with("exordium-")
                {
                    let _ = fs::remove_file(e.path());
                }
            }
        }
    } else if abyssal_jar.exists() {
        let _ = fs::remove_file(&abyssal_jar);
    }

    if inst.fabric && inst.perf_mods {
        rep.log("Instalando mods de rendimiento (Modrinth)...");
        install_mods(inst, &game_dir, rep);
    } else if abyssal_compat && inst.larp_client {
        let _ = fs::create_dir_all(&mods_dir);
        let mut visited = std::collections::HashSet::new();
        match crate::modrinth::install(
            "fabric-api",
            crate::modrinth::Kind::Mod,
            &inst.mc_version,
            Some("fabric"),
            &game_dir,
            &mut visited,
            rep,
        ) {
            Ok(f) => rep.log(format!("  fabric-api: {f}")),
            Err(e) => rep.log(format!("[WARN] fabric-api: {e}")),
        }
    }
    rep.progress(0.97);
    tune_options(&game_dir, inst.auto_fps_cfg, rep);

    // 7) Argumentos
    classpath.push(client_jar.clone());
    let cp = classpath
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(";");

    let mut jvm_args: Vec<String> = vec![];
    let mut game_args: Vec<String> = vec![];
    if vj.get("arguments").is_some() {
        collect_args(&vj, "jvm", &mut jvm_args);
        collect_args(&vj, "game", &mut game_args);
    } else {
        jvm_args = vec!["-Djava.library.path=${natives_directory}".into(), "-cp".into(), "${classpath}".into()];
        if let Some(s) = vj["minecraftArguments"].as_str() {
            game_args = s.split_whitespace().map(String::from).collect();
        }
    }
    if let Some(f) = &fabric {
        collect_args(f, "jvm", &mut jvm_args);
        collect_args(f, "game", &mut game_args);
    }
    let main_class = fabric
        .as_ref()
        .and_then(|f| f["mainClass"].as_str())
        .or_else(|| vj["mainClass"].as_str())
        .context("mainClass")?
        .to_string();

    let subs: Vec<(&str, String)> = vec![
        ("${auth_player_name}", acc.username.clone()),
        ("${version_name}", mc.to_string()),
        ("${game_directory}", game_dir.to_string_lossy().to_string()),
        ("${assets_root}", assets_root.to_string_lossy().to_string()),
        ("${assets_index_name}", ai_id.to_string()),
        ("${auth_uuid}", acc.uuid.clone()),
        ("${auth_access_token}", acc.access_token.clone()),
        ("${clientid}", "0".into()),
        ("${auth_xuid}", "0".into()),
        ("${user_type}", acc.user_type.clone()),
        ("${version_type}", "AbyssalLauncher".into()),
        ("${natives_directory}", natives_dir.to_string_lossy().to_string()),
        ("${launcher_name}", "AbyssalLauncher".into()),
        ("${launcher_version}", "0.1".into()),
        ("${classpath}", cp),
        ("${library_directory}", libs_root.to_string_lossy().to_string()),
        ("${classpath_separator}", ";".into()),
        ("${user_properties}", "{}".into()),
        ("${game_assets}", assets_root.to_string_lossy().to_string()),
    ];
    let apply = |s: &str| -> String {
        let mut o = s.to_string();
        for (k, v) in &subs {
            o = o.replace(k, v);
        }
        o
    };

    let java_bin = if !inst.java_path_override.trim().is_empty() && Path::new(inst.java_path_override.trim()).exists() {
        PathBuf::from(inst.java_path_override.trim())
    } else {
        java
    };
    let mut cmd = Command::new(&java_bin);
    cmd.arg(format!("-Xmx{}M", inst.ram_mb));
    cmd.arg(format!("-Xms{}M", (inst.ram_mb / 2).max(512)));
    for f in inst.preset.jvm_flags(java_major) {
        cmd.arg(f);
    }
    for tok in inst.extra_jvm_args.split_whitespace() {
        cmd.arg(tok);
    }
    for a in &jvm_args {
        cmd.arg(apply(a));
    }
    cmd.arg(&main_class);
    for a in &game_args {
        cmd.arg(apply(a));
    }
    if inst.win_width > 0 && inst.win_height > 0 {
        cmd.arg("--width").arg(inst.win_width.to_string());
        cmd.arg("--height").arg(inst.win_height.to_string());
    }
    if inst.fullscreen {
        cmd.arg("--fullscreen");
    }
    if !inst.auto_server.trim().is_empty() {
        cmd.arg("--quickPlayMultiplayer").arg(inst.auto_server.trim());
    }
    cmd.current_dir(&game_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW | ABOVE_NORMAL_PRIORITY_CLASS);

    rep.log(format!(
        "Lanzando Minecraft {mc} como '{}' ({}, RAM {} MB)...",
        acc.username,
        if acc.user_type == "msa" { "Premium" } else { "Offline" },
        inst.ram_mb
    ));
    let mut child = cmd.spawn().context("no se pudo iniciar Java")?;
    rep.progress(1.0);

    let so = child.stdout.take();
    let se = child.stderr.take();
    for stream in [so.map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), se.map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)]
        .into_iter()
        .flatten()
    {
        let r = rep.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(|l| l.ok()) {
                r.log(line);
            }
        });
    }
    let r = rep.clone();
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        let _ = r.0.send(Msg::GameExited(code));
    });
    Ok(())
}
