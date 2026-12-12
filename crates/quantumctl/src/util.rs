//! Parsers for command-line values and small formatting helpers.

use anyhow::{bail, Context, Result};

/// `RRGGBB` or `#RRGGBB` → (r, g, b)
pub fn parse_color(s: &str) -> Result<(u8, u8, u8)> {
    let t = s.trim_start_matches('#');
    if t.len() != 6 {
        bail!("invalid color '{s}', expected RRGGBB");
    }
    let v = u32::from_str_radix(t, 16).with_context(|| format!("invalid color '{s}'"))?;
    Ok(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// Decimal, or hexadecimal with a `0x` prefix.
pub fn parse_u8(s: &str) -> Result<u8> {
    let r = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u8::from_str_radix(h, 16),
        None => s.parse(),
    };
    r.with_context(|| format!("'{s}' is not a report ID"))
}

/// Hex bytes, spaces are ignored: `"01 ff"` → `[0x01, 0xFF]`
pub fn parse_hex(s: &str) -> Result<Vec<u8>> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if t.len() % 2 != 0 {
        bail!("hex value with odd length");
    }
    (0..t.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&t[i..i + 2], 16).context("invalid hex"))
        .collect()
}

/// Bytes as `"01 FF …"`.
pub fn hex(v: &[u8]) -> String {
    v.iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Current local time as `HH:MM:SS`.
pub fn time_hms() -> String {
    let mut t: libc::time_t = 0;
    let mut tm = std::mem::MaybeUninit::<libc::tm>::zeroed();
    // SAFETY: time only writes to t, localtime_r only to tm; tm is initialized afterwards.
    unsafe {
        libc::time(&mut t);
        libc::localtime_r(&t, tm.as_mut_ptr());
        let tm = tm.assume_init();
        format!("{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color() {
        assert_eq!(parse_color("FF6600").unwrap(), (0xFF, 0x66, 0x00));
        assert_eq!(parse_color("#0a0B0c").unwrap(), (0x0A, 0x0B, 0x0C));
        assert!(parse_color("FFF").is_err());
        assert!(parse_color("GG0000").is_err());
    }

    #[test]
    fn report_id() {
        assert_eq!(parse_u8("0x49").unwrap(), 0x49);
        assert_eq!(parse_u8("0X4a").unwrap(), 0x4A);
        assert_eq!(parse_u8("73").unwrap(), 73);
        assert!(parse_u8("256").is_err());
    }

    #[test]
    fn hex_roundtrip() {
        let v = parse_hex("01 ff 7A").unwrap();
        assert_eq!(v, [0x01, 0xFF, 0x7A]);
        assert_eq!(hex(&v), "01 FF 7A");
        assert!(parse_hex("123").is_err());
    }
}
