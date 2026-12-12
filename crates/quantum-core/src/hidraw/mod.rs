//! Access to the control interface via /dev/hidrawN (feature reports via ioctl).

mod device;
mod discovery;
mod dry_run;
mod ioctl;
mod transport;

pub use device::HidRaw;
#[allow(unused_imports)]
pub(crate) use discovery::find_devices_in;
pub use discovery::{find_devices, DeviceInfo};
pub use dry_run::DryRun;
pub use transport::Transport;
