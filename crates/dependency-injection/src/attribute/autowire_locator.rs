//! Port of Symfony\Component\DependencyInjection\Attribute\AutowireLocator.php:
//! autowires a service locator of tagged services or of a list of types.
//!
//! The deprecated `$defaultIndexMethod`/`$defaultPriorityMethod`
//! signature gives a deprecated `TaggedIteratorArgument`, as upstream. A
//! `SubscribedService` in `$services` is an
//! object of that class with its public properties.
//!
//! Upstream: symfony/dependency-injection Attribute/AutowireLocator.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::autowire::with_value;
use super::autowire_iterator::{legacy_signature, tagged, tagged_legacy};
use super::{
    AUTOWIRE, AUTOWIRE_LOCATOR, arg, attribute_is_a, key, object_class, property, string_of,
};
use crate::argument::ServiceLocatorArgument;
use crate::class_metadata::{AttributeMetadata, ClassRegistry};
use crate::compiler::SUBSCRIBED_SERVICE;
use crate::container_interface::InvalidBehavior;
use crate::exception::{Error, Result};
use crate::reference::Reference;

/// `preg_match` of the type check:
/// `^\??fqcn(?:(?:\|fqcn)*+|(?:&fqcn)*+)$`.
fn is_type(type_: &str) -> bool {
    fn is_fqcn(s: &str) -> bool {
        !s.is_empty()
            && s.split('\\').all(|part| {
                let bytes = part.as_bytes();
                bytes
                    .first()
                    .is_some_and(|&b| b.is_ascii_alphabetic() || b == b'_' || b >= 0x7f)
                    && bytes
                        .iter()
                        .all(|&b| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x7f)
            })
    }
    let type_ = type_.trim_prefix('?');
    if type_.contains('|') && type_.contains('&') {
        return false;
    }
    let glue = if type_.contains('&') { '&' } else { '|' };
    type_.split(glue).all(is_fqcn)
}

/// `new AutowireLocator(...)` from a recorded attribute.
pub fn new(attribute: &AttributeMetadata) -> Result<Value> {
    let legacy = legacy_signature(attribute, "services");
    let services = arg(attribute, 0, "services").unwrap_or_default();
    if let Some(tag) = string_of(&services) {
        let argument = match legacy {
            Some(legacy) => tagged_legacy(attribute, &tag, true, legacy),
            None => tagged(attribute, &tag, true),
        };
        let value = ServiceLocatorArgument::from_tagged(argument).to_value();
        return Ok(with_value(AUTOWIRE_LOCATOR, value, Value::Bool(false)));
    }
    if legacy.is_some() {
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/dependency-injection",
            b"8.1",
            b"The $defaultIndexMethod and $defaultPriorityMethod arguments of tagged locators and iterators attributes are deprecated, use the #[AsTaggedItem] attribute instead of default methods.",
        );
    }
    with_services(&services.as_array().cloned().unwrap_or_default())
}

/// `new AutowireLocator($services)` for an array of types.
pub fn with_services(services: &PhpArray) -> Result<Value> {
    let mut references = PhpArray::new();
    for (k, type_) in services.iter() {
        if object_class(type_).is_some_and(|c| attribute_is_a(&ClassRegistry::new(), &c, AUTOWIRE))
        {
            references.insert(k.clone(), type_.clone());
            continue;
        }
        let mut k = k.clone();
        let mut attributes = PhpArray::new();
        let mut type_ = type_.clone();
        if object_class(&type_).is_some_and(|c| key(&c) == key(SUBSCRIBED_SERVICE)) {
            let subscribed = type_;
            if let Some(service_key) = string_of(&property(&subscribed, "key")) {
                k = Key::from(service_key.as_str());
            }
            attributes = property(&subscribed, "attributes")
                .as_array()
                .cloned()
                .unwrap_or_default();
            let Some(t) = string_of(&property(&subscribed, "type")) else {
                return Err(Error::invalid_argument(format!(
                    "When \"{SUBSCRIBED_SERVICE}\" is used, a type must be set."
                )));
            };
            let nullable = if property(&subscribed, "nullable").is_truthy() {
                "?"
            } else {
                ""
            };
            type_ = Value::from(format!("{nullable}{t}"));
        }
        let key_text = String::from_utf8_lossy(&k.bytes()).into_owned();
        let Some(mut t) = string_of(&type_).filter(|t| is_type(t)) else {
            let given = string_of(&type_).unwrap_or_else(|| type_.debug_type());
            return Err(Error::invalid_argument(format!(
                "\"{given}\" is not a PHP type for key \"{key_text}\"."
            )));
        };
        let optional = if let Some(rest) = t.strip_prefix('?') {
            t = rest.to_string();
            InvalidBehavior::Ignore
        } else {
            InvalidBehavior::Exception
        };
        let (key, name) = match k {
            Key::Int(_) => (Key::from(t.as_str()), None),
            Key::Str(_) => (k, Some(key_text)),
        };
        references.insert(
            key,
            Value::from(Reference::typed(t.clone(), t, optional, name, attributes)),
        );
    }
    Ok(with_value(
        AUTOWIRE_LOCATOR,
        ServiceLocatorArgument::new(references).to_value(),
        Value::Bool(false),
    ))
}
