use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use zip::write::FileOptions;

include!("gdrive_secrets.rs");

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct DriveConfig {
    pub client_id: String,
    pub client_secret: String,
    pub access_token: String,
    pub refresh_token: String,
    pub account_email: String,
}

impl DriveConfig {
    pub fn load(root: &Path) -> Self {
        let p = root.join("gdrive.json");
        fs::read_to_string(p)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, root: &Path) {
        let _ = fs::create_dir_all(root);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(root.join("gdrive.json"), s);
        }
    }

    pub fn is_linked(&self) -> bool {
        !self.refresh_token.is_empty() || !self.access_token.is_empty()
    }
}

#[derive(Deserialize)]
struct TokenResp {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct UserInfo {
    #[serde(default)]
    email: String,
}

/// Abre el navegador para vincular Google Drive via OAuth 2.0 loopback (127.0.0.1).
pub fn link_account(root: &Path) -> Result<DriveConfig> {
    let cid = DEFAULT_CLIENT_ID.trim();
    let csec = DEFAULT_CLIENT_SECRET.trim();
    if cid.is_empty() || csec.is_empty() {
        bail!("Falta configurar DEFAULT_CLIENT_ID / DEFAULT_CLIENT_SECRET en gdrive.rs (solo lo hace el creador del launcher una vez).");
    }

    let listener = TcpListener::bind("127.0.0.1:0").context("No se pudo abrir puerto local OAuth")?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}");
    let scope = "https://www.googleapis.com/auth/drive.file%20https://www.googleapis.com/auth/userinfo.email";

    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={cid}&redirect_uri={redirect_uri}&response_type=code&scope={scope}&access_type=offline&prompt=consent"
    );

    // Usar rundll32 en vez de `cmd /C start` para que cmd.exe no corte la URL en el primer '&'
    let _ = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &auth_url])
        .spawn();

    let (mut stream, _) = listener.accept().context("No se recibio respuesta del navegador")?;
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf)?;
    let req = String::from_utf8_lossy(&buf[..n]);

    let code = req
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|path| path.split('?').nth(1))
        .and_then(|qs| {
            qs.split('&')
                .find_map(|kv| kv.strip_prefix("code="))
                .map(|v| url_decode(v))
        });

    let html = if code.is_some() {
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<html><body style='background:#1e1e1e;color:#eee;font-family:sans-serif;text-align:center;padding-top:60px'><h2>Cuenta de Google Drive vinculada</h2><p>Ya puedes cerrar esta pestana y volver a Abyssal Launcher.</p></body></html>"
    } else {
        "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<html><body><h2>Error al vincular Google Drive</h2></body></html>"
    };
    let _ = stream.write_all(html.as_bytes());
    let _ = stream.flush();

    let code = code.context("Autorizacion cancelada o sin codigo")?;

    let tok: TokenResp = ureq::post("https://oauth2.googleapis.com/token")
        .send_form(&[
            ("code", code.as_str()),
            ("client_id", cid),
            ("client_secret", csec),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
        ])
        .context("Error al intercambiar token con Google")?
        .into_json()?;

    let email = ureq::get("https://www.googleapis.com/oauth2/v2/userinfo")
        .set("Authorization", &format!("Bearer {}", tok.access_token))
        .call()
        .ok()
        .and_then(|r| r.into_json::<UserInfo>().ok())
        .map(|u| u.email)
        .unwrap_or_else(|| "Cuenta vinculada".into());

    let cfg = DriveConfig {
        client_id: cid.to_string(),
        client_secret: csec.to_string(),
        access_token: tok.access_token,
        refresh_token: tok.refresh_token.unwrap_or_default(),
        account_email: email,
    };
    cfg.save(root);
    Ok(cfg)
}

fn ensure_access_token(root: &Path, cfg: &mut DriveConfig) -> Result<String> {
    if !cfg.refresh_token.is_empty() && !cfg.client_id.is_empty() && !cfg.client_secret.is_empty() {
        if let Ok(resp) = ureq::post("https://oauth2.googleapis.com/token")
            .send_form(&[
                ("client_id", cfg.client_id.as_str()),
                ("client_secret", cfg.client_secret.as_str()),
                ("refresh_token", cfg.refresh_token.as_str()),
                ("grant_type", "refresh_token"),
            ])
        {
            if let Ok(tok) = resp.into_json::<TokenResp>() {
                cfg.access_token = tok.access_token;
                cfg.save(root);
                return Ok(cfg.access_token.clone());
            }
        }
    }
    if cfg.access_token.is_empty() {
        bail!("No hay cuenta de Google Drive vinculada.");
    }
    Ok(cfg.access_token.clone())
}

fn zip_dir_recursive(src: &Path, base: &Path, zip: &mut zip::ZipWriter<File>) -> Result<()> {
    let opts = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let rel = path.strip_prefix(base)?.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            zip.add_directory(format!("{rel}/"), opts)?;
            zip_dir_recursive(&path, base, zip)?;
        } else if path.is_file() {
            zip.start_file(rel, opts)?;
            let mut f = File::open(&path)?;
            let mut buf = Vec::new();
            f.read_to_end(&mut buf)?;
            zip.write_all(&buf)?;
        }
    }
    Ok(())
}

/// Comprime `saves/` de la instancia y lo sube a Google Drive.
pub fn upload_worlds(root: &Path, instance_name: &str, game_dir: &Path) -> Result<String> {
    let saves_dir = game_dir.join("saves");
    if !saves_dir.exists() {
        bail!("La instancia '{instance_name}' todavia no tiene mundos en saves/.");
    }

    let mut cfg = DriveConfig::load(root);
    let token = ensure_access_token(root, &mut cfg)?;

    let safe_name: String = instance_name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let zip_name = format!("AbyssalWorlds_{safe_name}_{ts}.zip");
    let tmp_zip = root.join(&zip_name);

    {
        let file = File::create(&tmp_zip)?;
        let mut zw = zip::ZipWriter::new(file);
        zip_dir_recursive(&saves_dir, &saves_dir, &mut zw)?;
        zw.finish()?;
    }

    let zip_bytes = fs::read(&tmp_zip)?;
    let _ = fs::remove_file(&tmp_zip);

    let boundary = "abyssal_drive_boundary_7f9a";
    let meta = serde_json::json!({
        "name": zip_name,
        "mimeType": "application/zip"
    })
    .to_string();

    let mut body = Vec::with_capacity(zip_bytes.len() + 512);
    write!(
        body,
        "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: application/zip\r\n\r\n"
    )?;
    body.extend_from_slice(&zip_bytes);
    write!(body, "\r\n--{boundary}--\r\n")?;

    ureq::post("https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart")
        .set("Authorization", &format!("Bearer {token}"))
        .set("Content-Type", &format!("multipart/related; boundary={boundary}"))
        .send_bytes(&body)
        .context("Error al subir backup a Google Drive")?;

    Ok(format!("Subido a Google Drive: {zip_name} ({:.1} MB)", zip_bytes.len() as f64 / 1_048_576.0))
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
