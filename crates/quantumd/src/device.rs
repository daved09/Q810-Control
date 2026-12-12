// --- Device ------------------------------------------------------------------

use std::sync::Arc;
use std::time::{Duration, Instant};

use quantum_core::protocol::{self, Event};
use quantum_core::{find_devices, Error, Headset, HidRaw};

use crate::state::{refresh, Shared};

pub(crate) fn device_thread(shared: Arc<Shared>) {
    let mut last_err: Option<String> = None;
    loop {
        let opened = find_devices()
            .into_iter()
            .next()
            .ok_or(Error::NotFound)
            .and_then(|d| {
                Ok((
                    d.path.clone(),
                    HidRaw::open(&d.path)?,
                    HidRaw::open(&d.path)?,
                ))
            });
        let (path, mut reader, mut cmd) = match opened {
            Ok(v) => v,
            Err(e) => {
                let msg = e.to_string();
                if last_err.as_deref() != Some(&msg) {
                    eprintln!("quantumd: {msg}");
                    let mut inner = shared.inner.lock().unwrap();
                    inner.state.device_connected = false;
                    inner.state.device_error = Some(msg.clone());
                    shared.publish(&inner);
                    last_err = Some(msg);
                }
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
        };
        last_err = None;
        eprintln!("quantumd: dongle at {}", path.display());
        {
            let status = Headset::new(&mut cmd).status();
            let mut inner = shared.inner.lock().unwrap();
            inner.state.device_connected = true;
            inner.state.device_path = Some(path.clone());
            inner.state.device_error = None;
            inner.state.status = status;
            inner.cmd_dev = Some(cmd);
            shared.publish(&inner);
        }
        let mut last_poll = Instant::now();
        loop {
            match reader.read_input(Some(Duration::from_secs(1))) {
                Ok(Some(data)) => {
                    let Some(ev) = protocol::parse_input(&data) else {
                        continue;
                    };
                    let mut inner = shared.inner.lock().unwrap();
                    inner.state.status.apply(&ev);
                    // Headset switched on / reconnected → re-read everything.
                    if ev == Event::Wireless(true) {
                        std::thread::sleep(Duration::from_millis(300));
                        refresh(&mut inner);
                    }
                    shared.publish(&inner);
                }
                Ok(None) => {}
                Err(Error::Disconnected) => break,
                Err(e) => {
                    eprintln!("quantumd: {e}");
                    break;
                }
            }
            // Re-read the battery now and then in case no notification arrives.
            if last_poll.elapsed() > Duration::from_secs(60) {
                last_poll = Instant::now();
                let mut inner = shared.inner.lock().unwrap();
                let before = inner.state.status.clone();
                if let Some(dev) = inner.cmd_dev.as_mut() {
                    let mut h = Headset::new(dev);
                    if let Ok(b) = h.battery() {
                        inner.state.status.battery_percent = Some(b);
                    }
                }
                if inner.state.status != before {
                    shared.publish(&inner);
                }
            }
        }
        eprintln!("quantumd: dongle disconnected");
        let mut inner = shared.inner.lock().unwrap();
        inner.cmd_dev = None;
        inner.state.device_connected = false;
        inner.state.device_path = None;
        inner.state.status = Default::default();
        shared.publish(&inner);
        drop(inner);
        std::thread::sleep(Duration::from_secs(1));
    }
}
