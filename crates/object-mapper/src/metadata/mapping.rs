//! Port of Symfony\Component\ObjectMapper\Metadata\Mapping.php: a `Map`
//! with the target class it was made for.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/Mapping.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};

use crate::attribute::{Map, map};

/// `Symfony\Component\ObjectMapper\Metadata\Mapping`.
pub const CLASS: &str = "Symfony\\Component\\ObjectMapper\\Metadata\\Mapping";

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

    /// `$m->targetClass`, when it is not empty.
    pub fn for_target_class(&self) -> Option<&str> {
        self.target_class.as_deref().filter(|c| !c.is_empty())
    }

    /// The mapping as a PHP object.
    pub fn to_value(&self) -> Value {
        Value::new_object(self.clone())
    }

    /// The mapping a PHP object of its class is.
    pub fn from_value(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        if let Some(mapping) = object.downcast_ref::<Self>() {
            return Some(mapping.clone());
        }
        if !object.class().eq_ignore_ascii_case(CLASS) {
            return None;
        }
        let properties = object.properties();
        let at = |name: &str| {
            properties
                .get(&Key::from(name))
                .cloned()
                .unwrap_or_default()
        };
        let text = |name: &str| match at(name) {
            Value::Null => None,
            value => value
                .to_php_string()
                .map(|text| text.to_string_lossy().into_owned()),
        };
        Some(Self {
            target: text("target"),
            source: text("source"),
            if_: at("if"),
            transform: at("transform"),
            target_class: text("targetClass"),
        })
    }
}

impl PhpObject for Mapping {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let text = |text: &Option<String>| text.as_deref().map_or(Value::Null, Value::string);
        let mut properties = PhpArray::new();
        properties.insert("target", text(&self.target));
        properties.insert("source", text(&self.source));
        properties.insert("if", self.if_.clone());
        properties.insert("transform", self.transform.clone());
        properties.insert("targetClass", text(&self.target_class));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        map::CLASS.eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }

    fn deep_clone(&self, cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(Arc::new(Self {
            if_: cloner.value(&self.if_)?,
            transform: cloner.value(&self.transform)?,
            ..self.clone()
        }))
    }
}
