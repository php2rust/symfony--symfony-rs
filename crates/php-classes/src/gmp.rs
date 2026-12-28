//! PHP's `\GMP` class (ext/gmp), as far as the serializer's
//! `NumberNormalizer` and json-streamer's transformer use it:
//! `new \GMP($num)` from an `int` or an integer string (base 0) and
//! `(string) $gmp` in base 10.
//!
//! Upstream: none

use num_bigint::BigInt;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

/// A `\GMP` object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gmp(BigInt);

impl Gmp {
    /// `\GMP::class`.
    pub const CLASS: &'static str = "GMP";

    /// `new \GMP($num)` (`$base` 0).
    ///
    /// # Errors
    ///
    /// PHP's `ValueError` for a string that is no integer, `TypeError` for
    /// another type.
    pub fn new(num: &Value) -> Result<Self, Thrown> {
        match num {
            Value::Int(n) => Ok(Self(BigInt::from(*n))),
            Value::String(s) => parse(s.as_bytes()).map(Self).ok_or_else(|| {
                Thrown::new(
                    "ValueError",
                    "GMP::__construct(): Argument #1 ($num) is not an integer string",
                    0,
                )
            }),
            other => Err(Thrown::new(
                "TypeError",
                format!(
                    "GMP::__construct(): Argument #1 ($num) must be of type string|int, {} given",
                    other.debug_type()
                ),
                0,
            )),
        }
    }

    /// The object as a value.
    pub fn value(self) -> Value {
        Value::new_object(self)
    }
}

/// `convert_zstr_to_gmp()` with base 0: PHP takes an explicit `0x`,
/// `0o` or `0b` prefix, then GMP's `mpz_set_str()` reads the rest.
fn parse(text: &[u8]) -> Option<BigInt> {
    let mut base = 0;
    let mut digits = text;
    if text.len() > 2 && text[0] == b'0' {
        base = match text[1] {
            b'x' | b'X' => 16,
            b'o' | b'O' => 8,
            b'b' | b'B' => 2,
            _ => 0,
        };
        if base != 0 {
            digits = &text[2..];
        }
    }
    mpz_set_str(digits, base)
}

/// `mpz_set_str($str, $base)`: white space is ignored; a leading `-`;
/// base 0 reads a `0x`, `0b` or `0` prefix.
fn mpz_set_str(text: &[u8], base: u32) -> Option<BigInt> {
    let text: Vec<u8> = text
        .iter()
        .copied()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'\x0B')
        .collect();
    let (negative, mut digits) = match text.split_first() {
        Some((b'-', rest)) => (true, rest),
        _ => (false, text.as_slice()),
    };
    let mut base = base;
    if base == 0 {
        base = match digits {
            [b'0', b'x' | b'X', ..] => 16,
            [b'0', b'b' | b'B', ..] => 2,
            [b'0', ..] => 8,
            _ => 10,
        };
        if base == 16 || base == 2 {
            digits = &digits[2..];
        }
    }
    if digits.is_empty() || !digits.iter().all(|c| char::from(*c).is_digit(base)) {
        return None;
    }
    let magnitude = BigInt::parse_bytes(digits, base)?;
    Some(if negative { -magnitude } else { magnitude })
}

impl PhpObject for Gmp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `var_dump()` shows `num`, the number in base 10.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("num", Value::from(self.0.to_string()));
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0.to_string()))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}
