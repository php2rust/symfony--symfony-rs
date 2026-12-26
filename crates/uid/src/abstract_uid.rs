//! Port of Symfony\Component\Uid\AbstractUid.php and
//! HashableInterface.php: what UUIDs and ULIDs share (the formats, the
//! comparison).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid AbstractUid.php HashableInterface.php TimeBasedUidInterface.php TimeOrderedUidInterface.php

use std::cmp::Ordering;

use crate::binary_util::{self, BASE58};

/// The lowercase base-32 digits of `base_convert()`, and the Crockford
/// digits a ULID writes for them.
const BASE32_LOWER: &[u8] = b"abcdefghijklmnopqrstuv";
const CROCKFORD: &[u8] = b"ABCDEFGHJKMNPQRSTVWXYZ";

/// `base_convert($number, $from, $to)` for numbers below 2^128:
/// characters that are not digits of `from` are ignored, as PHP does
/// (with a deprecation).
pub(crate) fn base_convert(number: &str, from: u32, to: u32) -> String {
    let mut value: u128 = 0;
    for c in number.chars() {
        if let Some(d) = c.to_digit(36).filter(|&d| d < from) {
            value = value
                .wrapping_mul(u128::from(from))
                .wrapping_add(u128::from(d));
        }
    }
    if value == 0 {
        return "0".to_owned();
    }
    let mut digits = Vec::new();
    while value > 0 {
        let d = u32::try_from(value % u128::from(to)).unwrap_or(0);
        digits.push(char::from_digit(d, to).unwrap_or('0'));
        value /= u128::from(to);
    }
    digits.iter().rev().collect()
}

/// `str_pad($s, $width, '0', STR_PAD_LEFT)`, as `sprintf('%0Ns')`.
pub(crate) fn zero_pad(s: &str, width: usize) -> String {
    format!("{s:0>width$}")
}

/// `strtr($s, 'abcdefghijklmnopqrstuv', 'ABCDEFGHJKMNPQRSTVWXYZ')`.
pub(crate) fn to_crockford(s: &str) -> String {
    s.bytes()
        .map(|b| match BASE32_LOWER.iter().position(|&c| c == b) {
            Some(i) => char::from(CROCKFORD[i]),
            None => char::from(b),
        })
        .collect()
}

/// `strtr($s, 'ABCDEFGHJKMNPQRSTVWXYZ', 'abcdefghijklmnopqrstuv')`.
pub(crate) fn from_crockford(s: &str) -> String {
    s.bytes()
        .map(|b| match CROCKFORD.iter().position(|&c| c == b) {
            Some(i) => char::from(BASE32_LOWER[i]),
            None => char::from(b),
        })
        .collect()
}

/// `bin2hex($bytes)`.
pub(crate) fn bin2hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// `hex2bin($hex)`: `None` (PHP's false, with a warning) for an odd
/// length or a character that is not a hex digit.
pub(crate) fn hex2bin(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    hex.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let text = std::str::from_utf8(pair).ok()?;
            u8::from_str_radix(text, 16).ok()
        })
        .collect()
}

/// `substr($s, $start, $length)` on ASCII text: what is in range.
pub(crate) fn substr(s: &str, start: usize, length: usize) -> &str {
    let start = start.min(s.len());
    let end = start.saturating_add(length).min(s.len());
    s.get(start..end).unwrap_or("")
}

/// The binary form of 32 hex digits, split as `toBase32()` reads them:
/// 26 Crockford base-32 digits.
pub(crate) fn hex_to_base32(hex: &str) -> String {
    let uid = format!(
        "{}{}{}{}{}{}{}",
        zero_pad(&base_convert(substr(hex, 0, 2), 16, 32), 2),
        zero_pad(&base_convert(substr(hex, 2, 5), 16, 32), 4),
        zero_pad(&base_convert(substr(hex, 7, 5), 16, 32), 4),
        zero_pad(&base_convert(substr(hex, 12, 5), 16, 32), 4),
        zero_pad(&base_convert(substr(hex, 17, 5), 16, 32), 4),
        zero_pad(&base_convert(substr(hex, 22, 5), 16, 32), 4),
        zero_pad(&base_convert(substr(hex, 27, 5), 16, 32), 4),
    );
    to_crockford(&uid)
}

/// 32 hex digits as `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`.
pub(crate) fn hex_to_rfc4122(hex: &str) -> String {
    format!(
        "{}-{}-{}-{}-{}",
        substr(hex, 0, 8),
        substr(hex, 8, 4),
        substr(hex, 12, 4),
        substr(hex, 16, 4),
        substr(hex, 20, 12)
    )
}

/// `AbstractUid`: a UUID or a ULID.
pub trait AbstractUid: std::fmt::Debug + Send + Sync {
    /// `$this->uid`: the canonical text.
    fn uid(&self) -> &str;

    /// `$this::class`.
    fn class(&self) -> &str;

    /// `toBinary()`: the 16 bytes.
    fn to_binary(&self) -> Vec<u8>;

    /// `toBase58()`: 22 characters.
    fn to_base58(&self) -> String {
        zero_pad(&binary_util::to_base(&self.to_binary(), BASE58), 22).replace('0', "1")
    }

    /// `toBase32()`: 26 Crockford characters.
    fn to_base32(&self) -> String {
        hex_to_base32(&bin2hex(&self.to_binary()))
    }

    /// `toRfc4122()`: `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`.
    fn to_rfc4122(&self) -> String {
        hex_to_rfc4122(&bin2hex(&self.to_binary()))
    }

    /// `toHex()`: `0x` and 32 hex digits.
    fn to_hex(&self) -> String {
        format!("0x{}", bin2hex(&self.to_binary()))
    }

    /// `equals($other)`: `None` stands for a value that is not an
    /// `AbstractUid` (never equal).
    fn equals(&self, other: Option<&dyn AbstractUid>) -> bool {
        other.is_some_and(|other| self.uid() == other.uid())
    }

    /// `hash()`.
    fn hash(&self) -> &str {
        self.uid()
    }

    /// `compare($other)`: the difference of the lengths, else -1, 0 or 1.
    fn compare(&self, other: &dyn AbstractUid) -> i64 {
        let (a, b) = (self.uid(), other.uid());
        let lengths =
            i64::try_from(a.len()).unwrap_or(i64::MAX) - i64::try_from(b.len()).unwrap_or(i64::MAX);
        if lengths != 0 {
            return lengths;
        }
        match a.as_bytes().cmp(b.as_bytes()) {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        }
    }

    /// `toString()` and `__toString()`, also `jsonSerialize()`.
    fn to_string(&self) -> String {
        self.uid().to_owned()
    }
}
