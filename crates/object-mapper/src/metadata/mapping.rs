//! Port of Symfony\Component\ObjectMapper\Metadata\Mapping.php: a `Map`
//! with the target class it was made for.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/Mapping.php

use php_value::Value;

use crate::attribute::Map;

/// `final class Mapping extends Map`.
#[derive(Debug, Clone, PartialEq)]
pub struct Mapping {
    pub target: Option<String>,
    pub source: Option<String>,
    pub if_: Value,
    pub transform: Value,
    /// The target class a reverse class map made the mapping for.
    pub target_class: Option<String>,
}

impl Mapping {
    /// `new Mapping($target, $source, $if, $transform, $targetClass)`.
    pub fn new(
        target: Option<&str>,
        source: Option<&str>,
        if_: Value,
        transform: Value,
        target_class: Option<&str>,
    ) -> Self {
        Self {
            target: target.map(str::to_owned),
            source: source.map(str::to_owned),
            if_,
            transform,
            target_class: target_class.map(str::to_owned),
        }
    }

    /// `new Mapping(target: $target)`.
    pub fn target(target: &str) -> Self {
        Self::new(Some(target), None, Value::Null, Value::Null, None)
    }

    /// The mapping a `#[Map]` attribute gives.
    pub fn from_map(map: Map) -> Self {
        Self {
            target: map.target,
            source: map.source,
            if_: map.if_,
            transform: map.transform,
            target_class: None,
        }
    }

    /// `$m->if`: whether a condition was given (`null` is none).
    pub const fn has_if(&self) -> bool {
        !matches!(self.if_, Value::Null)
    }

    /// Whether the condition is one to evaluate: neither missing nor a
    /// constant `true` or `false`.
    pub fn has_condition(&self) -> bool {
        !matches!(self.if_, Value::Bool(_)) && self.if_.is_truthy()
    }

    /// `$m->transform` is truthy.
    pub fn has_transform(&self) -> bool {
        self.transform.is_truthy()
    }
}
