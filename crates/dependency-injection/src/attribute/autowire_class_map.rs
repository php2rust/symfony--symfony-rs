//! Port of Symfony\Component\DependencyInjection\Attribute\AutowireClassMap.php:
//! autowires a map of the classes that have a resource tag.
//!
//! Upstream: symfony/dependency-injection Attribute/AutowireClassMap.php

use php2rs_compatibility_tools::value::Value;

use super::autowire::with_value;
use super::autowire_iterator::exclude_list;
use super::{AUTOWIRE_CLASS_MAP, arg, string_arg};
use crate::argument::TaggedClassMapArgument;
use crate::class_metadata::AttributeMetadata;

/// The parameters of `AutowireClassMap::__construct()`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arguments {
    /// `string $tag`.
    pub tag: String,
    /// `?string $indexAttribute`: the last segment of the tag when `None`.
    pub index_attribute: Option<String>,
    /// `string|array $exclude`: the classes to leave out.
    pub exclude: Vec<String>,
}

impl Arguments {
    /// The arguments of a recorded `#[AutowireClassMap(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        Self {
            tag: string_arg(attribute, 0, "tag").unwrap_or_default(),
            index_attribute: string_arg(attribute, 1, "indexAttribute"),
            exclude: exclude_list(arg(attribute, 2, "exclude")),
        }
    }
}

/// `new AutowireClassMap(...)`.
pub fn new(arguments: &Arguments) -> Value {
    let argument = TaggedClassMapArgument::new(
        &arguments.tag,
        arguments.index_attribute.as_deref(),
        arguments.exclude.clone(),
    );
    with_value(AUTOWIRE_CLASS_MAP, argument.to_value(), Value::Bool(false))
}
