//! Device discovery via sysfs (/sys/class/hidraw).

use std::path::{Path, PathBuf};

use crate::protocol::{PRODUCT_ID_DONGLE, USAGE_PAGE, VENDOR_ID};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub path: PathBuf,
    pub vendor_id: u16,
    pub product_id: u16,
}

/// Finds the hidraw nodes of the control interface (usage page 0xFF13) of all matching dongles.
pub fn find_devices() -> Vec<DeviceInfo> {
    find_devices_in(Path::new("/sys/class/hidraw"), Path::new("/dev"))
}

pub(crate) fn find_devices_in(sys_root: &Path, dev_root: &Path) -> Vec<DeviceInfo> {
    let Ok(entries) = std::fs::read_dir(sys_root) else {
        return Vec::new();
    };
    let mut names: Vec<_> = entries.flatten().map(|e| e.file_name()).collect();
    names.sort_by_key(|n| {
        let s = n.to_string_lossy();
        s.trim_start_matches("hidraw")
            .parse::<u32>()
            .unwrap_or(u32::MAX)
    });
    let mut found = Vec::new();
    for name in names {
        let dir = sys_root.join(&name).join("device");
        let Ok(uevent) = std::fs::read_to_string(dir.join("uevent")) else {
            continue;
        };
        let Some((vid, pid)) = parse_hid_id(&uevent) else {
            continue;
        };
        if vid != VENDOR_ID || pid != PRODUCT_ID_DONGLE {
            continue;
        }
        let rdesc = std::fs::read(dir.join("report_descriptor")).unwrap_or_default();
        if !has_usage_page(&rdesc, USAGE_PAGE) {
            continue;
        }
        found.push(DeviceInfo {
            path: dev_root.join(&name),
            vendor_id: vid,
            product_id: pid,
        });
    }
    found
}

/// `HID_ID=0003:00000ECB:00002069` → (0x0ECB, 0x2069)
fn parse_hid_id(uevent: &str) -> Option<(u16, u16)> {
    let v = uevent.lines().find_map(|l| l.strip_prefix("HID_ID="))?;
    let mut it = v.split(':');
    let _bus = it.next()?;
    let vid = u32::from_str_radix(it.next()?, 16).ok()?;
    let pid = u32::from_str_radix(it.next()?, 16).ok()?;
    Some((vid as u16, pid as u16))
}

/// Looks for the item "Usage Page (16 bit)" = `06 lo hi` in the report descriptor.
fn has_usage_page(rdesc: &[u8], page: u16) -> bool {
    let [lo, hi] = page.to_le_bytes();
    rdesc.windows(3).any(|w| w == [0x06, lo, hi])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hid_id_and_usage_page() {
        assert_eq!(
            parse_hid_id("DRIVER=hid-generic\nHID_ID=0003:00000ECB:00002069\n"),
            Some((0x0ECB, 0x2069))
        );
        assert!(has_usage_page(
            &[0x05, 0x01, 0x06, 0x13, 0xFF, 0x09, 0x01],
            0xFF13
        ));
        assert!(!has_usage_page(&[0x05, 0x0C], 0xFF13));
    }

    #[test]
    fn finds_device_in_fake_sysfs() {
        let root = std::env::temp_dir().join(format!("qtest-sysfs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (n, id, rdesc) in [
            ("hidraw3", "0003:0000046D:0000C52B", vec![0x05, 0x01]),
            ("hidraw11", "0003:00000ECB:00002069", vec![0x06, 0x13, 0xFF]),
            ("hidraw10", "0003:00000ECB:00002069", vec![0x05, 0x0C]),
        ] {
            let d = root.join(n).join("device");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("uevent"), format!("HID_ID={id}\n")).unwrap();
            std::fs::write(d.join("report_descriptor"), rdesc).unwrap();
        }
        let found = find_devices_in(&root, Path::new("/dev"));
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, Path::new("/dev/hidraw11"));
    }
}
