use serde::Deserialize;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::thread;

const REPO: &str = "benj4ww/abyssal-launcher";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches('v');
    let mut parts = clean.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn spawn_check() {
    // Desactivado temporalmente para evitar bucles de reinicio cuando el Release en GitHub tiene la misma version.
}

fn check_and_update() -> anyhow::Result<()> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp: Release = ureq::get(&url)
        .set("User-Agent", "abyssal-launcher")
        .call()?
        .into_json()?;

    if parse_semver(&resp.tag_name) <= parse_semver(CURRENT_VERSION) {
        return Ok(());
    }

    let asset = resp
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("abyssal-launcher.exe"))
        .or_else(|| resp.assets.iter().find(|a| a.name.ends_with(".exe")));

    let Some(asset) = asset else {
        return Ok(());
    };

    let current_exe = std::env::current_exe()?;
    let dir = current_exe
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let marker = dir.join(".abyssal_updated_tag");
    if let Ok(last_tag) = fs::read_to_string(&marker) {
        if last_tag.trim() == resp.tag_name.trim() {
            return Ok(());
        }
    }
    let new_exe = dir.join("abyssal-launcher.new.exe");

    let mut reader = ureq::get(&asset.browser_download_url)
        .set("User-Agent", "abyssal-launcher")
        .call()?
        .into_reader();

    let mut file = fs::File::create(&new_exe)?;
    std::io::copy(&mut reader, &mut file)?;
    file.flush()?;
    drop(file);
    let _ = fs::write(&marker, resp.tag_name.trim());

    let bat = dir.join("abyssal_update.cmd");
    let script = format!(
        "@echo off\r\ntimeout /t 1 /nobreak >nul\r\nmove /Y \"{}\" \"{}\" >nul\r\nstart \"\" \"{}\"\r\ndel \"%~f0\"\r\n",
        new_exe.display(),
        current_exe.display(),
        current_exe.display()
    );
    fs::write(&bat, script)?;

    Command::new("cmd")
        .args(["/C", &bat.to_string_lossy()])
        .spawn()?;

    std::process::exit(0);
}
