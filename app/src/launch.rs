//! Spawning the Horizon engine and the resource preparer.

use crate::model::{data_dir, Account, Settings};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Events streamed from `horizon-prepare --progress json`.
pub enum PrepareEvent {
    Message(String),
    Fraction(f32),
    Done(Result<PathBuf, String>),
}

fn log_file(name: &str) -> Option<std::fs::File> {
    let dir = data_dir().join("logs");
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::File::create(dir.join(name)).ok()
}

/// Formats a Minecraft UUID with dashes, accepting dashed or plain input.
pub fn validate_uuid(text: &str) -> Option<String> {
    let hex: String = text.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let h = hex.to_ascii_lowercase();
    Some(format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    ))
}

fn write_session_file(path: &Path, contents: &[u8]) -> Result<(), String> {
    std::fs::write(path, contents).map_err(|e| format!("Could not write the session file: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub struct LaunchRequest<'a> {
    pub engine: &'a Path,
    pub resources: &'a Path,
    pub settings: &'a Settings,
    pub account: Option<&'a Account>,
    /// 0 = singleplayer world, anything else = multiplayer server.
    pub mode: usize,
}

/// Writes a fresh session file and starts the game. The engine reads and
/// deletes the session file at startup, so it is written right before spawning.
pub fn launch_game(req: &LaunchRequest) -> Result<Child, String> {
    let settings = req.settings;
    let game_dir = PathBuf::from(settings.game_dir.trim());
    if game_dir.as_os_str().is_empty() {
        return Err("Set a game folder in Settings first.".into());
    }
    std::fs::create_dir_all(&game_dir)
        .map_err(|e| format!("Could not create game folder {}: {e}", game_dir.display()))?;

    if req.mode != 0 && settings.server_addr.trim().is_empty() {
        return Err("Enter a server address first, for example play.example.com.".into());
    }

    let mut session_path: Option<PathBuf> = None;
    if let Some(account) = req.account {
        let uuid = validate_uuid(&account.uuid)
            .ok_or("The stored Ely.by account has an invalid UUID. Sign in again.")?;
        let dir = data_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
        let path = dir.join(format!("session-{}.json", std::process::id()));
        let session = serde_json::json!({
            "name": account.username,
            "uuid": uuid,
            "access_token": account.access_token,
            "user_type": "elyby",
        });
        write_session_file(&path, session.to_string().as_bytes())?;
        session_path = Some(path);
    }

    let mut cmd = Command::new(req.engine);
    cmd.arg("--resources").arg(req.resources);
    cmd.arg("--render-distance")
        .arg(format!("{}", settings.render_distance.round() as i32));
    cmd.arg("--width")
        .arg(format!("{}", settings.width.round() as u32));
    cmd.arg("--height")
        .arg(format!("{}", settings.height.round() as u32));
    if settings.fullscreen {
        cmd.arg("--fullscreen");
    }
    cmd.arg("--game-dir").arg(&game_dir);

    if req.mode == 0 {
        let world = match settings.world_name.trim() {
            "" => "New World",
            name => name,
        };
        cmd.arg("--world").arg(world);
        let seed = settings.seed.trim();
        if !seed.is_empty() {
            cmd.arg("--seed").arg(seed);
        }
    } else {
        cmd.arg("--server").arg(settings.server_addr.trim());
    }
    if let Some(path) = &session_path {
        cmd.arg("--session-file").arg(path);
    }

    cmd.stdin(Stdio::null());
    if let Some(file) = log_file("horizon-client.log") {
        let err = file.try_clone().ok();
        cmd.stdout(Stdio::from(file));
        if let Some(err) = err {
            cmd.stderr(Stdio::from(err));
        } else {
            cmd.stderr(Stdio::null());
        }
    } else {
        cmd.stdout(Stdio::null());
        cmd.stderr(Stdio::null());
    }
    if let Some(dir) = req.engine.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn().map_err(|e| {
        if let Some(path) = &session_path {
            let _ = std::fs::remove_file(path);
        }
        format!("Could not start {}: {e}", req.engine.display())
    })
}

pub struct PrepareRequest<'a> {
    pub prepare: &'a Path,
    pub root: &'a Path,
    pub settings: &'a Settings,
}

/// Runs `horizon-prepare --prepare` on a worker thread and streams its progress
/// back over a channel.
pub fn spawn_prepare(
    req: PrepareRequest<'_>,
    wake: Option<rust_glass::Waker>,
) -> Result<Receiver<PrepareEvent>, String> {
    let mut cmd = Command::new(req.prepare);
    cmd.arg("--prepare")
        .arg("--root")
        .arg(req.root)
        .arg("--progress")
        .arg("json");
    let s = req.settings;
    for (flag, value) in [
        ("--minecraft-dir", s.prepare_minecraft_dir.trim()),
        ("--server-jar", s.prepare_server_jar.trim()),
        ("--java-home", s.prepare_java_home.trim()),
        ("--prism-dir", s.prepare_prism_dir.trim()),
    ] {
        if !value.is_empty() {
            cmd.arg(flag).arg(value);
        }
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(dir) = req.prepare.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start {}: {e}", req.prepare.display()))?;
    let _ = &mut child;
    let stdout = child
        .stdout
        .take()
        .ok_or("Could not capture horizon-prepare output")?;
    let stderr = child.stderr.take();
    let (tx, rx) = mpsc::channel();
    let wake_done = wake.clone();
    let stderr_thread = thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut stream) = stderr {
            let _ = stream.read_to_string(&mut text);
        }
        text
    });
    thread::Builder::new()
        .name("horizon-prepare".into())
        .spawn(move || {
            let reader = BufReader::new(stdout);
            let mut last_error: Option<String> = None;
            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                match serde_json::from_str::<serde_json::Value>(trimmed) {
                    Ok(value) => {
                        if let Some(message) = value.get("message").and_then(|v| v.as_str()) {
                            let _ = tx.send(PrepareEvent::Message(message.to_owned()));
                        } else if let Some(fraction) = value.get("fraction").and_then(|v| v.as_f64()) {
                            let _ = tx.send(PrepareEvent::Fraction(fraction as f32));
                        } else if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
                            last_error = Some(error.to_owned());
                        }
                    }
                    Err(_) => {
                        let _ = tx.send(PrepareEvent::Message(trimmed.to_owned()));
                    }
                }
                if let Some(w) = &wake {
                    w.wake();
                }
            }
            let status = child.wait();
            let stderr_text = stderr_thread.join().unwrap_or_default();
            let stderr_tail = stderr_text
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .map(|l| l.trim().to_owned());
            if let Some(mut file) = log_file("prepare.log") {
                let _ = writeln!(
                    file,
                    "exit: {:?}\n\n--- stderr ---\n{}",
                    status.as_ref().map(|s| s.code()),
                    stderr_text
                );
            }
            let result = match status {
                Ok(st) if st.success() => match crate::model::detect_resources("") {
                    Some(path) => Ok(path),
                    None => Err(
                        "Preparation finished, but no prepared resources were found. See logs/prepare.log in the config folder.".into(),
                    ),
                },
                Ok(st) => {
                    let code = st
                        .code()
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "?".into());
                    let detail = last_error
                        .or(stderr_tail)
                        .unwrap_or_else(|| "horizon-prepare failed".into());
                    Err(format!("{detail} (exit code {code})"))
                }
                Err(e) => Err(format!("Could not wait for horizon-prepare: {e}")),
            };
            let _ = tx.send(PrepareEvent::Done(result));
            if let Some(w) = wake_done {
                w.wake();
            }
        })
        .map_err(|e| format!("Could not start the prepare worker: {e}"))?;
    Ok(rx)
}
