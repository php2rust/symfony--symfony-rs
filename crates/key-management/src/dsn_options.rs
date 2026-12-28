//! The options of a DSN, as the factories of the services read them.
//! Upstream has a copy of these methods in each factory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, numeric};

use crate::dsn::Dsn;
use crate::exception::{Result, invalid_argument, text};

/// `validateOptions($dsn, $supported)`: every option is known, and none is
/// an array.
///
/// # Errors
///
/// An `InvalidArgumentException` that names the first wrong option.
pub fn validate(dsn: &Dsn, supported: &[&str]) -> Result<()> {
    let scheme = dsn.scheme.as_bytes();
    for (option, value) in &dsn.options {
        let option = option.bytes();
        if !supported.iter().any(|name| name.as_bytes() == &*option) {
            return Err(invalid_argument(text(&[
                b"Unknown option \"",
                &option,
                b"\" in the \"",
                scheme,
                b"://\" DSN; supported options are \"",
                supported.join("\", \"").as_bytes(),
                b"\".",
            ])));
        }
        if matches!(value, Value::Null | Value::Array(_) | Value::Object(_)) {
            return Err(invalid_argument(text(&[
                b"The \"",
                &option,
                b"\" option of the \"",
                scheme,
                b"://\" DSN must be a scalar value.",
            ])));
        }
    }
    Ok(())
}

/// `$dsn->getOption($name)` for a string parameter; `None` when the option
/// is absent.
pub fn string(dsn: &Dsn, name: &str) -> Option<PhpString> {
    dsn.get_option(name).and_then(Value::to_php_string)
}

/// `timeoutOptions($dsn)`: the options `timeout` and `max_duration`, in
/// seconds, as options of an HTTP client.
///
/// # Errors
///
/// An `InvalidArgumentException` for a value that is not a positive finite
/// number.
pub fn timeouts(dsn: &Dsn) -> Result<PhpArray> {
    let mut options = PhpArray::new();
    for name in ["timeout", "max_duration"] {
        let Some(value) = dsn.get_option(name) else {
            continue;
        };
        let is_numeric = match value {
            Value::Int(_) | Value::Float(_) => true,
            Value::String(value) => numeric::is_numeric(value.as_bytes()),
            _ => false,
        };
        let seconds = numeric::float_cast(value);
        if !is_numeric || !seconds.is_finite() || seconds <= 0.0 {
            return Err(invalid_argument(format!(
                "The \"{name}\" option of the \"{}://\" DSN must be positive.",
                dsn.scheme
            )));
        }
        options.insert(name, Value::Float(seconds));
    }
    Ok(options)
}

/// `(null !== $dsn->port ? ':'.$dsn->port : '')`.
pub fn port_suffix(dsn: &Dsn) -> String {
    dsn.port.map_or_else(String::new, |port| format!(":{port}"))
}
