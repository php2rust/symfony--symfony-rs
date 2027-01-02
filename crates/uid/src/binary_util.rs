//! Port of Symfony\Component\Uid\BinaryUtil.php: base conversion of byte
//! strings and the 60-bit UUID timestamps (100-ns intervals since
//! 1582-10-15) to and from dates. This port runs the 64-bit branches
//! (`PHP_INT_SIZE >= 8`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid BinaryUtil.php

use php2rs_compatibility_tools::date::DateTimeImmutable;

use crate::exception::{Error, Result};

/// `BinaryUtil::BASE10['']`.
pub const BASE10: &[u8] = b"0123456789";

/// `BinaryUtil::BASE58['']`.
pub const BASE58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// The number of 100-ns intervals between the UUID epoch 1582-10-15
/// 00:00:00 and the Unix epoch (RFC 9562, section 5.1).
pub const TIME_OFFSET_INT: i64 = 0x01b2_1dd2_1381_4000;

/// The largest 60-bit timestamp minus the offset above: 5236-03-31
/// 21:21:00.684697 UTC.
const TIME_MAX_INT: i64 = 0x0fff_ffff_ffff_ffff - TIME_OFFSET_INT;

/// The value of a digit in `alphabet`, as `$map[$digit]`: 0 (PHP's null)
/// for a digit the map lacks.
fn digit_value(alphabet: &[u8], digit: u8) -> u32 {
    alphabet
        .iter()
        .position(|&c| c == digit)
        .and_then(|i| u32::try_from(i).ok())
        .unwrap_or(0)
}

/// `BinaryUtil::toBase($bytes, $map)`: the bytes, read as big-endian
/// 16-bit words (`unpack('n*')`; a last odd byte is not read), in the
/// base of `alphabet`.
pub fn to_base(bytes: &[u8], alphabet: &[u8]) -> String {
    let base = u32::try_from(alphabet.len()).unwrap_or(u32::MAX).max(1);
    let mut words: Vec<u32> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|w| u32::from(w[0]) << 8 | u32::from(w[1]))
        .collect();
    let mut digits = Vec::new();

    while !words.is_empty() {
        let mut quotient = Vec::new();
        let mut remainder = 0_u32;

        for &word in &words {
            let carry = word + (remainder << 16);
            let digit = carry / base;
            remainder = carry % base;

            if digit != 0 || !quotient.is_empty() {
                quotient.push(digit);
            }
        }

        digits.push(alphabet[remainder as usize]);
        words = quotient;
    }

    digits.reverse();
    String::from_utf8_lossy(&digits).into_owned()
}

/// `BinaryUtil::fromBase($digits, $map)`: the bytes of a number written
/// in the base of `alphabet`, as big-endian 16-bit words (`pack('n*')`).
pub fn from_base(digits: &[u8], alphabet: &[u8]) -> Vec<u8> {
    let base = u32::try_from(alphabet.len()).unwrap_or(u32::MAX);
    let mut values: Vec<u32> = digits.iter().map(|&d| digit_value(alphabet, d)).collect();
    let mut words = Vec::new();

    while !values.is_empty() {
        let mut quotient = Vec::new();
        let mut remainder = 0_u32;

        for &value in &values {
            let carry = value + remainder * base;
            let digit = carry >> 16;
            remainder = carry & 0xffff;

            if digit != 0 || !quotient.is_empty() {
                quotient.push(digit);
            }
        }

        words.push(remainder);
        values = quotient;
    }

    words
        .iter()
        .rev()
        .flat_map(|&w| [(w >> 8) & 0xff, w & 0xff].map(|b| u8::try_from(b).unwrap_or(0)))
        .collect()
}

