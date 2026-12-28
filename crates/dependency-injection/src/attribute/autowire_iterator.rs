//! Port of Symfony\Component\DependencyInjection\Attribute\AutowireIterator.php:
//! autowires an iterator of the services tagged `$tag`.
//!
//! The deprecated `$defaultIndexMethod`/`$defaultPriorityMethod`
//! signature gives a deprecated `TaggedIteratorArgument`, as upstream.
//!
//! Upstream: symfony/dependency-injection Attribute/AutowireIterator.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::array::Key;

use super::autowire::with_value;
use super::{AUTOWIRE_ITERATOR, arg, string_arg, string_of};
use crate::argument::IteratorArgument;
use crate::class_metadata::AttributeMetadata;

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

/// The default methods of the deprecated signature, when the
/// constructor's test finds it (more than four arguments, a non-bool
/// `$excludeSelf`, `defaultIndexMethod` or `defaultPriorityMethod` by
/// name, or a `get*` method as `$exclude`): `func_get_args()` read as
/// `[, , $defaultIndexMethod, $defaultPriorityMethod, $exclude,
/// $excludeSelf]`, the named methods winning.
pub(crate) struct Legacy {
    pub(crate) default_index_method: Option<String>,
    pub(crate) default_priority_method: Option<String>,
    pub(crate) exclude: Vec<String>,
    pub(crate) exclude_self: bool,
}

/// [`Legacy`] of `attribute`, or `None` for the current signature.
pub(crate) fn legacy_signature(attribute: &AttributeMetadata, first: &str) -> Option<Legacy> {
    let declared = [first, "indexAttribute", "exclude", "excludeSelf"];
    let named = |name: &str| attribute.arguments.get(&Key::from(name)).cloned();
    let is_legacy = attribute.arguments.iter().any(|(k, _)| match k {
        Key::Int(i) => *i > 3,
        Key::Str(s) => !declared.contains(&s.to_string_lossy().as_ref()) && s.as_bytes() != b"tag",
    }) || arg(attribute, 3, "excludeSelf")
        .is_some_and(|v| !matches!(v, Value::Bool(_)))
        || arg(attribute, 2, "exclude")
            .as_ref()
            .and_then(string_of)
            .is_some_and(|s| {
                s.starts_with("get") && s.as_bytes().get(3).is_some_and(u8::is_ascii_uppercase)
            });
    if !is_legacy {
        return None;
    }
    // func_get_args(): the declared parameters by position (or name), then
    // the extra positional ones.
    let positional = |i: i64| -> Option<Value> {
        let name = usize::try_from(i)
            .ok()
            .and_then(|i| declared.get(i).copied());
        attribute
            .arguments
            .get(&Key::Int(i))
            .cloned()
            .or_else(|| name.and_then(named))
    };
    let text = |v: Option<Value>| v.as_ref().and_then(string_of);
    Some(Legacy {
        default_index_method: text(named("defaultIndexMethod")).or_else(|| text(positional(2))),
        default_priority_method: text(named("defaultPriorityMethod"))
            .or_else(|| text(positional(3))),
        exclude: exclude_list(positional(4)),
        exclude_self: !matches!(positional(5), Some(Value::Bool(false))),
    })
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

/// The tagged-services argument of the deprecated signature:
/// `new TaggedIteratorArgument($tag, $indexAttribute,
/// $defaultIndexMethod, $needsIndexes, $defaultPriorityMethod, (array)
/// $exclude, $excludeSelf)`, which triggers its deprecation.
pub(crate) fn tagged_legacy(
    attribute: &AttributeMetadata,
    tag: &str,
    locator: bool,
    legacy: Legacy,
) -> IteratorArgument {
    let index_attribute = string_arg(attribute, 1, "indexAttribute");
    IteratorArgument::tagged_legacy(
        tag,
        index_attribute.as_deref(),
        legacy.default_index_method.as_deref(),
        locator,
        legacy.default_priority_method.as_deref(),
        legacy.exclude,
        legacy.exclude_self,
    )
}

/// `new AutowireIterator(...)` from a recorded attribute.
pub fn new(attribute: &AttributeMetadata) -> Value {
    let tag = string_arg(attribute, 0, "tag").unwrap_or_default();
    let value = match legacy_signature(attribute, "tag") {
        Some(legacy) => tagged_legacy(attribute, &tag, false, legacy).to_value(),
        None => tagged(attribute, &tag, false).to_value(),
    };
    with_value(AUTOWIRE_ITERATOR, value, Value::Bool(false))
}
