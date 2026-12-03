use crate::net::*;
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::{collections::HashSet, fs, path::Path};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Mod,
    Shader,
    ResourcePack,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Mod, Kind::Shader, Kind::ResourcePack];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Mod => "Mods",
            Kind::Shader => "Shaders",
            Kind::ResourcePack => "Resource packs",
        }
    }

    fn ptype(self) -> &'static str {
        match self {
            Kind::Mod => "mod",
            Kind::Shader => "shader",
            Kind::ResourcePack => "resourcepack",
        }
    }

    pub fn folder(self) -> &'static str {
        match self {
            Kind::Mod => "mods",
            Kind::Shader => "shaderpacks",
            Kind::ResourcePack => "resourcepacks",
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
    let mut facets = vec![
        format!("[\"versions:{mc}\"]"),
        format!("[\"project_type:{}\"]", kind.ptype()),
    ];
    if kind == Kind::Mod {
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
