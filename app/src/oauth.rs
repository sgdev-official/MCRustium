//! Ely.by OAuth 2.0 Authorization Code flow with PKCE (S256) on a loopback
//! redirect. The client is public: no client secret exists in this program.

use crate::model::{now_secs, Account};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

pub const CLIENT_ID: &str = "mcrustium";
const AUTH_ENDPOINT: &str = "https://account.ely.by/oauth2/v1";
const TOKEN_ENDPOINT: &str = "https://account.ely.by/api/oauth2/v1/token";
const INFO_ENDPOINT: &str = "https://account.ely.by/api/account/v1/info";
const SCOPES: &str =
    "openid profile email account_info minecraft_server_session offline_access";

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(25))
        .user_agent(concat!("MCRustium/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// Percent-encoding for OAuth query and form values (RFC 3986 unreserved set).
fn enc(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(char::from(b))
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn dec(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_query(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter(|p| !p.is_empty())
        .filter_map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            Some((dec(k), dec(v)))
        })
        .collect()
}

/// The loopback host, port and path of a redirect URI such as
/// `http://127.0.0.1:39271/oauth/ely`.
fn parse_loopback(uri: &str) -> Result<(u16, String), String> {
    let rest = uri
        .strip_prefix("http://")
        .ok_or("The redirect URI must start with http://127.0.0.1:")?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| "The redirect URI has an invalid port")?),
        None => (authority, 80),
    };
    if !host.eq_ignore_ascii_case("127.0.0.1") && !host.eq_ignore_ascii_case("localhost") {
        return Err("The redirect URI must point to 127.0.0.1 or localhost".into());
    }
    let path = path.split('?').next().unwrap_or("/").to_owned();
    Ok((port, path))
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn http_error(status: u16, body: &str) -> String {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        let desc = value
            .get("error_description")
            .and_then(|v| v.as_str())
            .or_else(|| value.get("errorMessage").and_then(|v| v.as_str()))
            .or_else(|| value.get("message").and_then(|v| v.as_str()));
        if let Some(desc) = desc {
            return format!("{desc} (HTTP {status})");
        }
        if let Some(code) = value.get("error").and_then(|v| v.as_str()) {
            return format!("{code} (HTTP {status})");
        }
    }
    let short: String = body.chars().take(180).collect();
    if short.trim().is_empty() {
        format!("HTTP {status}")
    } else {
        format!("HTTP {status}: {}", short.trim())
    }
}

fn post_form(url: &str, form: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    let body = form
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&");
    match agent()
        .post(url)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set("Accept", "application/json")
        .send_string(&body)
    {
        Ok(response) => {
            let text = response
                .into_string()
                .map_err(|e| format!("Could not read Ely.by's response: {e}"))?;
            serde_json::from_str(&text)
                .map_err(|_| format!("Ely.by sent an unexpected response: {}", text.chars().take(160).collect::<String>()))
        }
        Err(ureq::Error::Status(status, response)) => {
            let body = response.into_string().unwrap_or_default();
            Err(http_error(status, &body))
        }
        Err(ureq::Error::Transport(error)) => Err(format!("Could not reach Ely.by: {error}")),
    }
}

fn get_info(access_token: &str) -> Result<serde_json::Value, String> {
    match agent()
        .get(INFO_ENDPOINT)
        .set("Authorization", &format!("Bearer {access_token}"))
        .set("Accept", "application/json")
        .call()
    {
        Ok(response) => {
            let text = response
                .into_string()
                .map_err(|e| format!("Could not read account info: {e}"))?;
            serde_json::from_str(&text).map_err(|_| "Ely.by returned invalid account info".into())
        }
        Err(ureq::Error::Status(status, response)) => {
            let body = response.into_string().unwrap_or_default();
            Err(http_error(status, &body))
        }
        Err(ureq::Error::Transport(error)) => Err(format!("Could not reach Ely.by: {error}")),
    }
}

