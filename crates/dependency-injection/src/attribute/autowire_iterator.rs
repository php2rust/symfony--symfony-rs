//! Port of Symfony\Component\DependencyInjection\Attribute\AutowireIterator.php:
//! autowires an iterator of the services tagged `$tag`.
//!
//! The deprecated `$defaultIndexMethod`/`$defaultPriorityMethod`
//! signature is refused.
//!
//! Upstream: symfony/dependency-injection Attribute/AutowireIterator.php

use php_value::Value;
use php_value::array::Key;

use super::autowire::with_value;
use super::{AUTOWIRE_ITERATOR, arg, string_arg, string_of};
use crate::argument::IteratorArgument;
use crate::class_metadata::AttributeMetadata;
use crate::exception::{Error, Result};

/// `(array) $exclude`.
pub(crate) fn exclude_list(value: Option<Value>) -> Vec<String> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a
            .values()
            .filter_map(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned())
            .collect(),
        Some(other) => other
            .to_php_string()
            .map_or_default(|s| vec![s.to_string_lossy().into_owned()]),
    }
}

/// The constructor's test for the deprecated signature (more than four
/// arguments, a non-bool `$excludeSelf`, `defaultIndexMethod` or
/// `defaultPriorityMethod` by name, or a `get*` method as `$exclude`):
/// refused here.
pub(crate) fn refuse_legacy_signature(attribute: &AttributeMetadata, class: &str) -> Result<()> {
    let known = [
        "tag",
        "services",
        "indexAttribute",
        "exclude",
        "excludeSelf",
    ];
    let legacy = attribute.arguments.iter().any(|(k, _)| match k {
        Key::Int(i) => *i > 3,
        Key::Str(s) => !known.contains(&s.to_string_lossy().as_ref()),
    }) || arg(attribute, 3, "excludeSelf")
        .is_some_and(|v| !matches!(v, Value::Bool(_)))
        || arg(attribute, 2, "exclude")
            .as_ref()
            .and_then(string_of)
            .is_some_and(|s| {
                s.starts_with("get") && s.as_bytes().get(3).is_some_and(u8::is_ascii_uppercase)
            });
    if legacy {
        return Err(Error::logic(format!(
            "Instantiating the attribute \"{class}\" with $defaultIndexMethod or $defaultPriorityMethod is deprecated and not supported by this build-time port."
        )));
    }
    Ok(())
}

/// The tagged-services argument of `AutowireIterator` and
/// `AutowireLocator`: `new TaggedIteratorArgument($tag, $indexAttribute,
/// $needsIndexes, (array) $exclude, $excludeSelf)`.
pub(crate) fn tagged(attribute: &AttributeMetadata, tag: &str, locator: bool) -> IteratorArgument {
    let index_attribute = string_arg(attribute, 1, "indexAttribute");
    let exclude = exclude_list(arg(attribute, 2, "exclude"));
    let exclude_self = !matches!(arg(attribute, 3, "excludeSelf"), Some(Value::Bool(false)));
    IteratorArgument::tagged(
        tag,
        index_attribute.as_deref(),
        locator,
        exclude,
        exclude_self,
    )
}

/// `new AutowireIterator(...)` from a recorded attribute.
pub fn new(attribute: &AttributeMetadata) -> Result<Value> {
    refuse_legacy_signature(attribute, AUTOWIRE_ITERATOR)?;
    let tag = string_arg(attribute, 0, "tag").unwrap_or_default();
    let value = tagged(attribute, &tag, false).to_value();
    Ok(with_value(AUTOWIRE_ITERATOR, value, Value::Bool(false)))
}
