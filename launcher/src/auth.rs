use crate::config::MicrosoftAccount;
use crate::net::agent;
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct DeviceCodeInfo {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub interval_secs: u64,
    pub expires_in_secs: u64,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn start_device_code(client_id: &str) -> Result<DeviceCodeInfo> {
    let cid = client_id.trim();
    if cid.is_empty() {
        bail!("Ingresa tu Azure Client ID primero");
    }
    let resp = agent()
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
        .send_form(&[
            ("client_id", cid),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .map_err(|e| anyhow!("Error iniciando login Microsoft: {e}"))?;

    let v: Value = resp.into_json()?;
    Ok(DeviceCodeInfo {
        device_code: v["device_code"].as_str().context("device_code")?.to_string(),
        user_code: v["user_code"].as_str().context("user_code")?.to_string(),
        verification_uri: v["verification_uri"]
            .as_str()
            .unwrap_or("https://microsoft.com/link")
            .to_string(),
        interval_secs: v["interval"].as_u64().unwrap_or(5).max(3),
        expires_in_secs: v["expires_in"].as_u64().unwrap_or(600),
    })
}

pub fn poll_device_token(client_id: &str, dc: &DeviceCodeInfo) -> Result<MicrosoftAccount> {
    let deadline = now_unix() + dc.expires_in_secs;
    let cid = client_id.trim();

    loop {
        if now_unix() >= deadline {
            bail!("El codigo de verificacion expiro. Intenta de nuevo.");
        }
        std::thread::sleep(Duration::from_secs(dc.interval_secs));

        let resp = agent()
            .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
            .send_form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", cid),
                ("device_code", &dc.device_code),
            ]);

        match resp {
            Ok(ok) => {
                let v: Value = ok.into_json()?;
                let ms_access = v["access_token"].as_str().context("ms access_token")?;
                let ms_refresh = v["refresh_token"].as_str().unwrap_or("").to_string();
                return finish_minecraft_auth(cid, ms_access, ms_refresh);
            }
            Err(ureq::Error::Status(_, r)) => {
                let err_json: Value = r.into_json().unwrap_or_default();
                let code = err_json["error"].as_str().unwrap_or("");
                match code {
                    "authorization_pending" | "slow_down" => continue,
                    "expired_token" => bail!("El codigo expiro. Inicia sesion nuevamente."),
                    "access_denied" => bail!("Acceso denegado por el usuario."),
                    _ => {
                        let desc = err_json["error_description"].as_str().unwrap_or(code);
                        bail!("Error OAuth Microsoft: {desc}");
                    }
                }
            }
            Err(e) => bail!("Error de red con Microsoft: {e}"),
        }
    }
}

pub fn refresh_account(acc: &MicrosoftAccount) -> Result<MicrosoftAccount> {
    if acc.ms_refresh_token.trim().is_empty() || acc.client_id.trim().is_empty() {
        bail!("No hay refresh token guardado. Vuelve a iniciar sesion.");
    }
    let resp = agent()
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .send_form(&[
            ("client_id", acc.client_id.trim()),
            ("refresh_token", acc.ms_refresh_token.trim()),
            ("grant_type", "refresh_token"),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .map_err(|e| anyhow!("No se pudo refrescar sesion Microsoft: {e}"))?;

    let v: Value = resp.into_json()?;
    let ms_access = v["access_token"].as_str().context("refresh access_token")?;
    let ms_refresh = v["refresh_token"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| acc.ms_refresh_token.clone());
    finish_minecraft_auth(&acc.client_id, ms_access, ms_refresh)
}

pub fn ensure_valid_account(acc: &mut MicrosoftAccount) -> Result<()> {
    if now_unix() + 300 < acc.expires_at_unix && !acc.mc_access_token.is_empty() {
        return Ok(());
    }
    *acc = refresh_account(acc)?;
    Ok(())
}

fn finish_minecraft_auth(client_id: &str, ms_access: &str, ms_refresh: String) -> Result<MicrosoftAccount> {
    // 1. Xbox Live Token
    let xbl_body = json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_access}")
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });
    let xbl: Value = agent()
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .set("Content-Type", "application/json")
        .set("Accept", "application/json")
        .send_json(xbl_body)
        .map_err(|e| anyhow!("Error Xbox Live: {e}"))?
        .into_json()?;

    let xbl_token = xbl["Token"].as_str().context("XBL Token")?;
    let uhs = xbl["DisplayClaims"]["xui"][0]["uhs"]
        .as_str()
        .context("XBL UHS")?;

    // 2. XSTS Token
    let xsts_body = json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl_token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });
    let xsts_resp = agent()
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .set("Content-Type", "application/json")
        .set("Accept", "application/json")
        .send_json(xsts_body);

    let xsts: Value = match xsts_resp {
        Ok(r) => r.into_json()?,
        Err(ureq::Error::Status(_, r)) => {
            let err: Value = r.into_json().unwrap_or_default();
            let xerr = err["XErr"].as_u64().unwrap_or(0);
            match xerr {
                2148916233 => bail!("Esta cuenta Microsoft no tiene perfil de Xbox. Abre xbox.com una vez e intenta de nuevo."),
                2148916238 => bail!("Cuenta menor de edad sin grupo familiar Xbox configurado."),
                _ => bail!("Error XSTS ({xerr}): {}", err["Message"].as_str().unwrap_or("desconocido")),
            }
        }
        Err(e) => bail!("Error conectando con XSTS: {e}"),
    };
    let xsts_token = xsts["Token"].as_str().context("XSTS Token")?;

    // 3. Minecraft Services Login
    let mc_auth_body = json!({
        "identityToken": format!("XBL3.0 x={uhs};{xsts_token}")
    });
    let mc_auth: Value = agent()
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .set("Content-Type", "application/json")
        .set("Accept", "application/json")
        .send_json(mc_auth_body)
        .map_err(|e| anyhow!("Error Minecraft Services: {e}"))?
        .into_json()?;

    let mc_token = mc_auth["access_token"].as_str().context("MC access_token")?;
    let expires_in = mc_auth["expires_in"].as_u64().unwrap_or(86400);

    // 4. Minecraft Profile (UUID + Username)
    let prof_resp = agent()
        .get("https://api.minecraftservices.com/minecraft/profile")
        .set("Authorization", &format!("Bearer {mc_token}"))
        .call();

    let prof: Value = match prof_resp {
        Ok(r) => r.into_json()?,
        Err(ureq::Error::Status(404, _)) => {
            bail!("Esta cuenta Microsoft no posee Minecraft Java Edition comprado.");
        }
        Err(e) => bail!("Error leyendo perfil de Minecraft: {e}"),
    };

    let uuid = prof["id"].as_str().context("MC profile id")?.to_string();
    let username = prof["name"].as_str().context("MC profile name")?.to_string();

    Ok(MicrosoftAccount {
        username,
        uuid,
        mc_access_token: mc_token.to_string(),
        ms_refresh_token: ms_refresh,
        expires_at_unix: now_unix() + expires_in,
        client_id: client_id.to_string(),
    })
}
