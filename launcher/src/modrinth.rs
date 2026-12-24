use crate::net::*;
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::{collections::HashSet, fs, path::Path};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Mod,
    Shader,
    ResourcePack,
    Modpack,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Mod, Kind::Shader, Kind::ResourcePack, Kind::Modpack];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Mod => "Mods",
            Kind::Shader => "Shaders",
            Kind::ResourcePack => "Resource packs",
            Kind::Modpack => "Modpacks",
        }
    }

    fn ptype(self) -> &'static str {
        match self {
            Kind::Mod => "mod",
            Kind::Shader => "shader",
            Kind::ResourcePack => "resourcepack",
            Kind::Modpack => "modpack",
        }
    }

    pub fn folder(self) -> &'static str {
        match self {
            Kind::Mod => "mods",
            Kind::Shader => "shaderpacks",
            Kind::ResourcePack => "resourcepacks",
            Kind::Modpack => "modpacks",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub downloads: u64,
    pub author: String,
}

pub fn search(query: &str, kind: Kind, mc: &str, loader: Option<&str>) -> Result<Vec<Hit>> {
    let mut facets = vec![format!("[\"project_type:{}\"]", kind.ptype())];
    if !mc.trim().is_empty() && kind != Kind::Modpack {
        facets.push(format!("[\"versions:{mc}\"]"));
    }
    if kind == Kind::Mod || kind == Kind::Modpack {
        if let Some(l) = loader {
            facets.push(format!("[\"categories:{l}\"]"));
        }
    }
    let f = format!("[{}]", facets.join(","));
    let v: Value = agent()
        .get("https://api.modrinth.com/v2/search")
        .query("query", query)
        .query("facets", &f)
        .query("limit", "30")
        .query("index", if query.trim().is_empty() { "downloads" } else { "relevance" })
        .call()?
        .into_json()?;
    Ok(v["hits"]
        .as_array()
        .ok_or_else(|| anyhow!("respuesta invalida de Modrinth"))?
        .iter()
        .map(|h| Hit {
            slug: h["slug"].as_str().unwrap_or("").to_string(),
            title: h["title"].as_str().unwrap_or("").to_string(),
            description: h["description"].as_str().unwrap_or("").to_string(),
            downloads: h["downloads"].as_u64().unwrap_or(0),
            author: h["author"].as_str().unwrap_or("").to_string(),
        })
        .collect())
}

/// Instala la ultima version compatible (y sus dependencias obligatorias) en la carpeta que corresponda.
pub fn install(
    slug: &str,
    kind: Kind,
    mc: &str,
    loader: Option<&str>,
    game_dir: &Path,
    visited: &mut HashSet<String>,
    rep: &Reporter,
) -> Result<String> {
    let dest = game_dir.join(kind.folder());
    fs::create_dir_all(&dest)?;
    let mut req = agent()
        .get(&format!("https://api.modrinth.com/v2/project/{slug}/version"))
        .query("game_versions", &format!("[\"{mc}\"]"));
    if kind == Kind::Mod {
        if let Some(l) = loader {
            req = req.query("loaders", &format!("[\"{l}\"]"));
        }
    }
    let v: Value = req.call()?.into_json()?;
    let arr = v.as_array().ok_or_else(|| anyhow!("respuesta invalida"))?;
    let ver = arr
        .iter()
        .find(|x| x["version_type"] == "release")
        .or_else(|| arr.first())
        .ok_or_else(|| anyhow!("sin version compatible con {mc}"))?;
    let files = ver["files"].as_array().ok_or_else(|| anyhow!("sin archivos"))?;
    let file = files
        .iter()
        .find(|f| f["primary"] == true)
        .or_else(|| files.first())
        .ok_or_else(|| anyhow!("sin archivos"))?;
    let url = file["url"].as_str().ok_or_else(|| anyhow!("sin url"))?;
    let fname = file["filename"].as_str().ok_or_else(|| anyhow!("sin nombre"))?;
    let sha1 = file.pointer("/hashes/sha1").and_then(|x| x.as_str());
    download(url, &dest.join(fname), sha1)?;

    if kind == Kind::Mod {
        for d in ver["dependencies"].as_array().into_iter().flatten() {
            if d["dependency_type"] == "required" {
                if let Some(pid) = d["project_id"].as_str() {
                    if visited.insert(pid.to_string()) {
                        match install(pid, kind, mc, loader, game_dir, visited, rep) {
                            Ok(f) => rep.log(format!("  dependencia: {f}")),
                            Err(e) => rep.log(format!("[WARN] dependencia {pid}: {e}")),
                        }
                    }
                }
            }
        }
    }
    Ok(fname.to_string())
}

