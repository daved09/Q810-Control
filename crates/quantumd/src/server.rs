// --- Socket ------------------------------------------------------------------

use std::sync::Arc;

use anyhow::{Context, Result};
use quantum_core::ipc::{self, Command, Request, ServerMsg};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{broadcast, mpsc};

use crate::commands::handle;
use crate::state::Shared;

pub(crate) async fn serve_client(shared: Arc<Shared>, stream: UnixStream) {
    let (rd, mut wr) = stream.into_split();
    let (out_tx, mut out_rx) = mpsc::channel::<String>(64);
    let writer = tokio::spawn(async move {
        while let Some(mut line) = out_rx.recv().await {
            line.push('\n');
            if wr.write_all(line.as_bytes()).await.is_err() {
                break;
            }
        }
    });
    let mut lines = BufReader::new(rd).lines();
    let mut subscriber = None;
    while let Ok(Some(line)) = lines.next_line().await {
        let req: Request = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                let msg = ServerMsg::Reply {
                    id: 0,
                    error: Some(format!("invalid request: {e}")),
                    state: Box::new(shared.snapshot()),
                };
                let _ = out_tx.send(serde_json::to_string(&msg).unwrap()).await;
                continue;
            }
        };
        if req.command == Command::Subscribe && subscriber.is_none() {
            let mut rx = shared.tx.subscribe();
            let tx = out_tx.clone();
            subscriber = Some(tokio::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(state) => {
                            let msg = ServerMsg::State {
                                state: Box::new(state),
                            };
                            if tx.send(serde_json::to_string(&msg).unwrap()).await.is_err() {
                                break;
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => break,
                    }
                }
            }));
        }
        let sh = shared.clone();
        let id = req.id;
        let result = tokio::task::spawn_blocking(move || handle(&sh, req.command))
            .await
            .unwrap_or_else(|e| Err(format!("internal error: {e}")));
        let msg = ServerMsg::Reply {
            id,
            error: result.err(),
            state: Box::new(shared.snapshot()),
        };
        if out_tx
            .send(serde_json::to_string(&msg).unwrap())
            .await
            .is_err()
        {
            break;
        }
    }
    // The subscriber holds an out_tx clone; without abort the writer lingers until the next broadcast.
    if let Some(t) = subscriber {
        t.abort();
    }
    drop(out_tx);
    let _ = writer.await;
}

/// Exit code when a daemon is already running. The systemd unit exempts it from
/// `Restart=on-failure` via `RestartPreventExitStatus`, otherwise there'd be a restart loop.
const EXIT_ALREADY_RUNNING: i32 = 3;

pub(crate) fn bind_socket() -> Result<UnixListener> {
    let path = ipc::socket_path();
    if path.exists() {
        // Is a daemon already running? Otherwise it's a stale file.
        if std::os::unix::net::UnixStream::connect(&path).is_ok() {
            eprintln!("Error: quantumd is already running ({})", path.display());
            std::process::exit(EXIT_ALREADY_RUNNING);
        }
        let _ = std::fs::remove_file(&path);
    }
    let l = UnixListener::bind(&path).with_context(|| format!("Socket {}", path.display()))?;
    // Only the owning user may control it.
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    Ok(l)
}
