//! Port of Symfony\Component\DependencyInjection\Attribute\AutoconfigureTag.php:
//! an `#[Autoconfigure]` that only adds one tag.
//!
//! Upstream: symfony/dependency-injection Attribute/AutoconfigureTag.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::autoconfigure::{self, single_tag};
use super::{AUTOCONFIGURE_TAG, arg, non_null_arg, object};
use crate::class_metadata::AttributeMetadata;

/// The parameters of `AutoconfigureTag::__construct()`.
#[derive(Debug, Clone, PartialEq)]
pub struct Arguments {
    /// `?string $name = null`: the tag name; `null` lets the class name
    /// be the tag.
    pub name: Option<Value>,
    /// `array|\Closure $attributes = []`: a closure, or a
    /// `[class-string, method]` callable, computes the attributes from
    /// each tagged class.
    pub attributes: Value,
}

impl Default for Arguments {
    fn default() -> Self {
        Self {
            name: None,
            attributes: Value::Array(PhpArray::new()),
        }
    }
}

impl Arguments {
    /// The arguments of a recorded `#[AutoconfigureTag(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        Self {
            name: non_null_arg(attribute, 0, "name"),
            attributes: arg(attribute, 1, "attributes").unwrap_or(Value::Array(PhpArray::new())),
        }
    }
}

/// `new AutoconfigureTag(...)`: `parent::__construct(tags: [[$name ?? 0
/// => $attributes]])`.
pub fn new(arguments: &Arguments) -> Value {
    let parent = autoconfigure::Arguments {
        tags: Some(single_tag(
            arguments.name.as_ref(),
            arguments.attributes.clone(),
        )),
        ..autoconfigure::Arguments::default()
    };
    object(AUTOCONFIGURE_TAG, autoconfigure::properties(&parent))
}
