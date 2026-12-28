//! Port of Symfony\Component\Form\Util\ServerParams.php.
//!
//! `ini_get('post_max_size')` is PHP's default, `8M`, unless the program
//! gives another value. [`ServerParams::with_normalized_ini_post_max_size`]
//! and [`ServerParams::with_content_length`] stand for a subclass that
//! overrides `getNormalizedIniPostMaxSize()` or `getContentLength()`.
//! `$_SERVER` is symfony-http-foundation's globals.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Util/ServerParams.php

use php2rs_compatibility_tools::value::numeric::{Number, int_cast};
use php2rs_compatibility_tools::value::{Key, PhpString, Value, ops};
use symfony_http_foundation::php::with_globals;
use symfony_http_foundation::request_stack::RequestStack;

/// PHP's default `post_max_size`.
const DEFAULT_POST_MAX_SIZE: &[u8] = b"8M";

/// `ServerParams`.
#[derive(Debug, Clone, Default)]
pub struct ServerParams {
    request_stack: Option<RequestStack>,
    /// `ini_get('post_max_size')`; `None` is PHP's default.
    ini_post_max_size: Option<PhpString>,
    /// What an overridden `getNormalizedIniPostMaxSize()` returns.
    normalized_ini_post_max_size: Option<PhpString>,
    /// What an overridden `getContentLength()` returns.
    content_length: Option<Value>,
}

impl ServerParams {
    /// `new ServerParams($requestStack)`.
    pub fn new(request_stack: Option<RequestStack>) -> Self {
        Self {
            request_stack,
            ..Self::default()
        }
    }

    /// The server's `post_max_size` setting.
    #[must_use]
    pub fn with_ini_post_max_size(mut self, value: &[u8]) -> Self {
        self.ini_post_max_size = Some(PhpString::from(value));
        self
    }

    /// `getNormalizedIniPostMaxSize()` overridden to return `value`.
    #[must_use]
    pub fn with_normalized_ini_post_max_size(mut self, value: &[u8]) -> Self {
        self.normalized_ini_post_max_size = Some(PhpString::from(value));
        self
    }

    /// `getContentLength()` overridden to return `value` (an `int` or
    /// `null`).
    #[must_use]
    pub fn with_content_length(mut self, value: Value) -> Self {
        self.content_length = Some(value);
        self
    }

    /// `hasPostMaxSizeBeenExceeded()`.
    pub fn has_post_max_size_been_exceeded(&self) -> bool {
        let content_length = self.get_content_length();
        let Some(max_content_length) = self.get_post_max_size() else {
            return false;
        };
        let max = match max_content_length {
            Number::Int(i) => Value::Int(i),
            Number::Float(f) => Value::Float(f),
        };

        ops::less(&Value::Int(0), &max) && ops::less(&max, &content_length)
    }

    /// `getPostMaxSize()`: `None` is `null`.
    pub fn get_post_max_size(&self) -> Option<Number> {
        let ini_max = self
            .get_normalized_ini_post_max_size()
            .as_bytes()
            .to_ascii_lowercase();

        if ini_max.is_empty() {
            return None;
        }

        let start = ini_max
            .iter()
            .position(|&b| b != b'+')
            .unwrap_or(ini_max.len());
        let max = &ini_max[start..];
        let mut max = if let Some(hex) = max.strip_prefix(b"0x") {
            intval_base(hex, 16)
        } else if max.starts_with(b"0") {
            intval_base(max, 8)
        } else {
            Number::Int(int_cast(&Value::String(PhpString::from(max))))
        };

        let multiplications = match ini_max.last() {
            Some(b't') => 4,
            Some(b'g') => 3,
            Some(b'm') => 2,
            Some(b'k') => 1,
            _ => 0,
        };
        for _ in 0..multiplications {
            max = match max {
                Number::Int(i) => i
                    .checked_mul(1024)
                    .map_or_else(|| Number::Float(int_to_float(i) * 1024.0), Number::Int),
                Number::Float(f) => Number::Float(f * 1024.0),
            };
        }

        Some(max)
    }

    /// `getNormalizedIniPostMaxSize()`: `strtoupper(trim(ini_get(...)))`.
    pub fn get_normalized_ini_post_max_size(&self) -> PhpString {
        if let Some(value) = &self.normalized_ini_post_max_size {
            return value.clone();
        }
        let ini = self
            .ini_post_max_size
            .as_ref()
            .map_or(DEFAULT_POST_MAX_SIZE, PhpString::as_bytes);
        PhpString::from(php2rs_compatibility_tools::value::string::trim(ini).to_ascii_uppercase())
    }

    /// `getContentLength()`: the request's `CONTENT_LENGTH` server
    /// parameter, or `(int) $_SERVER['CONTENT_LENGTH']`, or `null`.
    pub fn get_content_length(&self) -> Value {
        if let Some(content_length) = &self.content_length {
            return content_length.clone();
        }
        if let Some(request_stack) = &self.request_stack
            && let Some(request) = request_stack.get_current_request()
        {
            return request.with(|request| request.server().get("CONTENT_LENGTH", Value::Null));
        }

        with_globals(
            |globals| match globals.server.get(&Key::from("CONTENT_LENGTH")) {
                Some(value) if !matches!(value, Value::Null) => Value::Int(int_cast(value)),
                _ => Value::Null,
            },
        )
    }
}

/// `(float) $i`.
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP converts an overflowing int to the nearest float"
)]
const fn int_to_float(i: i64) -> f64 {
    i as f64
}

/// `intval($digits, $base)` for base 8 or 16: the leading digits of that
/// base (after an optional sign), `0` when there are none.
fn intval_base(digits: &[u8], base: u32) -> Number {
    let digits = php2rs_compatibility_tools::value::string::trim(digits);
    let (negative, digits) = match digits.first() {
        Some(b'-') => (true, &digits[1..]),
        Some(b'+') => (false, &digits[1..]),
        _ => (false, digits),
    };
    let mut value: i64 = 0;
    for &b in digits {
        let Some(digit) = char::from(b).to_digit(base) else {
            break;
        };
        value = value
            .saturating_mul(i64::from(base))
            .saturating_add(i64::from(digit));
    }
    Number::Int(if negative { -value } else { value })
}
