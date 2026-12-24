use crate::config::{Instance, Preset};
use crate::net::agent;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

const PREFIX: &str = "ABYSSAL-PACK:";

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ModpackPayload {
    pub name: String,
    pub mc_version: String,
    pub fabric: bool,
    pub larp_client: bool,
    pub perf_mods: bool,
    pub auto_fps_cfg: bool,
    pub shaders: bool,
    pub ram_mb: u32,
    #[serde(default)]
    pub modrinth_versions: Vec<String>,
    #[serde(default)]
    pub mods: Vec<String>,
}

fn sha1_hex(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let mut h = Sha1::new();
    h.update(&bytes);
    Some(format!("{:x}", h.finalize()))
}

pub fn export_code(inst: &Instance, game_dir: &Path) -> Result<String> {
    let mut mods = Vec::new();
    let mut hashes = Vec::new();
    let mods_dir = game_dir.join("mods");
    if let Ok(entries) = fs::read_dir(&mods_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("jar") {
                if let Some(fname) = p.file_name().and_then(|s| s.to_str()) {
                    if fname != "abyssal-client-1.0.0.jar" {
                        mods.push(fname.to_string());
                        if let Some(h) = sha1_hex(&p) {
                            hashes.push(h);
                        }
                    }
                }
            }
        }
    }
    mods.sort();

    // Resolve installed .jar hashes to real Modrinth version IDs so friends download them automatically
    let mut modrinth_versions = Vec::new();
    if !hashes.is_empty() {
        let req_body = serde_json::json!({
            "hashes": hashes,
            "algorithm": "sha1"
        });
        if let Ok(resp) = agent()
            .post("https://api.modrinth.com/v2/version_files")
            .send_json(req_body)
        {
            if let Ok(map) = resp.into_json::<HashMap<String, serde_json::Value>>() {
                for v in map.values() {
                    if let Some(id) = v["id"].as_str() {
                        modrinth_versions.push(id.to_string());
                    }
                }
            }
        }
    }
    modrinth_versions.sort();
    modrinth_versions.dedup();

    let payload = ModpackPayload {
        name: inst.name.clone(),
        mc_version: inst.mc_version.clone(),
        fabric: inst.fabric,
        larp_client: inst.larp_client,
        perf_mods: inst.perf_mods,
        auto_fps_cfg: inst.auto_fps_cfg,
        shaders: inst.shaders,
        ram_mb: inst.ram_mb,
        modrinth_versions,
        mods: if hashes.is_empty() { mods } else { vec![] },
    };

    let json = serde_json::to_vec(&payload)?;
    Ok(format!("{}{}", PREFIX, b64_encode(&json)))
}

pub fn import_and_install(root: &Path, raw: &str) -> Result<(Instance, usize)> {
    let trimmed = raw.trim();
    let b64 = trimmed
        .strip_prefix(PREFIX)
        .context("El codigo debe empezar con ABYSSAL-PACK:")?;
    let bytes = b64_decode(b64).context("Codigo de modpack invalido (base64)")?;
    let payload: ModpackPayload =
        serde_json::from_slice(&bytes).context("Codigo de modpack corrupto")?;

    if payload.name.trim().is_empty() || payload.mc_version.trim().is_empty() {
        bail!("El modpack no tiene nombre o version valida");
    }

    let inst = Instance {
        name: payload.name,
        mc_version: payload.mc_version,
        fabric: payload.fabric,
        mod_loader: None,
        larp_client: payload.larp_client,
        perf_mods: payload.perf_mods,
        auto_fps_cfg: payload.auto_fps_cfg,
        shaders: payload.shaders,
        ram_mb: payload.ram_mb.clamp(1024, 16384),
        preset: Preset::HorizonTurbo,
        win_width: 1280,
        win_height: 720,
        fullscreen: false,
        extra_jvm_args: String::new(),
        auto_server: String::new(),
        java_path_override: String::new(),
    };
    inst.save(root)?;

    let mods_dir = inst.game_dir(root).join("mods");
    fs::create_dir_all(&mods_dir)?;

    let mut downloaded = 0usize;
    if !payload.modrinth_versions.is_empty() {
        let ids_json = serde_json::to_string(&payload.modrinth_versions)?;
        let versions: Vec<serde_json::Value> = agent()
            .get("https://api.modrinth.com/v2/versions")
            .query("ids", &ids_json)
            .call()?
            .into_json()?;

        for ver in versions {
            if let Some(files) = ver["files"].as_array() {
                let primary = files
                    .iter()
                    .find(|f| f["primary"].as_bool().unwrap_or(false))
                    .or_else(|| files.first());
                if let Some(f) = primary {
                    if let (Some(url), Some(fname)) = (f["url"].as_str(), f["filename"].as_str()) {
                        let dest = mods_dir.join(fname);
                        if !dest.exists() {
                            if let Ok(r) = agent().get(url).call() {
                                let mut reader = r.into_reader();
                                if let Ok(mut out) = fs::File::create(&dest) {
                                    if std::io::copy(&mut reader, &mut out).is_ok() {
                                        downloaded += 1;
                                    }
                                }
                            }
                        } else {
                            downloaded += 1;
                        }
                    }
                }
            }
        }
    }

    Ok((inst, downloaded))
}

const B64_CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_CHARS[((n >> 18) & 63) as usize] as char);
        out.push(B64_CHARS[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_CHARS[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(B64_CHARS[(n & 63) as usize] as char);
        }
    }
    out
}

fn b64_decode(input: &str) -> Result<Vec<u8>> {
    let mut vals = Vec::with_capacity(input.len());
    for b in input.bytes() {
        if b == b'=' {
            continue;
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => bail!("Caracter invalido en base64"),
        };
        vals.push(v);
    }
    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    for chunk in vals.chunks(4) {
        if chunk.len() < 2 {
            break;
        }
        let n = ((chunk[0] as u32) << 18)
            | ((chunk[1] as u32) << 12)
            | (if chunk.len() > 2 { (chunk[2] as u32) << 6 } else { 0 })
            | (if chunk.len() > 3 { chunk[3] as u32 } else { 0 });
        out.push(((n >> 16) & 255) as u8);
        if chunk.len() > 2 {
            out.push(((n >> 8) & 255) as u8);
        }
        if chunk.len() > 3 {
            out.push((n & 255) as u8);
        }
    }
    Ok(out)
}
