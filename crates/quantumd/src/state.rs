use std::sync::Mutex;

use quantum_core::ipc::State;
use quantum_core::{Headset, HidRaw};
use tokio::sync::broadcast;

use crate::audio_mgr::AudioManager;

pub(crate) struct Inner {
    pub(crate) state: State,
    /// Handle for commands; a second handle reads the notifications in the device thread.
    pub(crate) cmd_dev: Option<HidRaw>,
}

pub(crate) struct Shared {
    pub(crate) inner: Mutex<Inner>,
    pub(crate) audio: Mutex<AudioManager>,
    pub(crate) tx: broadcast::Sender<State>,
}

impl Shared {
    pub(crate) fn publish(&self, inner: &Inner) {
        let _ = self.tx.send(inner.state.clone());
    }

    pub(crate) fn snapshot(&self) -> State {
        self.inner.lock().unwrap().state.clone()
    }
}

pub(crate) fn refresh(inner: &mut Inner) {
    if let Some(dev) = inner.cmd_dev.as_mut() {
        inner.state.status = Headset::new(dev).status();
    }
}
