//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Kmip\ProtocolVersion.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Kmip/ProtocolVersion.php

/// The KMIP versions that the bridge speaks.
///
/// Versions before 1.4 have no field for the authentication tag or for the
/// associated data of Encrypt and Decrypt (1.0 and 1.1 do not have these
/// operations at all), so a client could not see a changed ciphertext.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolVersion {
    Version14,
    Version20,
    Version21,
}

impl ProtocolVersion {
    /// `ProtocolVersion::cases()`.
    pub const CASES: [Self; 3] = [Self::Version14, Self::Version20, Self::Version21];

    /// `$version->value`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Version14 => "1.4",
            Self::Version20 => "2.0",
            Self::Version21 => "2.1",
        }
    }

    /// The major and the minor number.
    pub const fn numbers(self) -> (i64, i64) {
        match self {
            Self::Version14 => (1, 4),
            Self::Version20 => (2, 0),
            Self::Version21 => (2, 1),
        }
    }

    /// `ProtocolVersion::tryFrom($value)`.
    pub fn try_from(value: &[u8]) -> Option<Self> {
        Self::CASES
            .into_iter()
            .find(|version| version.value().as_bytes() == value)
    }
}
