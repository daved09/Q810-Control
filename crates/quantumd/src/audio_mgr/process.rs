use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::slot::Slot;

pub(super) struct Proc {
    pub(super) child: Child,
    pub(super) key: String,
    pub(super) started: Instant,
}

fn runtime_dir() -> PathBuf {
    quantum_core::ipc::socket_path().with_file_name("quantum810")
}

pub(super) fn spawn(slot: Slot, conf: &serde_json::Value) -> std::io::Result<Child> {
    let dir = runtime_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{}.conf", slot.name()));
    std::fs::write(&path, serde_json::to_string_pretty(conf)?)?;
    let mut cmd = Command::new("pipewire");
    cmd.arg("-c")
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    // SAFETY: prctl is async-signal-safe; the filter should die together with the daemon.
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    cmd.spawn()
}

pub(super) fn stop(mut p: Proc) {
    // SAFETY: signal to our own child process.
    unsafe { libc::kill(p.child.id() as i32, libc::SIGTERM) };
    for _ in 0..20 {
        if let Ok(Some(_)) = p.child.try_wait() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = p.child.kill();
    let _ = p.child.wait();
}
