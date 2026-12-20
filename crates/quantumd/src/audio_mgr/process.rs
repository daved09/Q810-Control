use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rustix::process::{kill_process, set_parent_process_death_signal, Pid, Signal};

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
    // SAFETY: prctl is a single async-signal-safe syscall, no allocation; the filter should die with the daemon.
    unsafe {
        cmd.pre_exec(|| {
            let _ = set_parent_process_death_signal(Some(Signal::TERM));
            Ok(())
        });
    }
    cmd.spawn()
}

pub(super) fn stop(mut p: Proc) {
    let _ = kill_process(Pid::from_child(&p.child), Signal::TERM);
    for _ in 0..20 {
        if let Ok(Some(_)) = p.child.try_wait() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = p.child.kill();
    let _ = p.child.wait();
}
