//! Upstream: none
//!
//! The option reads and option lists that `IntegerType`, `NumberType`,
//! `MoneyType` and `PercentType` share.
//!
//! Upstream: symfony/form Extension/Core/Type/IntegerType.php Extension/Core/Type/NumberType.php Extension/Core/Type/MoneyType.php Extension/Core/Type/PercentType.php

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::OptionClosure;
use symfony_options_resolver::exception::Error as ResolverError;

use super::intl_choices::closure_error;
use super::option;
use crate::exception::{Class, Error};
use crate::form_view::FormViewRef;

/// `$options[$name]` as a `?bool`.
pub(crate) fn bool_option(options: &PhpArray, name: &str) -> Option<bool> {
    match option(options, name) {
        Value::Null => None,
        value => Some(value.is_truthy()),
    }
}

/// `$options[$name]` as an `?int`.
pub(crate) fn int_option(options: &PhpArray, name: &str) -> Option<i64> {
    match option(options, name) {
        Value::Int(int) => Some(int),
        _ => None,
    }
}

/// `$options['rounding_mode']`.
pub(crate) fn rounding_mode(options: &PhpArray) -> Option<i32> {
    int_option(options, "rounding_mode").and_then(|mode| i32::try_from(mode).ok())
}

/// The `rounding_mode` values the types allow.
pub(crate) fn rounding_modes() -> Value {
    Value::from(PhpArray::list(
        [
            NumberFormatter::ROUND_FLOOR,
            NumberFormatter::ROUND_DOWN,
            NumberFormatter::ROUND_HALFDOWN,
            NumberFormatter::ROUND_HALFEVEN,
            NumberFormatter::ROUND_HALFUP,
            NumberFormatter::ROUND_UP,
            NumberFormatter::ROUND_CEILING,
        ]
        .into_iter()
        .map(|mode| Value::Int(i64::from(mode))),
    ))
}

/// A list of strings, for `setAllowedValues()`.
pub(crate) fn list(values: &[&str]) -> Value {
    Value::from(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

/// The `grouping` normalizer of `NumberType` and `MoneyType`: a
/// `LogicException` when grouping and `html5` are both on. `strict`:
/// `true === $value` (`NumberType`) instead of `$value` (`MoneyType`).
pub(crate) fn grouping_normalizer(strict: bool) -> OptionClosure {
    OptionClosure::new(move |options, value| {
        let grouping = if strict {
            value.identical(&Value::Bool(true))
        } else {
            value.is_truthy()
        };
        if grouping && options.offset_get("html5")?.is_truthy() {
            return Err::<Value, ResolverError>(closure_error(&Error::new(
                Class::Logic,
                "Cannot use the \"grouping\" option when the \"html5\" option is enabled.",
            )));
        }
        Ok(value)
    })
}

/// The `buildView()` of `NumberType` and `MoneyType`: the `number` input
/// with `step="any"` for HTML5, else the `inputmode`.
pub(crate) fn number_view(view: &FormViewRef, options: &PhpArray) {
    view.with_vars(|vars| {
        let mut attr = match vars.get(&Key::from("attr")) {
            Some(Value::Array(attr)) => attr.clone(),
            _ => PhpArray::new(),
        };
        if option(options, "html5").is_truthy() {
            vars.insert(Key::from("type"), Value::from("number"));
            if matches!(attr.get(&Key::from("step")), None | Some(Value::Null)) {
                attr.insert(Key::from("step"), Value::from("any"));
            }
        } else {
            let mode = if option(options, "scale").identical(&Value::Int(0)) {
                "numeric"
            } else {
                "decimal"
            };
            attr.insert(Key::from("inputmode"), Value::from(mode));
        }
        vars.insert(Key::from("attr"), Value::Array(attr));
    });
}
