//! Port of Symfony\Component\Notifier\Bridge\Smsbox\Enum\Charset.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsbox-notifier Enum/Charset.php

/// `enum Charset: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charset {
    /// `case Iso1 = 'iso-8859-1'`.
    Iso1,
    /// `case Iso15 = 'iso-8859-15'`.
    Iso15,
    /// `case Utf8 = 'utf-8'`.
    Utf8,
}

impl Charset {
    /// `->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Iso1 => "iso-8859-1",
            Self::Iso15 => "iso-8859-15",
            Self::Utf8 => "utf-8",
        }
    }
}
