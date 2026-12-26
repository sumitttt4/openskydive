//! Public-client sign-in. Only opaque account references cross the webview boundary.
use aes_gcm::{
    aead::{rand_core::RngCore, Aead, OsRng},
    Aes256Gcm, KeyInit, Nonce,
};
use anyhow::{anyhow, bail, ensure, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use futures_util::StreamExt;
use once_cell::sync::Lazy;
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use uuid::Uuid;

const AUTH: &str = "https://auth.openai.com";
const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const API: &str = "https://api.openai.com/v1";
const DIRECT: &str = "chatgpt.tokens.use.direct";
static LOCK: Lazy<tokio::sync::Mutex<()>> = Lazy::new(|| tokio::sync::Mutex::new(()));

fn client(seconds: u64) -> Result<Client> {
    Ok(Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(seconds))
        .build()?)
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn random() -> String {
    let mut bytes = [0; 32];
    OsRng.fill_bytes(&mut bytes);
    B64.encode(bytes)
}
fn dir() -> Result<PathBuf> {
    let path = directories::ProjectDirs::from("", "OpenSkydive", "OpenSkydive")
        .ok_or_else(|| anyhow!("No app directory"))?
        .data_local_dir()
        .join("connections");
    std::fs::create_dir_all(&path)?;
    Ok(path)
}
fn host_id() -> Result<String> {
    let path = dir()?.join("host");
    if !path.exists() {
        let mut f = tempfile::NamedTempFile::new_in(dir()?)?;
        f.write_all(Uuid::new_v4().to_string().as_bytes())?;
        f.persist_noclobber(&path)?;
    }
    Ok(format!(
        "urn:uuid:{}",
        Uuid::parse_str(&std::fs::read_to_string(path)?)?
    ))
}
#[derive(Serialize, Deserialize, Default)]
struct Secret {
    provider: String,
    client_id: String,
    subject: String,
    id_token: String,
    access: String,
    refresh: String,
    scope: String,
    expires: u64,
}
fn path(id: &str) -> Result<PathBuf> {
    let uuid = Uuid::parse_str(
        id.strip_prefix("oauth:")
            .ok_or_else(|| anyhow!("Reconnect account"))?,
    )?;
    Ok(dir()?.join(format!("{uuid}.bin")))
}
#[cfg(windows)]
fn vault(create: bool) -> Result<Aes256Gcm> {
    // OAuth and settings can initialize concurrently on first use.
    static INIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _lock = INIT.lock().map_err(|_| anyhow!("Credential lock unavailable"))?;
    let entry = keyring::Entry::new("OpenSkydive.OAuth", "local-encryption-key")?;
    let key = match entry.get_password() {
        Ok(s) => s,
        Err(keyring::Error::NoEntry) if create => {
            let s = random();
            entry.set_password(&s)?;
            s
        }
        _ => bail!("Windows Credential Manager is unavailable. Reconnect the account."),
    };
    Aes256Gcm::new_from_slice(&B64.decode(key)?).map_err(|_| anyhow!("Invalid credential key"))
}
#[cfg(not(windows))]
fn vault(_: bool) -> Result<Aes256Gcm> {
    bail!("Browser sign-in requires the Windows desktop app.")
}
const SETTINGS_AAD: &[u8] = b"OpenSkydive/settings/v1";
pub(crate) fn seal_settings(json: &str) -> Result<String> {
    seal(&vault(true)?, json)
}
fn seal(key: &Aes256Gcm, json: &str) -> Result<String> {
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let ciphertext = key.encrypt(Nonce::from_slice(&nonce), aes_gcm::aead::Payload {
        msg: json.as_bytes(), aad: SETTINGS_AAD,
    }).map_err(|_| anyhow!("Cannot protect settings"))?;
    let mut data = nonce.to_vec();
    data.extend(ciphertext);
    Ok(B64.encode(data))
}
pub(crate) fn unlock_settings(encoded: &str) -> Result<String> {
    unseal(&vault(false)?, encoded)
}
fn unseal(key: &Aes256Gcm, encoded: &str) -> Result<String> {
    let data = B64.decode(encoded)?;
    ensure!(data.len() >= 28, "Incomplete protected settings");
    let bytes = key.decrypt(Nonce::from_slice(&data[..12]), aes_gcm::aead::Payload {
        msg: &data[12..], aad: SETTINGS_AAD,
    }).map_err(|_| anyhow!("Cannot unlock settings with this Windows account"))?;
    Ok(String::from_utf8(bytes)?)
}

#[test]
fn protected_settings_require_original_key_and_intact_data() {
    let key = Aes256Gcm::new_from_slice(&[1; 32]).unwrap();
    let data = seal(&key, "test-secret").unwrap();
    assert_ne!(data, seal(&key, "test-secret").unwrap());
    assert_eq!(unseal(&key, &data).unwrap(), "test-secret");
    assert!(unseal(&key, "AA").is_err());
    assert!(unseal(&Aes256Gcm::new_from_slice(&[2; 32]).unwrap(), &data).is_err());
    let mut altered = B64.decode(data).unwrap();
    altered[13] ^= 1;
    assert!(unseal(&key, &B64.encode(altered)).is_err());
}

fn store(id: &str, s: &Secret) -> Result<()> {
    let dest = path(id)?;
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let data = serde_json::to_vec(s)?;
    let payload = aes_gcm::aead::Payload {
        msg: &data,
        aad: id.as_bytes(),
    };
    let enc = vault(true)?
        .encrypt(Nonce::from_slice(&nonce), payload)
        .map_err(|_| anyhow!("Credential protection failed"))?;
    let mut f = tempfile::NamedTempFile::new_in(dir()?)?;
    f.write_all(&nonce)?;
    f.write_all(&enc)?;
    f.as_file().sync_all()?;
    f.persist(dest)?;
    Ok(())
}
fn read(id: &str, provider: &str) -> Result<Secret> {
    let data =
        std::fs::read(path(id)?).map_err(|_| anyhow!("Account missing. Please reconnect."))?;
    ensure!(data.len() > 28, "Invalid account");
    let bytes = vault(false)?
        .decrypt(
            Nonce::from_slice(&data[..12]),
            aes_gcm::aead::Payload {
                msg: &data[12..],
                aad: id.as_bytes(),
            },
        )
        .map_err(|_| anyhow!("Could not unlock account"))?;
    let s: Secret = serde_json::from_slice(&bytes)?;
    ensure!(s.provider == provider, "Wrong account provider");
    Ok(s)
}
pub async fn forget(id: String) -> Result<()> {
    let _guard = LOCK.lock().await;
    match std::fs::remove_file(path(&id)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: Option<String>,
    scope: Option<String>,
    id_token: Option<String>,
    expires_in: u64,
}
async fn tokens(params: &[(&str, &str)]) -> Result<Tokens> {
    let response = client(20)?.post(TOKEN).form(params).send().await?;
    ensure!(
        response.status().is_success(),
        "ChatGPT authorization expired or was declined. Please sign in again."
    );
    Ok(response.json().await?)
}
fn permitted(scope: &str) -> bool {
    scope.split_whitespace().any(|v| v == DIRECT)
}
pub async fn credential(id: &str, provider: &str) -> Result<String> {
    let _guard = LOCK.lock().await;
    let mut s = read(id, provider)?;
    if provider == "chatgpt" {
        ensure!(
            permitted(&s.scope),
            "Sign in and allow ChatGPT plan usage first."
        );
        if s.expires <= now() + 90 {
            ensure!(!s.refresh.is_empty(), "Sign in to ChatGPT again.");
            let t = tokens(&[
                ("grant_type", "refresh_token"),
                ("client_id", &s.client_id),
                ("resource", API),
                ("refresh_token", &s.refresh),
            ])
            .await?;
            s.access = t.access_token;
            if let Some(r) = t.refresh_token {
                s.refresh = r
            }
            if let Some(scope) = t.scope {
                s.scope = scope
            }
            s.expires = now() + t.expires_in;
            store(id, &s)?;
            ensure!(permitted(&s.scope), "ChatGPT plan permission is disabled.");
        }
    }
    Ok(s.access)
}
async fn verify(token: &str, client_id: &str, nonce: &str) -> Result<String> {
    use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, Validation};
    let header = decode_header(token)?;
    ensure!(
        header.alg == Algorithm::RS256,
        "Unexpected identity signature"
    );
    let kid = header.kid.ok_or_else(|| anyhow!("Missing identity key"))?;
    let keys: JwkSet = client(12)?
        .get(format!("{AUTH}/.well-known/jwks.json"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let jwk = keys
        .find(&kid)
        .ok_or_else(|| anyhow!("Unknown signing key"))?;
    let mut policy = Validation::new(Algorithm::RS256);
    policy.set_issuer(&[AUTH]);
    policy.set_audience(&[client_id]);
    policy.leeway = 30;
    policy.set_required_spec_claims(&["iss", "aud", "sub", "exp"]);
    let claims = decode::<Value>(token, &DecodingKey::from_jwk(jwk)?, &policy)?.claims;
    ensure!(
        claims["nonce"].as_str() == Some(nonce),
        "Sign-in nonce mismatch"
    );
    Ok(claims["sub"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("Missing profile identity"))?
        .to_owned())
}

fn browser_target(url: &str) -> Result<Vec<u16>> {
    let parsed = Url::parse(url)?;
    ensure!(
        parsed.scheme() == "https"
            && matches!(
                parsed.host_str(),
                Some("auth.openai.com" | "openrouter.ai" | "chatgpt.com")
            )
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.port().is_none(),
        "Unsupported sign-in address"
    );
    Ok(parsed.as_str().encode_utf16().chain([0]).collect())
}

#[cfg(windows)]
pub fn launch(url: &str) -> Result<()> {
    open_https(browser_target(url)?)
}

#[cfg(windows)]
pub fn launch_project(url: &str) -> Result<()> {
    let parsed=Url::parse(url)?;
    let root=format!("/{}",super::REPO);
    ensure!(parsed.scheme()=="https" && parsed.host_str()==Some("github.com")
        && parsed.port().is_none() && parsed.username().is_empty() && parsed.password().is_none()
        && (parsed.path()==root.as_str() || parsed.path().starts_with(&format!("{root}/"))),
        "Invalid project link");
    open_https(parsed.as_str().encode_utf16().chain([0]).collect())
}

#[cfg(windows)]
fn open_https(target: Vec<u16>) -> Result<()> {
    use windows::{
        core::{w, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };

    // Ask the registered HTTPS handler to open the entire URL, including the OAuth query.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(target.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    ensure!(
        result.0 as isize > 32,
        "Windows could not open the page. Check your default browser and try again."
    );
    Ok(())
}

#[cfg(not(windows))]
pub fn launch(_: &str) -> Result<()> {
    bail!("Open the Windows desktop app to sign in.")
}

fn callback(request: &str, port: u16, state: &str) -> Option<(String, String)> {
    let mut lines = request.lines();
    let target = lines
        .next()?
        .strip_prefix("GET ")?
        .split_whitespace()
        .next()?;
    if !target.starts_with("/auth/callback?")
        || !lines.any(|l| l.eq_ignore_ascii_case(&format!("Host: 127.0.0.1:{port}")))
    {
        return None;
    }
    let url = Url::parse(&format!("http://127.0.0.1:{port}{target}")).ok()?;
    let field = |key: &str| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    if field("state")?.as_str() != state {
        return None;
    }
    Some((
        field("code").unwrap_or_default(),
        field("client_id").unwrap_or_default(),
    ))
}
async fn request(socket: &mut TcpStream) -> Result<String> {
    let mut buf = Vec::new();
    while buf.len() < 16384 {
        let mut part = [0; 1024];
        let n = socket.read(&mut part).await?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&part[..n]);
        if buf.windows(4).any(|s| s == b"\r\n\r\n") {
            return Ok(String::from_utf8(buf)?);
        }
    }
    bail!("Bad callback")
}
async fn receive(listener: TcpListener, port: u16, state: &str) -> Result<(String, String)> {
    loop {
        let (mut socket, _) = listener.accept().await?;
        let Ok(Ok(raw)) = timeout(Duration::from_secs(2), request(&mut socket)).await else {
            continue;
        };
        let result = callback(&raw, port, state);
        let note = if result.is_some() {
            "Return to OpenSkydive to finish sign-in."
        } else {
            "Invalid callback. Return to OpenSkydive."
        };
        let _=socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{note}").as_bytes()).await;
        if let Some(pair) = result {
            return Ok(pair);
        }
    }
}

static LOGIN: Lazy<std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>> =
    Lazy::new(|| std::sync::Mutex::new(None));
pub fn cancel() {
    if let Ok(mut slot) = LOGIN.lock() {
        if let Some(tx) = slot.take() {
            let _ = tx.send(());
        }
    }
}
pub async fn sign_in(provider: String, previous: Option<String>, manual: bool, link: tauri::ipc::Channel<String>) -> Result<String> {
    ensure!(
        matches!(provider.as_str(), "chatgpt" | "openrouter"),
        "Unsupported browser provider"
    );
    let old = previous
        .as_deref()
        .map(|id| read(id, &provider))
        .transpose()?;
    let gpt = provider == "chatgpt";
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let callback = format!("http://127.0.0.1:{port}/auth/callback");
    let state = random();
    let nonce = random();
    let verifier = random();
    let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = Url::parse(if gpt {
        "https://auth.openai.com/api/accounts/authorize"
    } else {
        "https://openrouter.ai/auth"
    })?;
    url.query_pairs_mut()
        .append_pair("state", &state)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");
    if gpt {
        let host = host_id()?;
        let mut q = url.query_pairs_mut();
        q.append_pair("response_type", "code")
            .append_pair("redirect_uri", &callback)
            .append_pair(
                "scope",
                "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct",
            )
            .append_pair("resource", API)
            .append_pair("ext_agent_host_id", &host)
            .append_pair("nonce", &nonce);
        if let Some(s) = &old {
            q.append_pair("client_id", &s.client_id);
        } else {
            q.append_pair("client_id", "dynamic_agent_client")
                .append_pair("agent_name_hint", "OpenSkydive");
        }
    } else {
        url.query_pairs_mut()
            .append_pair("callback_url", &callback)
            .append_pair("key_label", "OpenSkydive");
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    LOGIN
        .lock()
        .map_err(|_| anyhow!("Sign-in busy"))?
        .replace(tx);
    // Keep the same listener, state and PKCE verifier for manual browser handoff.
    browser_target(url.as_str())?;
    if manual || launch(url.as_str()).is_err() {
        link.send(url.to_string()).map_err(|_| anyhow!("Reopen Providers to retry sign-in."))?;
    }
    let pending =
        async {
            let (code, issued) = receive(listener, port, &state).await?;
            ensure!(!code.is_empty(), "Sign-in cancelled");
            let mut s = Secret {
                provider: provider.clone(),
                ..Default::default()
            };
            if gpt {
                s.client_id = match old.as_ref() {
                    Some(old) => {
                        ensure!(
                            issued.is_empty() || issued == old.client_id,
                            "Unexpected client ID"
                        );
                        old.client_id.clone()
                    }
                    None => {
                        ensure!(
                            !issued.is_empty() && issued != "dynamic_agent_client",
                            "Incomplete app registration"
                        );
                        issued
                    }
                };
                let t = tokens(&[
                    ("grant_type", "authorization_code"),
                    ("client_id", &s.client_id),
                    ("code", &code),
                    ("code_verifier", &verifier),
                    ("redirect_uri", &callback),
                    ("resource", API),
                ])
                .await?;
                s.id_token = t
                    .id_token
                    .ok_or_else(|| anyhow!("Missing identity token"))?;
                s.subject = verify(&s.id_token, &s.client_id, &nonce).await?;
                if let Some(old) = &old {
                    ensure!(
                        s.subject == old.subject,
                        "Sign in with the original account or add a new account."
                    )
                }
                s.access = t.access_token;
                s.scope = t.scope.unwrap_or_default();
                s.refresh = t.refresh_token.unwrap_or_default();
                s.expires = now() + t.expires_in;
            } else {
                let data:Value=client(20)?.post("https://openrouter.ai/api/v1/auth/keys")
                .json(&json!({"code":code,"code_verifier":verifier,"code_challenge_method":"S256"}))
                .send().await?.error_for_status()?.json().await?;
                s.access = data["key"]
                    .as_str()
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| anyhow!("No OpenRouter key returned"))?
                    .to_string();
            }
            let id = previous.unwrap_or_else(|| format!("oauth:{}", Uuid::new_v4()));
            let _guard = LOCK.lock().await;
            store(&id, &s)?;
            Ok(id)
        };
    tokio::select! {
        _=rx=>Err(anyhow!("Sign-in cancelled.")),
        result=timeout(Duration::from_secs(180),pending)=>result.map_err(|_|anyhow!("Sign-in timed out. Try again."))?,
    }
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Model {
    pub id: String,
    pub(crate) label: String,
}
fn models(value: &Value, plan: bool) -> Vec<Model> {
    let mut out = Vec::new();
    if let Some(items) = value[if plan { "models" } else { "data" }].as_array() {
        for item in items.iter().take(500) {
            if plan && item["visibility"] != "list" {
                continue;
            }
            let Some(id) = item[if plan { "slug" } else { "id" }].as_str() else {
                continue;
            };
            if id.trim().is_empty() || id.len() > 256 || id.chars().any(char::is_control) {
                continue;
            }
            if item["input_modalities"]
                .as_array()
                .is_some_and(|a| !a.iter().any(|v| v == "image"))
            {
                continue;
            }
            out.push(Model {
                id: id.into(),
                label: item["display_name"].as_str().unwrap_or(id).into(),
            });
        }
    }
    out
}
pub fn gemini_key_page() -> Result<()> {
    #[cfg(windows)]
    return open_https("https://aistudio.google.com/apikey".encode_utf16().chain([0]).collect());
    #[cfg(not(windows))]
    bail!("Open Google AI Studio on Windows")
}

fn gemini_models(data: &Value) -> Vec<Model> {
    let mut out = Vec::new();
    for item in data["models"].as_array().into_iter().flatten() {
        let Some(id) = item["name"].as_str().and_then(|s|s.strip_prefix("models/gemini-")) else {continue};
        if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric() || b"-._".contains(&c))
            || ["audio","tts","image","embedding","live","robotics"].iter().any(|s|id.contains(*s))
            || !item["supportedGenerationMethods"].as_array().is_some_and(|a|a.iter().any(|m|m=="generateContent")) {
            continue;
        }
        let id=format!("gemini-{id}");
        out.push(Model { label:item["displayName"].as_str().unwrap_or(&id).to_owned(),id });
    }
    out.sort_by_key(|m|!m.id.contains("flash"));
    out
}

#[test]
fn gemini_catalog_filters_non_planners() {
    let items=gemini_models(&json!({"models":[
        {"name":"models/gemini-pro","supportedGenerationMethods":["generateContent"]},
        {"name":"models/gemini-flash","supportedGenerationMethods":["generateContent"]},
        {"name":"models/gemini-image","supportedGenerationMethods":["generateContent"]},
        {"name":"models/gemini-other","supportedGenerationMethods":["embedContent"]}
    ]}));
    assert_eq!(items.len(),2);
    assert_eq!(items[0].id,"gemini-flash");
}

pub async fn catalog(provider: &str, id: &str) -> Result<Vec<Model>> {
    if provider=="antigravity" {return crate::agent_bridge::antigravity_models().await;}
    let plan = provider == "chatgpt";
    let request = match provider {
        "gemini" => client(15)?
            .get("https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000")
            .header("x-goog-api-key",id.trim()),
        "chatgpt" => client(15)?
            .get(format!("{API}/models"))
            .bearer_auth(credential(id, "chatgpt").await?),
        "ollama" | "lmstudio" => {
            let port = if provider == "ollama" { 11434 } else { 1234 };
            Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(3))
                .build()?
                .get(format!("http://127.0.0.1:{port}/v1/models"))
        }
        _ => bail!("Unsupported catalog"),
    };
    let resp = request
        .send()
        .await
        .map_err(|_| anyhow!("Model server unavailable"))?;
    ensure!(
        resp.status().is_success(),
        "Model list unavailable (HTTP {}).",
        resp.status()
    );
    let data: Value = resp.json().await?;
    if provider=="gemini" {return Ok(gemini_models(&data))}
    Ok(models(&data, plan))
}

/// One server-sent event line. `Some(true)` when the response is complete.
fn parse_event(line: &str, text: &mut String, on_text: &mut (dyn FnMut(&str) + Send)) -> Result<bool> {
    let Some(raw) = line.strip_prefix("data:") else { return Ok(false) };
    let raw = raw.trim();
    if raw.is_empty() || raw == "[DONE]" { return Ok(false); }
    let event: Value = serde_json::from_str(raw)?;
    match event["type"].as_str() {
        Some("response.output_text.delta") => {
            let delta = event["delta"].as_str().unwrap_or_default();
            text.push_str(delta);
            on_text(delta);
            Ok(false)
        }
        Some("response.completed") => {
            ensure!(!text.trim().is_empty(), "ChatGPT returned no commands.");
            Ok(true)
        }
        Some("response.failed" | "response.incomplete" | "error") => {
            if raw.contains("subscription_sharing_usage_") {
                bail!("ChatGPT plan usage unavailable. Open Manage usage in Providers.")
            }
            bail!("ChatGPT did not complete this request. Check model and image support.")
        }
        _ => Ok(false),
    }
}

#[cfg(test)]
fn parse_response(data: &[u8]) -> Result<String> {
    let mut text = String::new();
    for line in std::str::from_utf8(data)?.lines() {
        if parse_event(line, &mut text, &mut |_| {})? { return Ok(text); }
    }
    bail!("ChatGPT response interrupted.")
}

static PLAN_HTTP: once_cell::sync::OnceCell<Client> = once_cell::sync::OnceCell::new();

/// Opens the connection to ChatGPT ahead of the first plan, so the TLS handshake is not on the critical path.
pub async fn warm() {
    if let Ok(http) = PLAN_HTTP.get_or_try_init(|| client(90)) {
        let _ = http.head(API).timeout(Duration::from_secs(5)).send().await;
    }
}

pub async fn plan(
    id: &str,
    model: &str,
    instructions: &str,
    context: &str,
    jpeg: &str,
    crop: Option<&str>,
    on_text: &mut (dyn FnMut(&str) + Send),
) -> Result<String> {
    let access = credential(id, "chatgpt").await?;
    let mut content = vec![json!({"type":"input_text","text":context})];
    for src in [Some(jpeg), crop].into_iter().flatten() {
        content.push(
            json!({"type":"input_image","image_url":format!("data:image/jpeg;base64,{src}")}),
        );
    }
    let res = PLAN_HTTP.get_or_try_init(||client(90))?
        .post(format!("{API}/responses"))
        .bearer_auth(access)
        .json(
            &json!({"model":model,"instructions":instructions,"store":false,"stream":true,
            "input":[{"role":"user","content":content}]}),
        )
        .send()
        .await?;
    match res.status().as_u16() {
        200 => {}
        401 | 403 => bail!("Reconnect ChatGPT and allow plan usage."),
        402 | 429 => bail!("ChatGPT plan usage unavailable. Open Manage usage in Providers."),
        _ => bail!(
            "ChatGPT request failed ({}). Check that this model accepts screenshots.",
            res.status()
        ),
    }
    // Text is passed on as it streams, so each command line can run as soon as it is complete.
    let mut buf = Vec::new();
    let mut text = String::new();
    let mut total = 0usize;
    let mut stream = res.bytes_stream();
    while let Some(result) = stream.next().await {
        let bytes = result?;
        total += bytes.len();
        ensure!(total < 4_194_304, "Response too large");
        buf.extend_from_slice(&bytes);
        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            if parse_event(std::str::from_utf8(&line)?.trim_end(), &mut text, on_text)? { return Ok(text); }
        }
    }
    bail!("ChatGPT response interrupted.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chatgpt_text_streams_before_completion() {
        let mut text = String::new();
        let mut seen = Vec::new();
        let mut push = |d: &str| seen.push(d.to_string());
        assert!(!parse_event(r#"data: {"type":"response.output_text.delta","delta":"click 1 2\n"}"#, &mut text, &mut push).unwrap());
        assert!(!parse_event(r#"data: {"type":"response.output_text.delta","delta":"done \"ok\""}"#, &mut text, &mut push).unwrap());
        assert!(parse_event(r#"data: {"type":"response.completed"}"#, &mut text, &mut push).unwrap());
        assert_eq!(seen, vec!["click 1 2\n", "done \"ok\""]);
        assert!(parse_event(r#"data: {"type":"error","code":"x"}"#, &mut text, &mut |_| {}).is_err());
    }
    #[test]
    fn browser_preserves_authorization_query() {
        let url = "https://auth.openai.com/api/accounts/authorize?state=abc&redirect_uri=http%3A%2F%2F127.0.0.1%3A4567&scope=openid+email";
        let target = browser_target(url).unwrap();
        assert_eq!(target.last(), Some(&0));
        assert_eq!(String::from_utf16(&target[..target.len() - 1]).unwrap(), url);
        assert!(browser_target("https://openrouter.ai/auth").is_ok());
        assert!(browser_target("https://chatgpt.com/settings/usage").is_ok());
    }

    #[tokio::test]
    async fn loopback_ignores_wrong_state_then_accepts_valid_callback() {
        let listener=TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr=listener.local_addr().unwrap();
        let server=tokio::spawn(receive(listener,addr.port(),"expected"));
        for state in ["wrong","expected"] {
            let mut socket=TcpStream::connect(addr).await.unwrap();
            socket.write_all(format!("GET /auth/callback?state={state}&code={state} HTTP/1.1\r\nHost: {addr}\r\n\r\n").as_bytes()).await.unwrap();
            let mut response=String::new();
            timeout(Duration::from_secs(2),socket.read_to_string(&mut response)).await.unwrap().unwrap();
            assert!(response.contains("Cache-Control: no-store"));
            assert!(!response.contains(state));
        }
        let (code,_)=timeout(Duration::from_secs(2),server).await.unwrap().unwrap().unwrap();
        assert_eq!(code,"expected");
    }

    #[test]
    fn browser_rejects_files_and_unrelated_hosts() {
        for url in [
            "file:///C:/",
            "http://auth.openai.com/",
            "https://auth.openai.com.example.org/",
        ] {
            assert!(browser_target(url).is_err());
        }
    }

    #[test]
    fn state_and_host_must_match() {
        let req="GET /auth/callback?state=xyz&code=abc&client_id=test HTTP/1.1\r\nHost: 127.0.0.1:4567\r\n\r\n";
        assert_eq!(
            callback(req, 4567, "xyz"),
            Some(("abc".into(), "test".into()))
        );
        assert!(callback(req, 4568, "xyz").is_none());
        assert!(callback(req, 4567, "bad").is_none());
        assert!(!permitted("openid email"));
        assert!(permitted("openid chatgpt.tokens.use.direct"));
    }
    #[test]
    fn partial_commands_are_never_returned() {
        let prefix = "data: {\"type\":\"response.output_text.delta\",\"delta\":\"click 1 2\"}\n";
        assert!(parse_response(prefix.as_bytes()).is_err());
        for terminal in [
            "response.failed",
            "error",
            "response.incomplete",
            "response.completed",
        ] {
            let result =
                parse_response(format!("{prefix}data: {{\"type\":\"{terminal}\"}}\n").as_bytes());
            assert_eq!(result.is_ok(), terminal == "response.completed");
        }
    }
    #[test]
    fn only_visible_models() {
        assert_eq!(models(&json!({"models":[{"slug":"one","visibility":"list"},{"slug":"two","visibility":"hidden"}]}),true).len(),1);
        assert_eq!(
            models(&json!({"data":[{"id":"local:7b"}]}), false)[0].id,
            "local:7b"
        );
    }
}
