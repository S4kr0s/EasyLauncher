//! Minecraft accounts: Microsoft (device-code flow → Xbox Live → XSTS →
//! Minecraft services) and offline accounts for testing.
//!
//! Microsoft login needs an Azure app registration that Mojang has approved
//! for the Minecraft API; its client id is a setting (or the
//! `EASYLAUNCHER_MS_CLIENT_ID` build-time variable).

use crate::download::{response_json, Http};
use crate::fs_util::Cache;
use crate::minecraft::LaunchAccount;
use crate::paths::Paths;
use anyhow::{anyhow, bail, Context, Result};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const BUILTIN_CLIENT_ID: Option<&str> = option_env!("EASYLAUNCHER_MS_CLIENT_ID");
const SCOPE: &str = "XboxLive.signin offline_access";
const MS: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Microsoft,
    Offline,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Minecraft UUID without dashes.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    /// Unix seconds when `access_token` expires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xuid: Option<String>,
}

/// What the UI may see (no tokens).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub active: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Accounts {
    #[serde(default)]
    pub accounts: Vec<Account>,
    #[serde(default)]
    pub active: Option<String>,
}

static ACCOUNTS: Cache<Accounts> = Cache::new();

impl Accounts {
    pub fn load(paths: &Paths) -> Result<Self> {
        ACCOUNTS.read(&paths.accounts_file(), Self::default)
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        let path = paths.accounts_file();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if path.symlink_metadata().is_ok_and(|m| m.is_symlink() || m.permissions().mode() & 0o777 != 0o600) {
                return crate::fs_util::write_json(&path, self);
            }
        }
        ACCOUNTS.save(&path, self)
    }

    pub fn upsert(&mut self, a: Account) {
        self.active = Some(a.id.clone());
        match self.accounts.iter_mut().find(|x| x.id == a.id) {
            Some(x) => *x = a,
            None => self.accounts.push(a),
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.accounts.retain(|a| a.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = self.accounts.first().map(|a| a.id.clone());
        }
    }

    pub fn info(&self) -> Vec<AccountInfo> {
        self.accounts
            .iter()
            .map(|a| AccountInfo { id: a.id.clone(), name: a.name.clone(), kind: a.kind.clone(), active: self.active.as_deref() == Some(&a.id) })
            .collect()
    }

    pub fn active(&self) -> Option<&Account> {
        let id = self.active.as_deref()?;
        self.accounts.iter().find(|a| a.id == id)
    }
}

/// Offline account with the same UUID scheme vanilla servers use in offline mode.
pub fn offline(name: &str) -> Result<Account> {
    if name.is_empty() || name.len() > 16 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        bail!("player names are 1–16 letters, digits or _");
    }
    let mut h: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    h[6] = (h[6] & 0x0f) | 0x30;
    h[8] = (h[8] & 0x3f) | 0x80;
    Ok(Account { id: hex::encode(h), name: name.into(), kind: Kind::Offline, access_token: None, refresh_token: None, expires_at: None, xuid: None })
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub device_code: String,
    pub interval: u64,
    pub expires_in: u64,
}

pub async fn ms_start(http: &Http, client_id: &str) -> Result<DeviceCode> {
    let v: Value =
        response_json(http.client()?.post(format!("{MS}/devicecode")).form(&[("client_id", client_id), ("scope", SCOPE)]).send().await?).await?;
    if let Some(e) = v.get("error_description") {
        bail!("Microsoft login: {}", e.as_str().unwrap_or_default());
    }
    Ok(DeviceCode {
        user_code: v.get("user_code").and_then(Value::as_str).context("no user_code")?.into(),
        verification_uri: v.get("verification_uri").and_then(Value::as_str).unwrap_or("https://www.microsoft.com/link").into(),
        device_code: v.get("device_code").and_then(Value::as_str).context("no device_code")?.into(),
        interval: v.get("interval").and_then(Value::as_u64).unwrap_or(5).clamp(1, 3600),
        expires_in: v.get("expires_in").and_then(Value::as_u64).unwrap_or(900),
    })
}

