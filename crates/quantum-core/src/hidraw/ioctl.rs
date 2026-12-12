//! ioctl numbers for HIDIOCSFEATURE/HIDIOCGFEATURE.

const IOC_WRITE: libc::c_ulong = 1;
const IOC_READ: libc::c_ulong = 2;

const fn ioc(dir: libc::c_ulong, ty: u8, nr: u8, size: usize) -> libc::c_ulong {
    (dir << 30)
        | ((size as libc::c_ulong) << 16)
        | ((ty as libc::c_ulong) << 8)
        | nr as libc::c_ulong
}

pub(super) fn hidiocsfeature(len: usize) -> libc::c_ulong {
    ioc(IOC_WRITE | IOC_READ, b'H', 0x06, len)
}

pub(super) fn hidiocgfeature(len: usize) -> libc::c_ulong {
    ioc(IOC_WRITE | IOC_READ, b'H', 0x07, len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ioctl_numbers_match_kernel() {
        // HIDIOCGFEATURE(2) = _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x07, 2) = 0xC0024807
        assert_eq!(hidiocgfeature(2), 0xC002_4807);
        assert_eq!(hidiocsfeature(64), 0xC040_4806);
    }
}
