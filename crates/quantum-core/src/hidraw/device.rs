//! Real hidraw device: opening, reading input reports, feature reports via ioctl.

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::discovery::find_devices;
use super::ioctl::{hidiocgfeature, hidiocsfeature};
use super::transport::Transport;
use crate::Error;

pub struct HidRaw {
    file: File,
    path: PathBuf,
}

impl HidRaw {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref().to_path_buf();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|e| match e.kind() {
                io::ErrorKind::PermissionDenied => Error::Permission(path.clone()),
                _ => Error::Io(format!("cannot open {}: {e}", path.display())),
            })?;
        Ok(HidRaw { file, path })
    }

    /// Opens the first dongle found.
    pub fn open_first() -> Result<Self, Error> {
        let dev = find_devices().into_iter().next().ok_or(Error::NotFound)?;
        Self::open(dev.path)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn raw_fd(&self) -> i32 {
        self.file.as_raw_fd()
    }

    /// Waits up to `timeout` for an input report. `None` = no limit.
    pub fn read_input(&mut self, timeout: Option<Duration>) -> Result<Option<Vec<u8>>, Error> {
        let mut pfd = libc::pollfd {
            fd: self.raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let ms = timeout
            .map(|t| t.as_millis().min(i32::MAX as u128) as i32)
            .unwrap_or(-1);
        // SAFETY: pfd is a valid pollfd for the duration of the call.
        let rc = unsafe { libc::poll(&mut pfd, 1, ms) };
        if rc < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                return Ok(None);
            }
            return Err(Error::Io(format!("poll: {e}")));
        }
        if rc == 0 {
            return Ok(None);
        }
        if pfd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 {
            return Err(Error::Disconnected);
        }
        let mut buf = [0u8; 64];
        match self.file.read(&mut buf) {
            Ok(0) => Err(Error::Disconnected),
            Ok(n) => Ok(Some(buf[..n].to_vec())),
            Err(e) if e.raw_os_error() == Some(libc::ENODEV) => Err(Error::Disconnected),
            Err(e) => Err(Error::Io(format!("read: {e}"))),
        }
    }
}

fn os_err(what: String) -> Error {
    let e = io::Error::last_os_error();
    match e.raw_os_error() {
        Some(libc::ENODEV) => Error::Disconnected,
        _ => Error::Io(format!("{what}: {e}")),
    }
}

impl Transport for HidRaw {
    fn get_feature(&mut self, report_id: u8, len: usize) -> Result<Vec<u8>, Error> {
        let mut buf = vec![0u8; 1 + len];
        buf[0] = report_id;
        // SAFETY: buf is as large as specified in the ioctl code.
        let rc = unsafe {
            libc::ioctl(
                self.raw_fd(),
                hidiocgfeature(buf.len()) as _,
                buf.as_mut_ptr(),
            )
        };
        if rc < 0 {
            return Err(os_err(format!("GET 0x{report_id:02X}")));
        }
        if rc <= 1 {
            return Err(Error::NoData(report_id));
        }
        // The kernel returns the report ID in buf[0] as well.
        Ok(buf[1..].to_vec())
    }

    fn set_feature(&mut self, data: &[u8]) -> Result<(), Error> {
        let mut buf = data.to_vec();
        let rid = buf.first().copied().unwrap_or(0);
        // SAFETY: as above.
        let rc = unsafe {
            libc::ioctl(
                self.raw_fd(),
                hidiocsfeature(buf.len()) as _,
                buf.as_mut_ptr(),
            )
        };
        if rc < 0 {
            return Err(os_err(format!("SET 0x{rid:02X}")));
        }
        Ok(())
    }
}
