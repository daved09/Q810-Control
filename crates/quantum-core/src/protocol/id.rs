//! Report IDs. GET/SET are feature reports, IN_* are input reports (notifications).

pub const ANC_GET: u8 = 0x45;
pub const ANC_SET: u8 = 0x46;
pub const BT_STATE: u8 = 0x47;
pub const BATTERY: u8 = 0x49;
pub const LIGHT_GET: u8 = 0x4A;
pub const LIGHT_SET: u8 = 0x4B;
pub const LIGHT_ANIMATION: u8 = 0x4C;
pub const LIGHT_KEYFRAME: u8 = 0x4D;
pub const HW_VERSION: u8 = 0x50;
pub const FW_VERSION: u8 = 0x51;
pub const BT_DEVICE_NAME: u8 = 0x5B;
pub const SERIAL: u8 = 0x61;
pub const SIDETONE_GET: u8 = 0x5C;
pub const SIDETONE_SET: u8 = 0x5D;
pub const BALANCE: u8 = 0x62;
pub const MIC_STATE: u8 = 0x67;
pub const WIRELESS: u8 = 0x68;
pub const AUTO_OFF: u8 = 0x75;

pub const IN_ANC: u8 = 0x02;
pub const IN_BT_STATE: u8 = 0x03;
pub const IN_MIC: u8 = 0x06;
pub const IN_LIGHT: u8 = 0x07;
pub const IN_BATTERY: u8 = 0x08;
pub const IN_WIRELESS: u8 = 0x09;
pub const IN_BALANCE: u8 = 0x10;
