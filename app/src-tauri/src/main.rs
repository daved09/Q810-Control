//! Tauri backend: connects the Vue GUI to the `quantumd` daemon.
//!
//! A background task holds the socket connection, subscribes to state changes and
//! forwards them to the window as the `state` event. Commands from the frontend go to the
//! daemon via [`call`]. If no daemon is running, it is started.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::time::Duration;

use quantum_core::audio::{self, AudioSettings};
use quantum_core::ipc::{self, Command, Request, ServerMsg, State};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::{mpsc, oneshot};

type Pending = oneshot::Sender<Result<State, String>>;

struct Daemon {
    tx: mpsc::Sender<(Command, Pending)>,
}

#[derive(Clone, serde::Serialize)]
struct Link {
    connected: bool,
    error: Option<String>,
}

fn quantumd_binary() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("quantumd")))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("quantumd"))
}

/// Starts the daemon. Prefers the systemd service, so there is only one instance, managed
/// by systemd; a self-spawned process would block the service.
fn spawn_daemon() -> std::io::Result<()> {
    let via_systemd = std::process::Command::new("systemctl")
        .args(["--user", "start", "quantumd.service"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if via_systemd {
        return Ok(());
    }
    std::process::Command::new(quantumd_binary())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .process_group(0) // should survive the window being closed
        .spawn()
        .map(|_| ())
}

async fn connect(app: &AppHandle) -> Result<UnixStream, String> {
    let path = ipc::socket_path();
    if let Ok(s) = UnixStream::connect(&path).await {
        return Ok(s);
    }
    spawn_daemon().map_err(|e| format!("quantumd cannot be started: {e}"))?;
    let _ = app.emit(
        "link",
        Link {
            connected: false,
            error: Some("Starting quantumd …".into()),
        },
    );
    for _ in 0..30 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if let Ok(s) = UnixStream::connect(&path).await {
            return Ok(s);
        }
    }
    Err("quantumd is not responding".into())
}

async fn connection_loop(app: AppHandle, mut rx: mpsc::Receiver<(Command, Pending)>) {
    let mut next_id: u64 = 1;
    loop {
        let stream = match connect(&app).await {
            Ok(s) => s,
            Err(e) => {
                let _ = app.emit(
                    "link",
                    Link {
                        connected: false,
                        error: Some(e),
                    },
                );
                // Don't leave pending requests hanging.
                while let Ok((_, p)) = rx.try_recv() {
                    let _ = p.send(Err("No connection to quantumd".into()));
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
        };
        let _ = app.emit(
            "link",
            Link {
                connected: true,
                error: None,
            },
        );
        let (rd, mut wr) = stream.into_split();
        let mut lines = BufReader::new(rd).lines();
        let mut pending: HashMap<u64, Pending> = HashMap::new();

        let sub = serde_json::to_string(&Request {
            id: 0,
            command: Command::Subscribe,
        })
        .unwrap()
            + "\n";
        if wr.write_all(sub.as_bytes()).await.is_err() {
            continue;
        }
        loop {
            tokio::select! {
                req = rx.recv() => {
                    let Some((command, reply)) = req else { return };
                    let id = next_id;
                    next_id += 1;
                    let line = serde_json::to_string(&Request { id, command }).unwrap() + "\n";
                    if wr.write_all(line.as_bytes()).await.is_err() {
                        let _ = reply.send(Err("Lost connection to quantumd".into()));
                        break;
                    }
                    pending.insert(id, reply);
                }
                line = lines.next_line() => {
                    let Ok(Some(line)) = line else { break };
                    match serde_json::from_str::<ServerMsg>(&line) {
                        Ok(ServerMsg::State { state }) => { let _ = app.emit("state", *state); }
                        Ok(ServerMsg::Reply { id, error, state }) => {
                            if id == 0 {
                                let _ = app.emit("state", *state);
                            } else if let Some(p) = pending.remove(&id) {
                                let _ = p.send(match error { Some(e) => Err(e), None => Ok(*state) });
                            }
                        }
                        Err(e) => eprintln!("quantum-gui: invalid message: {e}"),
                    }
                }
            }
        }
        for (_, p) in pending.drain() {
            let _ = p.send(Err("Lost connection to quantumd".into()));
        }
        let _ = app.emit(
            "link",
            Link {
                connected: false,
                error: Some("Lost connection to quantumd".into()),
            },
        );
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Command to the daemon; the frontend sends the JSON format of `ipc::Command`.
#[tauri::command]
async fn call(
    daemon: tauri::State<'_, Daemon>,
    command: serde_json::Value,
) -> Result<State, String> {
    let command: Command =
        serde_json::from_value(command).map_err(|e| format!("invalid command: {e}"))?;
    let (tx, rx) = oneshot::channel();
    daemon
        .tx
        .send((command, tx))
        .await
        .map_err(|_| "Connection closed".to_string())?;
    tokio::time::timeout(Duration::from_secs(15), rx)
        .await
        .map_err(|_| "quantumd is not responding".to_string())?
        .map_err(|_| "Lost connection to quantumd".to_string())?
}

/// Frequency response for the EQ curve (same computation as the daemon).
#[tauri::command]
fn eq_curve(settings: AudioSettings, points: usize) -> Vec<(f64, f64)> {
    audio::response_curve(&settings, points.clamp(2, 1000))
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let (tx, rx) = mpsc::channel(32);
            app.manage(Daemon { tx });
            tauri::async_runtime::spawn(connection_loop(app.handle().clone(), rx));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call, eq_curve])
        .run(tauri::generate_context!())
        .expect("failed to start the Tauri application");
}
