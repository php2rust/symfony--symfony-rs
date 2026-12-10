//! libxml's conversions between XPath numbers and strings: `string()` of
//! a number (15 significant digits, exponent form outside 1e-5..1e9) and
//! `number()` of a string. Written from PHP 8.4.27's answers on libxml
//! 2.9.14 (`tests/data/xpath.json`).
//!
//! Upstream: none

/// `string($number)`.
pub fn to_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".to_owned();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    // an integer strictly between INT_MIN and INT_MAX
    if n > -2_147_483_648.0 && n < 2_147_483_647.0 && n.fract() == 0.0 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "an integer strictly inside the i32 range"
        )]
        let integer = n as i64;
        return integer.to_string();
    }
    let abs = n.abs();
    let text = if (abs > 1e9 || abs < 1e-5) && abs != 0.0 {
        // `%.14e`, then without the fraction's trailing zeros
        let formatted = format!("{n:.14e}");
        let (mantissa, exponent) = formatted.split_once('e').unwrap_or((&formatted, "0"));
        let mantissa = trim_fraction(mantissa);
        let (sign, digits) = exponent
            .strip_prefix('-')
            .map_or(("+", exponent), |d| ("-", d));
        format!("{mantissa}e{sign}{digits:0>2}")
    } else {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "log10 of a number between 1e-5 and 1e9"
        )]
        let integer_place = abs.log10() as i32;
        let fraction_place = if integer_place > 0 {
            14 - integer_place
        } else {
            15 - integer_place
        };
        trim_fraction(&format!(
            "{n:.*}",
            usize::try_from(fraction_place).unwrap_or(0)
        ))
        .to_owned()
    };
    if text == "-0" { "0".to_owned() } else { text }
}

fn trim_fraction(s: &str) -> &str {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s
    }
}

/// `number($string)`: blanks around an optional `-`, digits with an
/// optional fraction and exponent; else NaN.
pub fn from_string(s: &str) -> f64 {
    let t = s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r'));
    let body = t.strip_prefix('-').unwrap_or(t);
    let bytes = body.as_bytes();
    let mut i = 0;
    let mut digits = 0;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
        digits += 1;
    }
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return f64::NAN;
    }
    let mantissa_end = i;
    let mut exponent = String::new();
    // libxml reads `e`, a sign and digits; with no digits the exponent
    // is 0 (`1e` is 1)
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if let Some(sign @ (b'+' | b'-')) = bytes.get(i) {
            exponent.push(char::from(*sign));
            i += 1;
        }
        while let Some(d) = bytes.get(i).filter(|d| d.is_ascii_digit()) {
            exponent.push(char::from(*d));
            i += 1;
        }
    }
    if i != bytes.len() {
        return f64::NAN;
    }
    let sign = if t.starts_with('-') { "-" } else { "" };
    let mantissa = body.get(..mantissa_end).unwrap_or_default();
    let exponent = if exponent.trim_start_matches(['+', '-']).is_empty() {
        "0"
    } else {
        &exponent
    };
    format!("{sign}{mantissa}e{exponent}")
        .parse()
        .unwrap_or(f64::NAN)
}