/// `BinaryUtil::hexToNumericString($time)`: the 100-ns intervals since
/// the Unix epoch of a UUID timestamp, at least 8 digits after the sign.
pub fn hex_to_numeric_string(time: &str) -> String {
    let intervals = i64::from_str_radix(time, 16).unwrap_or(0) - TIME_OFFSET_INT;
    let time = intervals.to_string();
    if time.len() < 9 {
        return match time.strip_prefix('-') {
            Some(digits) => format!("-{digits:0>8}"),
            None => format!("{time:0>8}"),
        };
    }
    time
}

/// `BinaryUtil::hexToDateTime($time)`.
///
/// # Errors
///
/// A date this port's `createFromFormat()` does not read.
pub fn hex_to_date_time(time: &str) -> Result<DateTimeImmutable> {
    let mut time = hex_to_numeric_string(time);

    // "U.u" reads "-1.5" as -1 + 0.5 seconds, so -1.5 seconds must be written "-2.5"
    if let Some(digits) = time.strip_prefix('-') {
        let us = &time[time.len() - 7..time.len() - 1];
        if us != "000000" {
            let seconds: i64 = digits[..digits.len() - 7].parse().unwrap_or(0);
            let us: i64 = us.parse().unwrap_or(0);
            time = format!(
                "-{}{:06}{}",
                seconds + 1,
                1_000_000 - us,
                &time[time.len() - 1..]
            );
        }
    }

    let split = time.len() - 7;
    // "U.u?": the "?" takes the last digit (hundreds of nanoseconds), which
    // a date does not hold; this port's createFromFormat() has no "?", so
    // the digit is left out and "U.u" reads the rest
    let formatted = format!("{}.{}", &time[..split], &time[split..time.len() - 1]);
    DateTimeImmutable::create_from_format("U.u", &formatted, None)
        .map_err(|e| Error::not_ported(format!("createFromFormat('U.u', '{formatted}'): {e:?}")))
}

/// `BinaryUtil::dateTimeToHex($time)`: the 16 hex digits of the UUID
/// timestamp of a date.
///
/// # Errors
///
/// `InvalidArgumentException` for a date before 1582-10-15 or after the
/// largest timestamp.
pub fn date_time_to_hex(time: &DateTimeImmutable) -> Result<String> {
    let mut seconds = time.format("U");
    let mut microseconds = time.format("u");

    // "U" and "u" give -1.5 seconds as -2 and 500000
    if let Some(digits) = seconds.strip_prefix('-')
        && microseconds != "000000"
    {
        let whole: i64 = digits.parse().unwrap_or(0);
        let us: i64 = microseconds.parse().unwrap_or(0);
        seconds = format!("-{}", whole - 1);
        microseconds = format!("{:06}", 1_000_000 - us);
    }

    let time: i64 = format!("{seconds}{microseconds}0")
        .parse()
        // `(int)` of a number out of range gives the nearest limit
        .unwrap_or(if seconds.starts_with('-') {
            i64::MIN
        } else {
            i64::MAX
        });
    if -TIME_OFFSET_INT > time {
        return Err(Error::invalid_argument(
            "The given UUID date cannot be earlier than 1582-10-15.",
            None,
        ));
    }
    if TIME_MAX_INT < time {
        return Err(Error::invalid_argument(
            "The given UUID date cannot be later than 5236-03-31 21:21:00.684697 UTC.",
            None,
        ));
    }

    Ok(format!("{:016x}", TIME_OFFSET_INT + time))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base58_round_trip() {
        let bytes = [
            0x01_u8, 0x7f, 0x22, 0xe2, 0x79, 0xb0, 0x7c, 0xc3, 0x98, 0xc4, 0xdc, 0x0c, 0x0c, 0x07,
            0x39, 0x8f,
        ];
        let digits = to_base(&bytes, BASE58);
        let back = from_base(digits.as_bytes(), BASE58);
        assert_eq!(bytes.as_slice(), &back[back.len() - 16..]);
    }

    #[test]
    fn numeric_string_pads() {
        assert_eq!("00000000", hex_to_numeric_string("01b21dd213814000"));
        assert_eq!("-00000001", hex_to_numeric_string("01b21dd213813fff"));
    }
}