/// Descarga e instala un modpack (.mrpack) de Modrinth como una nueva instancia lista para jugar.
pub fn install_modpack(slug: &str, title: &str, loader_filter: Option<&str>, root: &Path) -> Result<(crate::config::Instance, usize)> {
    let mut req = agent().get(&format!("https://api.modrinth.com/v2/project/{slug}/version"));
    if let Some(l) = loader_filter {
        req = req.query("loaders", &format!("[\"{l}\"]"));
    }
    let v: Value = req.call()?.into_json()?;
    let arr = v.as_array().ok_or_else(|| anyhow!("respuesta invalida"))?;
    let ver = arr
        .iter()
        .find(|x| x["version_type"] == "release")
        .or_else(|| arr.first())
        .ok_or_else(|| anyhow!("Este modpack no tiene version disponible para el loader elegido"))?;

    let files = ver["files"].as_array().ok_or_else(|| anyhow!("sin archivos"))?;
    let file = files
        .iter()
        .find(|f| f["primary"] == true)
        .or_else(|| files.first())
        .ok_or_else(|| anyhow!("sin archivos"))?;
    let url = file["url"].as_str().ok_or_else(|| anyhow!("sin url"))?;

    let tmp_pack = root.join(format!("_tmp_{slug}.mrpack"));
    download(url, &tmp_pack, None)?;

    let f = fs::File::open(&tmp_pack)?;
    let mut zip = zip::ZipArchive::new(f)?;
    let idx: Value = {
        let mut idx_file = zip.by_name("modrinth.index.json")?;
        let mut s = String::new();
        std::io::Read::read_to_string(&mut idx_file, &mut s)?;
        serde_json::from_str(&s)?
    };

    let mc_ver = idx
        .pointer("/dependencies/minecraft")
        .and_then(|x| x.as_str())
        .unwrap_or("1.21.1")
        .to_string();
    let detected_loader = if idx.pointer("/dependencies/neoforge").is_some() {
        crate::config::ModLoader::NeoForge
    } else if idx.pointer("/dependencies/forge").is_some() {
        crate::config::ModLoader::Forge
    } else if idx.pointer("/dependencies/quilt-loader").is_some() {
        crate::config::ModLoader::Quilt
    } else if idx.pointer("/dependencies/fabric-loader").is_some() {
        crate::config::ModLoader::Fabric
    } else {
        crate::config::ModLoader::Fabric
    };

    let safe_title: String = title
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let inst = crate::config::Instance {
        name: if safe_title.trim().is_empty() { slug.to_string() } else { safe_title },
        mc_version: mc_ver,
        fabric: detected_loader == crate::config::ModLoader::Fabric,
        mod_loader: Some(detected_loader),
        larp_client: false,
        perf_mods: false,
        auto_fps_cfg: false,
        shaders: false,
        ram_mb: 4096,
        preset: crate::config::Preset::HorizonTurbo,
        win_width: 1280,
        win_height: 720,
        fullscreen: false,
        extra_jvm_args: String::new(),
        auto_server: String::new(),
        java_path_override: String::new(),
    };
    inst.save(root)?;
    let game_dir = inst.game_dir(root);
    fs::create_dir_all(&game_dir)?;

    // Extract overrides/ and client-overrides/
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let ename = entry.name().to_string();
        let rel = ename
            .strip_prefix("overrides/")
            .or_else(|| ename.strip_prefix("client-overrides/"));
        if let Some(rel) = rel {
            if rel.is_empty() || rel.contains("..") {
                continue;
            }
            let out = game_dir.join(rel);
            if entry.is_dir() {
                let _ = fs::create_dir_all(&out);
            } else {
                if let Some(p) = out.parent() {
                    let _ = fs::create_dir_all(p);
                }
                if let Ok(mut w) = fs::File::create(&out) {
                    let _ = std::io::copy(&mut entry, &mut w);
                }
            }
        }
    }
    drop(zip);
    let _ = fs::remove_file(&tmp_pack);

    // Download all files in modrinth.index.json
    let mut count = 0usize;
    if let Some(farr) = idx["files"].as_array() {
        for item in farr {
            if item.pointer("/env/client").and_then(|x| x.as_str()) == Some("unsupported") {
                continue;
            }
            let rel_path = match item["path"].as_str() {
                Some(p) if !p.contains("..") => p,
                _ => continue,
            };
            let dl_url = match item["downloads"].as_array().and_then(|a| a.first()).and_then(|u| u.as_str()) {
                Some(u) => u,
                None => continue,
            };
            let sha1 = item.pointer("/hashes/sha1").and_then(|x| x.as_str());
            let dest = game_dir.join(rel_path);
            if let Some(p) = dest.parent() {
                let _ = fs::create_dir_all(p);
            }
            if download(dl_url, &dest, sha1).is_ok() {
                count += 1;
            }
        }
    }

    Ok((inst, count))
}
