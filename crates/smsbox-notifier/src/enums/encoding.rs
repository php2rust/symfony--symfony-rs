//! Port of Symfony\Component\Notifier\Bridge\Smsbox\Enum\Encoding.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsbox-notifier Enum/Encoding.php

/// `enum Encoding: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// `case Default = 'default'`.
    Default,
    /// `case Unicode = 'unicode'`.
    Unicode,
    /// `case Auto = 'auto'`.
    Auto,
}

impl Encoding {
    /// `->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Unicode => "unicode",
            Self::Auto => "auto",
        }
    }
}
