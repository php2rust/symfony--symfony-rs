//! Port of Symfony\Component\HttpKernel\EventListener\KeyPlaceholderResolver.php
//! (internal): the `{name}` placeholders of the keys of `#[Lock]` and
//! `#[RateLimit]`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/KeyPlaceholderResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::controller::Parameter;
use crate::controller_attribute_event::{AttributeKernelEvent, ControllerAttributeEvent};
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::value_resolver::{float_parameter, int_parameter};

/// The end of the placeholder that starts at `{`, `bytes[0]`:
/// `/\{([\w\x80-\xFF]++)\}/`.
fn placeholder_length(bytes: &[u8]) -> Option<usize> {
    let name = bytes[1..]
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_' || **b >= 0x80)
        .count();
    (name > 0 && bytes.get(name + 1) == Some(&b'}')).then_some(name + 2)
}

/// `resolve($key, $event)`: each placeholder replaced with the request
/// attribute of its name.
///
/// # Errors
///
/// `\LogicException` for an attribute that the request does not have,
/// `\TypeError` for one that is not a string, an integer or a
/// `\Stringable` object.
pub(crate) fn resolve(
    key: &PhpString,
    event: &ControllerAttributeEvent,
) -> Result<PhpString, Throwable> {
    let mut rest = key.as_bytes();
    let mut out = Vec::with_capacity(rest.len());
    while let Some((&first, tail)) = rest.split_first() {
        if let Some(length) = (first == b'{').then(|| placeholder_length(rest)).flatten() {
            let (placeholder, after) = rest.split_at(length);
            out.extend_from_slice(replace(placeholder, event)?.as_bytes());
            rest = after;
        } else {
            out.push(first);
            rest = tail;
        }
    }
    Ok(PhpString::from(out))
}

fn replace(placeholder: &[u8], event: &ControllerAttributeEvent) -> Result<PhpString, Throwable> {
    let name = String::from_utf8_lossy(&placeholder[1..placeholder.len() - 1]).into_owned();
    let request = event.kernel_event.get_request();
    let (has, value) = request.with(|r| {
        let attributes = r.attributes();
        (attributes.has(&name), attributes.get(&name, Value::Null))
    });

    if let Value::String(value) = value {
        return Ok(cast_like_argument(value, &name, &reflector(event)));
    }
    if let Some(value) = int_or_stringable(&value) {
        return Ok(value);
    }

    let class = event.attribute.debug_type();
    let attribute = class.rsplit('\\').next().unwrap_or_default();
    let controller = event
        .kernel_event
        .controller()
        .map_or_else(String::new, |c| c.name().to_owned());
    let what = format!(
        "Cannot resolve the \"{{{name}}}\" placeholder in the key of the \"#[{attribute}]\" attribute of \"{controller}()\":"
    );

    Err(if has {
        PhpException::new(
            PhpClass::TypeError,
            format!(
                "{what} the \"{name}\" request attribute must be a string, an integer or a \"Stringable\" object, \"{}\" given.",
                value.debug_type()
            ),
        )
    } else {
        PhpException::new(
            PhpClass::LogicException,
            format!("{what} the request has no \"{name}\" attribute."),
        )
    }
    .throwable())
}

/// `(string) $value` of an integer or a `\Stringable` object.
pub(crate) fn int_or_stringable(value: &Value) -> Option<PhpString> {
    matches!(value, Value::Int(_) | Value::Object(_))
        .then(|| value.to_php_string_or_stringable())
        .flatten()
}

/// `$event->kernelEvent->getControllerReflector()`.
fn reflector(event: &ControllerAttributeEvent) -> Arc<[Parameter]> {
    match &event.kernel_event {
        AttributeKernelEvent::Controller(e) => e.get_controller_reflector(),
        AttributeKernelEvent::ControllerArguments(e) => e.get_controller_reflector(),
        _ => Arc::from(Vec::new()),
    }
}

/// Casts the value like the controller argument of the same name, so that
/// "07" and "7" give the same key for an int argument.
fn cast_like_argument(value: PhpString, name: &str, parameters: &[Parameter]) -> PhpString {
    let parameter = parameters.iter().find(|p| p.name == name);
    let string = Value::String(value.clone());
    // the argument resolver turns a value of another type into a 404
    let cast = match parameter.and_then(|p| p.type_name.as_deref()) {
        Some("int") => int_parameter(&string).map(Value::Int),
        Some("float") => float_parameter(&string).map(Value::Float),
        _ => None,
    };
    cast.and_then(|v| v.to_php_string()).unwrap_or(value)
}
