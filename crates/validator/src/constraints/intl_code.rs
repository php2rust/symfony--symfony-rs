//! What `CountryValidator`, `LanguageValidator` and `CurrencyValidator`
//! share: a scalar or `\Stringable` value looked up in symfony/intl's data.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/CountryValidator.php Constraints/LanguageValidator.php Constraints/CurrencyValidator.php

use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};

use crate::constraint_validator::{Format, format_value};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// An exception symfony/intl threw, passed through as PHP would.
pub(crate) fn intl_error(error: &symfony_intl::Error) -> Error {
    Error::php(Thrown::new(error.class(), error.message(), 0))
}

/// The validation the three validators share: `null` and `''` pass; a value
/// that is not a scalar or `\Stringable` is refused; a code that `exists`
/// does not know raises `message` with `code`.
pub(crate) fn validate_code(
    value: &Value,
    context: &mut ExecutionContext,
    message: &str,
    code: &str,
    exists: impl Fn(&str) -> Result<bool, symfony_intl::Error>,
) -> Result<(), Error> {
    if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
        return Ok(());
    }

    if !value.is_scalar_or_stringable() {
        return Err(Error::unexpected_value(value, "string"));
    }

    let value = value
        .to_php_string_or_stringable()
        .unwrap_or_else(|| PhpString::from(""));

    // A code with bytes that are not UTF-8 is in no data file.
    let known = match std::str::from_utf8(value.as_bytes()) {
        Ok(text) => exists(text).map_err(|error| intl_error(&error))?,
        Err(_) => false,
    };

    if !known {
        context
            .build_violation(message)?
            .set_parameter(
                "{{ value }}",
                format_value(&Value::String(value), Format::NONE),
            )
            .set_code(code)
            .add_violation()?;
    }
    Ok(())
}