fn account_from_token(
    token: &serde_json::Value,
    previous: Option<&Account>,
) -> Result<Account, String> {
    let access_token = token
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .ok_or("Ely.by did not return an access token")?
        .to_owned();
    let refresh_token = token
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .or_else(|| previous.and_then(|p| p.refresh_token.clone()));
    let expires_in = token.get("expires_in").and_then(|v| v.as_u64()).unwrap_or(3600);
    let info = get_info(&access_token);
    let (username, uuid, profile_link) = match info {
        Ok(info) => {
            let username = info
                .get("username")
                .and_then(|v| v.as_str())
                .filter(|v| !v.is_empty())
                .map(str::to_owned);
            let uuid = info
                .get("uuid")
                .and_then(|v| v.as_str())
                .filter(|v| !v.is_empty())
                .map(str::to_owned);
            let link = info
                .get("profileLink")
                .and_then(|v| v.as_str())
                .map(str::to_owned);
            match (username, uuid) {
                (Some(u), Some(id)) => (u, id, link),
                _ => return Err("Ely.by did not return a Minecraft username and UUID".into()),
            }
        }
        Err(error) => {
            if let Some(old) = previous {
                (old.username.clone(), old.uuid.clone(), old.profile_link.clone())
            } else {
                return Err(format!("Signed in, but could not load the Ely.by profile: {error}"));
            }
        }
    };
    Ok(Account {
        username,
        uuid,
        access_token,
        refresh_token,
        expires_at: now_secs() + expires_in,
        profile_link,
    })
}

/// Exchanges an authorization code for tokens and loads the Ely.by profile.
fn exchange_code(code: &str, redirect_uri: &str, verifier: &str) -> Result<Account, String> {
    let token = post_form(
        TOKEN_ENDPOINT,
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", CLIENT_ID),
            ("code_verifier", verifier),
        ],
    )?;
    account_from_token(&token, None)
}

/// Refreshes an account with its refresh token, keeping the old refresh token
/// when Ely.by does not rotate it.
pub fn refresh(account: &Account) -> Result<Account, String> {
    let refresh_token = account
        .refresh_token
        .as_deref()
        .filter(|t| !t.is_empty())
        .ok_or("This session cannot be refreshed; please sign in again")?;
    let first = post_form(
        TOKEN_ENDPOINT,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", CLIENT_ID),
            ("scope", SCOPES),
        ],
    );
    let token = match first {
        Ok(token) => token,
        Err(error) => post_form(
            TOKEN_ENDPOINT,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token),
                ("client_id", CLIENT_ID),
            ],
        )
        .map_err(|_| error)?,
    };
    account_from_token(&token, Some(account))
}

