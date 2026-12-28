//! The `Enum` namespace (`enum` is a Rust keyword).
//!
//! Upstream: none

mod charset;
mod day;
mod encoding;
mod mode;
mod strategy;
mod udh;

pub use charset::Charset;
pub use day::Day;
pub use encoding::Encoding;
pub use mode::Mode;
pub use strategy::Strategy;
pub use udh::Udh;

/// The namespace of the enums, for their PHP class names.
const NS: &str = "Symfony\\Component\\Notifier\\Bridge\\Smsbox\\Enum\\";

/// `Enum::from($value)`'s `ValueError` for a string-backed enum.
fn not_a_backing_string(value: &str, name: &str) -> symfony_notifier::Error {
    symfony_notifier::Error::from_throwable(Box::new(
        php2rs_compatibility_tools::value::Thrown::new(
            "ValueError",
            format!("\"{value}\" is not a valid backing value for enum {NS}{name}"),
            0,
        ),
    ))
}

/// `Enum::from($value)` for an int-backed enum: the `ValueError` for an
/// unknown int, the `TypeError` for a string that is not an int.
fn not_a_backing_int(
    value: &php2rs_compatibility_tools::value::Value,
    name: &str,
) -> symfony_notifier::Error {
    let thrown = match value {
        php2rs_compatibility_tools::value::Value::Int(int) => {
            php2rs_compatibility_tools::value::Thrown::new(
                "ValueError",
                format!("{int} is not a valid backing value for enum {NS}{name}"),
                0,
            )
        }
        other => php2rs_compatibility_tools::value::Thrown::new(
            "TypeError",
            format!(
                "{NS}{name}::from(): Argument #1 ($value) must be of type int, {} given",
                other.debug_type()
            ),
            0,
        ),
    };
    symfony_notifier::Error::from_throwable(Box::new(thrown))
}

/// `(int)` of a numeric string, as PHP's coercive mode passes it to an
/// `int` parameter; `None` when it is not numeric.
fn int_arg(value: &php2rs_compatibility_tools::value::Value) -> Option<i64> {
    match value {
        php2rs_compatibility_tools::value::Value::Int(int) => Some(*int),
        php2rs_compatibility_tools::value::Value::String(string) => {
            string.to_string_lossy().trim().parse().ok()
        }
        _ => None,
    }
}
