//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\BackedEnumValueResolver.php:
//! a backed enum case from a request attribute, for a route path
//! parameter; a 404 when the value is not one of the enum's backing
//! values.
//!
//! PHP knows every enum by name; here the enums are declared in a
//! [`Registry`] (`define_enum()`) the resolver is given. A type that is
//! not a declared backed enum is not resolved, as PHP's
//! `is_subclass_of($type, \BackedEnum::class)` is false for it.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/BackedEnumValueResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::numeric::is_numeric;
use php2rs_compatibility_tools::value::object::{EnumCase, EnumFromError, backed_enum_from};
use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_http_foundation::request_stack::RequestHandle;

use crate::argument_resolver::ValueResolverInterface;
use crate::controller_metadata::ArgumentMetadata;
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};

/// `BackedEnumValueResolver`.
#[derive(Debug, Clone, Default)]
pub struct BackedEnumValueResolver {
    enums: Arc<Registry>,
}

impl BackedEnumValueResolver {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\BackedEnumValueResolver";

    /// `new BackedEnumValueResolver()`, knowing the enums declared in
    /// `enums`.
    pub fn new(enums: Arc<Registry>) -> Self {
        Self { enums }
    }

    /// `is_subclass_of($type, \BackedEnum::class)`: a declared enum whose
    /// cases have backing values.
    fn is_backed_enum(&self, type_name: &str) -> bool {
        self.enums.cases(type_name).is_some_and(|cases| {
            cases.iter().any(|case| {
                case.downcast_ref::<EnumCase>()
                    .is_some_and(|case| case.value().is_some())
            })
        })
    }
}

/// The backing value of the enum's first case.
fn first_value(cases: &[php2rs_compatibility_tools::value::Object]) -> Option<&Value> {
    cases.first()?.downcast_ref::<EnumCase>()?.value()
}

/// `$value + 0` when `$value` is the text of an integer that fits:
/// `/^[+-]?\d+$/D`.
fn int_text(text: &[u8]) -> Option<i64> {
    let digits = text.strip_prefix(b"+").or_else(|| text.strip_prefix(b"-"));
    let digits = digits.unwrap_or(text);
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(text).ok()?.parse().ok()
}

impl ValueResolverInterface for BackedEnumValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let Some(type_name) = argument.get_type().filter(|t| self.is_backed_enum(t)) else {
            return Ok(Vec::new());
        };

        if argument.is_variadic() {
            // only target route path parameters, which cannot be variadic.
            return Ok(Vec::new());
        }

        let name = argument.get_name();

        // do not support if no value can be resolved at all
        // letting the \Symfony\Component\HttpKernel\Controller\ArgumentResolver\DefaultValueResolver be used
        // or \Symfony\Component\HttpKernel\Controller\ArgumentResolver fail with a meaningful error.
        let Some(value) = request.with(|r| {
            r.attributes()
                .has(name)
                .then(|| r.attributes().get(name, Value::Null))
        }) else {
            return Ok(Vec::new());
        };

        if value.is_null() {
            return Ok(vec![Value::Null]);
        }

        if let Value::Object(object) = &value
            && object.instance_of("BackedEnum")
        {
            return Ok(vec![value]);
        }

        if !matches!(value, Value::Int(_) | Value::String(_)) {
            return Err(HttpException::not_found(HttpArgs::message(format!(
                "Could not resolve the \"{type_name} ${name}\" controller argument: expecting an int or string, got \"{}\".",
                value.debug_type()
            )))
            .throwable());
        }

        let cases = self.enums.cases(type_name).unwrap_or_default();
        let value = match &value {
            Value::String(text)
                if is_numeric(text.as_bytes())
                    && matches!(first_value(cases), Some(Value::Int(_))) =>
            {
                let Some(int) = int_text(text.as_bytes()) else {
                    let text = text.to_string_lossy();
                    return Err(HttpException::not_found(HttpArgs::message(format!(
                        "Could not resolve the \"{type_name} ${name}\" controller argument: \"{text}\" is not a valid backing value for enum \"{type_name}\"."
                    )))
                    .throwable());
                };
                Value::Int(int)
            }
            _ => value,
        };

        match backed_enum_from(type_name, cases, &value) {
            Some(Ok(case)) => Ok(vec![Value::Object(case)]),
            Some(Err(e)) => {
                let class = match e {
                    EnumFromError::TypeError(_) => PhpClass::TypeError,
                    EnumFromError::ValueError(_) => PhpClass::ValueError,
                };
                let message = e.message();
                let mut text =
                    format!("Could not resolve the \"{type_name} ${name}\" controller argument: ")
                        .into_bytes();
                text.extend_from_slice(message.as_bytes());
                Err(HttpException::not_found(HttpArgs {
                    message: PhpString::from(text),
                    previous: Some(PhpException::new(class, message).throwable()),
                    ..HttpArgs::default()
                })
                .throwable())
            }
            None => Ok(Vec::new()),
        }
    }
}