/// One poll of the device-code token endpoint. `Ok(None)` = player has not
/// finished signing in yet.
pub async fn ms_poll(http: &Http, client_id: &str, device_code: &str) -> Result<Option<Account>> {
    let v: Value = response_json(
        http.client()?
            .post(format!("{MS}/token"))
            .form(&[("client_id", client_id), ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"), ("device_code", device_code)])
            .send()
            .await?,
    )
    .await?;
    match v.get("error").and_then(|e| e.as_str()) {
        Some("authorization_pending") | Some("slow_down") => return Ok(None),
        Some(e) => bail!("Microsoft login failed: {}", v.get("error_description").and_then(Value::as_str).unwrap_or(e)),
        None => {}
    }
    let ms_token = v.get("access_token").and_then(Value::as_str).context("no access_token")?;
    let refresh = v.get("refresh_token").and_then(Value::as_str).map(String::from);
    Ok(Some(minecraft_login(http, ms_token, refresh).await?))
}

async fn refresh_ms(http: &Http, client_id: &str, refresh_token: &str) -> Result<Account> {
    let v: Value = response_json(
        http.client()?
            .post(format!("{MS}/token"))
            .form(&[("client_id", client_id), ("grant_type", "refresh_token"), ("refresh_token", refresh_token), ("scope", SCOPE)])
            .send()
            .await?,
    )
    .await?;
    if v.get("error").is_some() {
        bail!("your Microsoft login expired, please sign in again");
    }
    let ms_token = v.get("access_token").and_then(Value::as_str).context("no access_token")?;
    let refresh = v.get("refresh_token").and_then(Value::as_str).map(String::from).or(Some(refresh_token.to_string()));
    minecraft_login(http, ms_token, refresh).await
}

async fn post_json(http: &Http, url: &str, body: Value) -> Result<Value> {
    let r = http.client()?.post(url).header("Accept", "application/json").json(&body).send().await?;
    let status = r.status();
    let v: Value = response_json(r).await.unwrap_or(Value::Null);
    if !status.is_success() {
        if let Some(x) = v.get("XErr").and_then(|x| x.as_u64()) {
            bail!(match x {
                2148916233 => "this Microsoft account has no Xbox profile yet; sign in once at minecraft.net".to_string(),
                2148916238 => "this is a child account; it must be added to a Microsoft family".to_string(),
                _ => format!("Xbox Live refused the login (XErr {x})"),
            });
        }
        bail!("{url} returned {status}");
    }
    Ok(v)
}

async fn minecraft_login(http: &Http, ms_token: &str, refresh: Option<String>) -> Result<Account> {
    let xbl = post_json(
        http,
        "https://user.auth.xboxlive.com/user/authenticate",
        json!({"Properties":{"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":format!("d={ms_token}")},"RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"}),
    )
    .await?;
    let xbl_token = xbl.get("Token").and_then(Value::as_str).context("no Xbox token")?;
    let xsts = post_json(
        http,
        "https://xsts.auth.xboxlive.com/xsts/authorize",
        json!({"Properties":{"SandboxId":"RETAIL","UserTokens":[xbl_token]},"RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"}),
    )
    .await?;
    let xsts_token = xsts.get("Token").and_then(Value::as_str).context("no XSTS token")?;
    let user = xsts.pointer("/DisplayClaims/xui/0").context("missing Xbox user")?;
    let uhs = user.get("uhs").and_then(Value::as_str).context("no user hash")?;
    let mc = post_json(
        http,
        "https://api.minecraftservices.com/authentication/login_with_xbox",
        json!({"identityToken": format!("XBL3.0 x={uhs};{xsts_token}")}),
    )
    .await
    .context("Minecraft rejected the login (is the launcher's Azure app approved for Minecraft?)")?;
    let token = mc.get("access_token").and_then(Value::as_str).context("no Minecraft token")?.to_string();
    let expires_in = mc.get("expires_in").and_then(Value::as_i64).unwrap_or(86400);
    let profile = http.client()?.get("https://api.minecraftservices.com/minecraft/profile").bearer_auth(&token).send().await?;
    if profile.status().as_u16() == 404 {
        bail!("this Microsoft account does not own Minecraft Java Edition");
    }
    let p: Value = response_json(profile.error_for_status()?).await?;
    Ok(Account {
        id: p.get("id").and_then(Value::as_str).context("no profile id")?.into(),
        name: p.get("name").and_then(Value::as_str).unwrap_or("Player").into(),
        kind: Kind::Microsoft,
        access_token: Some(token),
        refresh_token: refresh,
        expires_at: Some(chrono::Utc::now().timestamp().checked_add(expires_in).context("invalid token lifetime")?),
        xuid: user.get("xid").and_then(Value::as_str).map(String::from),
    })
}

/// Returns launch credentials for the active account, refreshing tokens when
/// they are about to expire.
pub async fn launch_account(http: &Http, paths: &Paths, client_id: Option<&str>) -> Result<LaunchAccount> {
    let mut store = Accounts::load(paths)?;
    let a = store.active().cloned().ok_or_else(|| anyhow!("add an account first"))?;
    let a = match a.kind {
        Kind::Offline => a,
        Kind::Microsoft => {
            let fresh = a.expires_at.map(|t| t.saturating_sub(300) > chrono::Utc::now().timestamp()).unwrap_or(false);
            if fresh {
                a
            } else {
                let cid = client_id.ok_or_else(|| anyhow!("no Microsoft client id configured"))?;
                let rt = a.refresh_token.clone().ok_or_else(|| anyhow!("please sign in again"))?;
                let n = refresh_ms(http, cid, &rt).await?;
                store.upsert(n.clone());
                store.save(paths)?;
                n
            }
        }
    };
    Ok(LaunchAccount {
        name: a.name.clone(),
        uuid: a.id.clone(),
        token: a.access_token.clone().unwrap_or_else(|| "0".into()),
        user_type: if a.kind == Kind::Microsoft { "msa".into() } else { "legacy".into() },
        xuid: a.xuid.clone(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn offline_uuid_matches_vanilla() {
        // Vanilla: UUID.nameUUIDFromBytes("OfflinePlayer:Notch")
        assert_eq!(super::offline("Notch").unwrap().id, "b50ad385829d3141a2167e7d7539ba7f");
    }
}
