use crate::config::Msg;
use anyhow::{bail, Context, Result};
use sha1::{Digest, Sha1};
use std::{
    fs,
    io::Read,
    path::Path,
    sync::{mpsc::Sender, OnceLock},
    time::Duration,
};

#[derive(Clone)]
pub struct Reporter(pub Sender<Msg>);

impl Reporter {
    pub fn log(&self, s: impl Into<String>) {
        let _ = self.0.send(Msg::Log(s.into()));
    }
    pub fn progress(&self, p: f32) {
        let _ = self.0.send(Msg::Progress(p.clamp(0.0, 1.0)));
    }
}

pub fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .user_agent("AbyssalLauncher/0.1 (rust)")
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(90))
            .build()
    })
}

pub fn get_json(url: &str) -> Result<serde_json::Value> {
    let v = agent()
        .get(url)
        .call()
        .with_context(|| format!("GET {url}"))?
        .into_json()?;
    Ok(v)
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

pub fn sha1_file(p: &Path) -> Result<String> {
    let mut f = fs::File::open(p)?;
    let mut h = Sha1::new();
    let mut buf = vec![0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

/// Descarga con reintentos y verificacion SHA1 opcional. Si el archivo ya existe y es valido, lo omite.
pub fn download(url: &str, dest: &Path, sha1: Option<&str>) -> Result<()> {
    if dest.exists() {
        match sha1 {
            Some(s) => {
                if sha1_file(dest)?.eq_ignore_ascii_case(s) {
                    return Ok(());
                }
            }
            None => return Ok(()),
        }
    }
    if let Some(p) = dest.parent() {
        fs::create_dir_all(p)?;
    }
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let tmp = dest.with_file_name(format!("{name}.part"));

    let mut last_err = None;
    for _ in 0..3 {
        let attempt = (|| -> Result<()> {
            let resp = agent().get(url).call().with_context(|| format!("GET {url}"))?;
            let mut r = resp.into_reader();
            let mut f = fs::File::create(&tmp)?;
            std::io::copy(&mut r, &mut f)?;
            if let Some(s) = sha1 {
                let got = sha1_file(&tmp)?;
                if !got.eq_ignore_ascii_case(s) {
                    bail!("SHA1 incorrecto para {url}");
                }
            }
            fs::rename(&tmp, dest)?;
            Ok(())
        })();
        match attempt {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(400));
            }
        }
    }
    let _ = fs::remove_file(&tmp);
    Err(last_err.unwrap())
}

/// Extrae un zip. Con `dll_only` solo extrae .dll (para natives antiguos).
pub fn unzip(zip_path: &Path, dest: &Path, dll_only: bool) -> Result<()> {
    let f = fs::File::open(zip_path)?;
    let mut ar = zip::ZipArchive::new(f)?;
    for i in 0..ar.len() {
        let mut entry = ar.by_index(i)?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        if dll_only {
            let n = rel.to_string_lossy().to_lowercase();
            if !n.ends_with(".dll") || n.starts_with("meta-inf") {
                continue;
            }
        }
        let out = dest.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out)?;
        } else {
            if let Some(p) = out.parent() {
                fs::create_dir_all(p)?;
            }
            let mut of = fs::File::create(&out)?;
            std::io::copy(&mut entry, &mut of)?;
        }
    }
    Ok(())
}
