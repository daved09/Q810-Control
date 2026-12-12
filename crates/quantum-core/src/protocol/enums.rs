//! Value types as u8 enums (device value ↔ CLI/JSON name).

use serde::{Deserialize, Serialize};

macro_rules! u8_enum {
    ($(#[$m:meta])* $name:ident { $($variant:ident = $val:expr),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name { $($variant = $val),+ }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.name())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let s = String::deserialize(d)?;
                Self::from_name(&s).ok_or_else(|| serde::de::Error::custom(format!(
                    "unknown value '{}' for {}", s, stringify!($name))))
            }
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn from_u8(v: u8) -> Option<Self> {
                match v { $($val => Some($name::$variant),)+ _ => None }
            }

            pub fn as_u8(self) -> u8 { self as u8 }

            /// Name as used in the CLI/JSON (snake_case).
            pub fn name(self) -> &'static str {
                match self { $($name::$variant => snake!($variant),)+ }
            }

            pub fn from_name(s: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.name().eq_ignore_ascii_case(s))
            }
        }
    };
}

// Small helper so that name() and serde produce the same identifiers.
macro_rules! snake {
    (Off) => {
        "off"
    };
    (Anc) => {
        "anc"
    };
    (TalkThrough) => {
        "talkthrough"
    };
    (AmbientAware) => {
        "ambient_aware"
    };
    (Low) => {
        "low"
    };
    (Medium) => {
        "medium"
    };
    (High) => {
        "high"
    };
    (Logo) => {
        "logo"
    };
    (Ring) => {
        "ring"
    };
    (Breathing) => {
        "breathing"
    };
    (Solid) => {
        "solid"
    };
    (Wave) => {
        "wave"
    };
    (Glitch) => {
        "glitch"
    };
    (SpinCw) => {
        "spin_cw"
    };
    (SpinCcw) => {
        "spin_ccw"
    };
    (Rise) => {
        "rise"
    };
}

u8_enum!(
    /// Noise cancelling. The Q810 supports off, ANC and talk-through.
    Anc { Off = 0, Anc = 1, TalkThrough = 2, AmbientAware = 3 }
);
u8_enum!(Sidetone { Off = 0, Low = 1, Medium = 2, High = 3 });
u8_enum!(LedGroup { Logo = 0, Ring = 1 });
u8_enum!(Effect { Breathing = 0, Solid = 1, Wave = 2, Glitch = 3, SpinCw = 4, SpinCcw = 5, Rise = 6 });

impl Anc {
    pub fn label(self) -> &'static str {
        match self {
            Anc::Off => "off",
            Anc::Anc => "ANC",
            Anc::TalkThrough => "Talk-Through",
            Anc::AmbientAware => "Ambient Aware",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_roundtrip() {
        assert_eq!(Anc::from_name("talkthrough"), Some(Anc::TalkThrough));
        assert_eq!(Anc::from_u8(1), Some(Anc::Anc));
        assert_eq!(Sidetone::High.as_u8(), 3);
        assert_eq!(Effect::from_name("spin_ccw"), Some(Effect::SpinCcw));
        assert_eq!(
            serde_json::to_string(&Anc::TalkThrough).unwrap(),
            "\"talkthrough\""
        );
        assert_eq!(
            serde_json::to_string(&Effect::SpinCw).unwrap(),
            "\"spin_cw\""
        );
    }
}