fn respond(stream: &mut std::net::TcpStream, status: &str, title: &str, message: &str) {
    let page = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title} · MCRustium</title>\
         <style>body{{margin:0;min-height:100vh;display:grid;place-items:center;background:radial-gradient(1000px 600px at 20% 10%,#17325f,#090b1f 55%,#160b2a);color:#f5f6ff;font-family:system-ui,Segoe UI,sans-serif}}\
         main{{max-width:480px;padding:40px;border-radius:28px;background:rgba(255,255,255,.08);border:1px solid rgba(255,255,255,.16);box-shadow:0 24px 80px #0008;backdrop-filter:blur(20px);text-align:center}}\
         h1{{font-size:28px;margin:0 0 12px}}p{{color:#c7cbe4;line-height:1.55;margin:0}}</style></head>\
         <body><main><h1>{title}</h1><p>{message}</p></main></body></html>"
    );
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{page}",
        page.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn wait_for_code(
    listener: &TcpListener,
    expected_path: &str,
    state: &str,
) -> Result<String, String> {
    let deadline = Instant::now() + Duration::from_secs(300);
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Local sign-in listener: {e}"))?;
    loop {
        if Instant::now() >= deadline {
            return Err("Sign-in timed out after five minutes. Please try again.".into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buffer = [0u8; 8192];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..read]);
                let first_line = request.lines().next().unwrap_or("");
                let target = first_line.split_whitespace().nth(1).unwrap_or("");
                let path = target.split('?').next().unwrap_or("");
                if path != expected_path {
                    respond(
                        &mut stream,
                        "404 Not Found",
                        "MCRustium",
                        "This is not the sign-in callback page. Return to MCRustium and try again.",
                    );
                    continue;
                }
                let query = target.split_once('?').map_or("", |(_, q)| q);
                let params = parse_query(query);
                if let Some(error) = params.get("error") {
                    let description = params
                        .get("error_description")
                        .or_else(|| params.get("error_message"))
                        .map(String::as_str)
                        .unwrap_or("The authorization was cancelled or refused.");
                    respond(
                        &mut stream,
                        "200 OK",
                        "Sign-in was not completed",
                        "You can close this tab and return to MCRustium.",
                    );
                    return Err(format!("Ely.by sign-in failed: {description} ({error})"));
                }
                if params.get("state").map(String::as_str) != Some(state) {
                    respond(
                        &mut stream,
                        "400 Bad Request",
                        "Sign-in could not be verified",
                        "The security state did not match. Close this tab and try again from MCRustium.",
                    );
                    return Err("The sign-in response had an unexpected state value.".into());
                }
                let Some(code) = params.get("code").filter(|c| !c.is_empty()).cloned() else {
                    respond(
                        &mut stream,
                        "400 Bad Request",
                        "Sign-in could not be completed",
                        "Ely.by did not send an authorization code. Close this tab and try again.",
                    );
                    return Err("Ely.by did not return an authorization code.".into());
                };
                respond(
                    &mut stream,
                    "200 OK",
                    "Signed in to MCRustium",
                    "Your Ely.by account is connected. You can close this tab and return to MCRustium.",
                );
                return Ok(code);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(40));
            }
            Err(error) => return Err(format!("Local sign-in listener failed: {error}")),
        }
    }
}

fn run_flow(
    listener: TcpListener,
    expected_path: String,
    redirect_uri: String,
    verifier: String,
    state: String,
) -> Result<Account, String> {
    let code = wait_for_code(&listener, &expected_path, &state)?;
    exchange_code(&code, &redirect_uri, &verifier)
}

/// Starts the browser sign-in and returns a channel that yields the account or
/// a readable error once the loopback callback completes.
pub fn spawn_flow(redirect_uri: &str) -> Result<Receiver<Result<Account, String>>, String> {
    let redirect_uri = redirect_uri.trim();
    let (port, path) = parse_loopback(redirect_uri)?;
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| {
        format!(
            "Could not listen on 127.0.0.1:{port} for the sign-in callback ({e}). Close the program using that port or change the redirect URI in Settings."
        )
    })?;

    let verifier = URL_SAFE_NO_PAD.encode(random_bytes::<32>());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = hex(&random_bytes::<16>());
    let url = format!(
        "{AUTH_ENDPOINT}?client_id={CLIENT_ID}&redirect_uri={}&response_type=code&scope={}&state={state}&code_challenge={challenge}&code_challenge_method=S256",
        enc(redirect_uri),
        enc(SCOPES)
    );
    open::that(&url).map_err(|e| format!("Could not open your browser for Ely.by sign-in: {e}"))?;

    let (tx, rx) = mpsc::channel();
    let expected_path = path;
    let redirect_uri = redirect_uri.to_owned();
    let spawned = thread::Builder::new()
        .name("Ely OAuth".into())
        .spawn(move || {
            let result = run_flow(listener, expected_path, redirect_uri, verifier, state);
            let _ = tx.send(result);
        });
    if let Err(error) = spawned {
        return Err(format!("Could not start the sign-in worker: {error}"));
    }
    Ok(rx)
}
