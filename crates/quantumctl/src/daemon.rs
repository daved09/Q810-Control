//! Connection to the `quantumd` daemon.

use anyhow::{anyhow, Context, Result};
use quantum_core::audio::AudioSettings;
use quantum_core::ipc::{Client, Command as Ipc, State};

pub fn connect() -> Result<Client> {
    Client::connect().context("Daemon quantumd is not running (systemctl --user start quantumd)")
}

pub fn call(c: &mut Client, cmd: Ipc) -> Result<State> {
    c.call(cmd).map_err(|e| anyhow!(e))
}

/// Connects and sends a single command.
pub fn request(cmd: Ipc) -> Result<State> {
    call(&mut connect()?, cmd)
}

/// Reads the current audio settings, changes them with `f` and sends them back.
pub fn update_audio(f: impl FnOnce(&mut AudioSettings)) -> Result<State> {
    let mut c = connect()?;
    let mut settings = call(&mut c, Ipc::GetState)?.audio;
    f(&mut settings);
    call(&mut c, Ipc::SetAudio { settings })
}

/// Audio settings from the daemon, or defaults if it isn't running.
pub fn audio_settings_or_default() -> AudioSettings {
    Client::connect()
        .ok()
        .and_then(|mut c| c.call(Ipc::GetState).ok())
        .map(|s| s.audio)
        .unwrap_or_default()
}

/// `quantumctl ipc`: sends a command and prints the state as a single JSON line.
///
/// With `wait`, it subscribes first and then waits for a *changed* state message
/// (at most `wait` seconds). This lets a client without its own socket code see changes
/// immediately by calling the command in a loop. With `since` (checksum of the
/// last seen state, see [`fnv1a_hex`]) no change between two calls is lost either:
/// if the current state differs, the reply comes immediately.
pub fn cmd_ipc(request: Option<&str>, wait: Option<u64>, since: Option<&str>) -> Result<()> {
    let cmd: Ipc = match request {
        Some(r) => serde_json::from_str(r).with_context(|| format!("invalid command: {r}"))?,
        None => Ipc::GetState,
    };
    let mut c = connect()?;
    if wait.is_some() {
        call(&mut c, Ipc::Subscribe)?;
    }
    let mut state = call(&mut c, cmd)?;
    let mut line = serde_json::to_string(&state)?;
    let known = since.map_or(true, |h| h.eq_ignore_ascii_case(&fnv1a_hex(&line)));
    if let (Some(secs), true) = (wait, known) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match c.next_state(left).map_err(|e| anyhow!(e))? {
                Some(s) if s != state => {
                    state = s;
                    line = serde_json::to_string(&state)?;
                    break;
                }
                Some(_) => continue,
                None => break,
            }
        }
    }
    println!("{line}");
    Ok(())
}

/// FNV-1a (32 bit) over the UTF-8 bytes, as 8 hex digits. Simple enough to recompute
/// in JavaScript in the Plasma widget.
pub fn fnv1a_hex(s: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn fnv1a() {
        assert_eq!(super::fnv1a_hex(""), "811c9dc5");
        assert_eq!(super::fnv1a_hex("a"), "e40c292c");
        assert_eq!(super::fnv1a_hex("ä"), "199de0e2");
    }
}
