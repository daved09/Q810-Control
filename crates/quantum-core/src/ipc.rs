//! Messages between `quantumd` and clients (CLI, GUI).
//!
//! Transport: Unix socket `$XDG_RUNTIME_DIR/quantum810.sock`, one JSON message per line.
//! The client sends [`Request`]s with a freely chosen `id`; the daemon replies with
//! [`ServerMsg::Reply`] (same `id`) and sends subscribers a [`ServerMsg::State`] on every change.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::audio::{AudioSettings, JblNodes};
use crate::protocol::{Anc, LightingGroup, Sidetone, Status};

pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", rustix::process::getuid().as_raw())));
    dir.join("quantum810.sock")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    GetState,
    /// Send state changes from now on.
    Subscribe,
    /// Re-read the device state.
    Refresh,
    SetAnc {
        mode: Anc,
    },
    SetSidetone {
        level: Sidetone,
    },
    SetAutoOff {
        minutes: u16,
    },
    SetLight {
        on: bool,
    },
    SetLighting {
        groups: Vec<LightingGroup>,
    },
    ApplyLightPreset {
        name: String,
    },
    /// Complete audio settings; the daemon applies live whatever can be applied live.
    SetAudio {
        settings: AudioSettings,
    },
    ApplyEqPreset {
        name: String,
    },
    /// Save the current EQ gains as a custom preset (overwrites one with the same name).
    SaveEqPreset {
        name: String,
    },
    /// Delete a custom EQ preset.
    DeleteEqPreset {
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    #[serde(flatten)]
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Reply {
        id: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        state: Box<State>,
    },
    State {
        state: Box<State>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioStatus {
    pub game_running: bool,
    pub surround_running: bool,
    pub mic_running: bool,
    pub rnnoise_available: bool,
    pub hrtf_files: Vec<PathBuf>,
    pub nodes: JblNodes,
    pub preamp_db: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub device_connected: bool,
    pub device_path: Option<PathBuf>,
    pub device_error: Option<String>,
    pub status: Status,
    pub audio: AudioSettings,
    pub audio_status: AudioStatus,
    pub eq_presets: Vec<crate::presets::EqPreset>,
    pub light_presets: Vec<String>,
}

/// Simple blocking client (for the CLI).
pub struct Client {
    reader: std::io::BufReader<std::os::unix::net::UnixStream>,
    writer: std::os::unix::net::UnixStream,
    next_id: u64,
}

impl Client {
    pub fn connect() -> std::io::Result<Self> {
        let s = std::os::unix::net::UnixStream::connect(socket_path())?;
        s.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
        Ok(Client {
            reader: std::io::BufReader::new(s.try_clone()?),
            writer: s,
            next_id: 1,
        })
    }

    /// Sends a command and waits for the matching reply.
    pub fn call(&mut self, command: Command) -> Result<State, String> {
        use std::io::{BufRead, Write};
        let id = self.next_id;
        self.next_id += 1;
        let mut line =
            serde_json::to_string(&Request { id, command }).map_err(|e| e.to_string())?;
        line.push('\n');
        self.writer
            .write_all(line.as_bytes())
            .map_err(|e| e.to_string())?;
        loop {
            let mut buf = String::new();
            if self.reader.read_line(&mut buf).map_err(|e| e.to_string())? == 0 {
                return Err("daemon closed the connection".into());
            }
            match serde_json::from_str::<ServerMsg>(&buf) {
                Ok(ServerMsg::Reply {
                    id: rid,
                    error,
                    state,
                }) if rid == id => {
                    return match error {
                        Some(e) => Err(e),
                        None => Ok(*state),
                    };
                }
                Ok(_) => continue,
                Err(e) => return Err(format!("invalid reply: {e}")),
            }
        }
    }

    /// Waits up to `timeout` for the next state the daemon sends on its own
    /// (only after [`Command::Subscribe`]). `Ok(None)` on timeout.
    pub fn next_state(&mut self, timeout: std::time::Duration) -> Result<Option<State>, String> {
        use std::io::BufRead;
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            // The timeout applies to the socket, so to the reader too (same file descriptor).
            self.writer
                .set_read_timeout(Some(left))
                .map_err(|e| e.to_string())?;
            let mut buf = String::new();
            match self.reader.read_line(&mut buf) {
                Ok(0) => return Err("daemon closed the connection".into()),
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(None)
                }
                Err(e) => return Err(e.to_string()),
            }
            if let Ok(ServerMsg::State { state }) = serde_json::from_str::<ServerMsg>(&buf) {
                return Ok(Some(*state));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_wire_format() {
        let r = Request {
            id: 7,
            command: Command::SetAnc {
                mode: Anc::TalkThrough,
            },
        };
        let s = serde_json::to_string(&r).unwrap();
        assert_eq!(s, r#"{"id":7,"cmd":"set_anc","mode":"talkthrough"}"#);
        assert_eq!(serde_json::from_str::<Request>(&s).unwrap(), r);
        let g: Request = serde_json::from_str(r#"{"id":1,"cmd":"get_state"}"#).unwrap();
        assert_eq!(g.command, Command::GetState);
    }
}
