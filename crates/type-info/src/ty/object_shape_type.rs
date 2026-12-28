//! Port of Symfony\Component\TypeInfo\Type\ObjectShapeType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/ObjectShapeType.php

use std::fmt;

use php2rs_compatibility_tools::value::array::compare_keys;
use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};

use crate::TypeIdentifier;
use crate::ty::array_shape_type::quote_key;
use crate::ty::{Identifier, ShapeItem};

/// The exact shape of an anonymous object: `object{id: int, name?:
/// string}`, sorted by key and always sealed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObjectShapeType {
    shape: Vec<(Key, ShapeItem)>,
}

impl ObjectShapeType {
    pub fn new(shape: Vec<(Key, ShapeItem)>) -> Self {
        let mut shape = shape;
        shape.sort_by(|(a, _), (b, _)| compare_keys(a, b));
        Self { shape }
    }

    /// `getShape()`, sorted by key.
    pub fn get_shape(&self) -> &[(Key, ShapeItem)] {
        &self.shape
    }

    /// `isIdentifiedBy()`: by `object` only.
    pub fn is_identified_by(identifiers: &[Identifier<'_>]) -> bool {
        identifiers.iter().any(|identifier| match identifier {
            Identifier::Type(id) => *id == TypeIdentifier::Object,
            Identifier::Name(name) => *name == TypeIdentifier::Object.value(),
        })
    }

    /// `get_object_vars($value)`: the public properties.
    pub(crate) fn object_vars(object: &dyn PhpObject) -> PhpArray {
        match (object.class_info(), object.property_store()) {
            (Some(class), Some(store)) => engine::public_properties(class, store),
            _ => object.properties(),
        }
    }

    /// `accepts()`: the public properties (`get_object_vars()`) match
    /// the shape.
    pub fn accepts(&self, value: &Value) -> Result<bool, Thrown> {
        let Value::Object(object) = value else {
            return Ok(false);
        };
        let vars = Self::object_vars(&**object);
        for (key, item) in &self.shape {
            if !item.optional && !vars.contains_key(key) {
                return Ok(false);
            }
        }
        for (key, item_value) in vars.iter() {
            let Some((_, item)) = self.shape.iter().find(|(k, _)| k == key) else {
                return Ok(false);
            };
            if !item.ty.accepts(item_value)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

impl fmt::Display for ObjectShapeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let items: Vec<String> = self
            .shape
            .iter()
            .map(|(key, value)| {
                let mut item_key = quote_key(&key.bytes());
                if value.optional {
                    item_key.push('?');
                }
                format!("{item_key}: {}", value.ty)
            })
            .collect();
        write!(f, "object{{{}}}", items.join(", "))
    }
}
