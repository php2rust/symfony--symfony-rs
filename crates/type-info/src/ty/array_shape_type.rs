//! Port of Symfony\Component\TypeInfo\Type\ArrayShapeType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/ArrayShapeType.php

use std::fmt;

use php2rs_compatibility_tools::value::array::compare_keys;
use php2rs_compatibility_tools::value::{Key, Thrown, Value};

use crate::ty::{CollectionType, IsList, ShapeItem, unique};
use crate::{Exception, Type, TypeIdentifier};

/// The exact shape of an array: `array{id: int, name?: string, ...}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArrayShapeType {
    collection: CollectionType,
    shape: Vec<(Key, ShapeItem)>,
    extra_key_type: Option<Box<Type>>,
    extra_value_type: Option<Box<Type>>,
}

impl ArrayShapeType {
    /// `new ArrayShapeType($shape, $extraKeyType, $extraValueType)`.
    pub fn new(
        shape: Vec<(Key, ShapeItem)>,
        extra_key_type: Option<Type>,
        extra_value_type: Option<Type>,
    ) -> Result<Self, Exception> {
        Self::with_list(shape, extra_key_type, extra_value_type, IsList::No)
    }

    /// `new ArrayShapeType($shape, $extraKeyType, $extraValueType, $isList)`:
    /// the shape of a list has the keys `0..n`.
    pub fn with_list(
        shape: Vec<(Key, ShapeItem)>,
        extra_key_type: Option<Type>,
        extra_value_type: Option<Type>,
        is_list: IsList,
    ) -> Result<Self, Exception> {
        let key_types = unique(
            shape
                .iter()
                .map(|(k, _)| match k {
                    Key::Int(_) => Type::int(),
                    Key::Str(_) => Type::string(),
                })
                .collect(),
        );
        let key_type = match key_types.len() {
            0 if is_list == IsList::Yes => Type::int(),
            0 => Type::array_key(),
            1 => key_types[0].clone(),
            _ => Type::union(key_types)?,
        };
        let value_types: Vec<Type> = shape.iter().map(|(_, v)| v.ty.clone()).collect();
        let value_type = if value_types.is_empty() {
            Type::mixed()
        } else {
            CollectionType::merge_collection_value_types(&value_types)?
        };
        let collection = CollectionType::new(
            Type::generic(
                Type::builtin(TypeIdentifier::Array),
                vec![key_type, value_type],
            )?,
            is_list,
        )?;
        let mut sorted_shape = shape;
        sorted_shape.sort_by(|(a, _), (b, _)| compare_keys(a, b));
        if extra_key_type.is_some() != extra_value_type.is_some() {
            let (missing, given) = if extra_key_type.is_some() {
                ("extraValueType", "extraKeyType")
            } else {
                ("extraKeyType", "extraValueType")
            };
            return Err(Exception::invalid_argument(format!(
                "You must provide a value for \"${missing}\" when \"${given}\" is provided."
            )));
        }
        if let Some(key) = &extra_key_type
            && !key.is_identified_by(&[TypeIdentifier::Int.into(), TypeIdentifier::String.into()])
        {
            return Err(Exception::invalid_argument(format!(
                "\"{key}\" is not a valid array key type."
            )));
        }
        Ok(Self {
            collection,
            shape: sorted_shape,
            extra_key_type: extra_key_type.map(Box::new),
            extra_value_type: extra_value_type.map(Box::new),
        })
    }

    /// The collection part (`ArrayShapeType` extends `CollectionType`).
    pub const fn as_collection(&self) -> &CollectionType {
        &self.collection
    }

    /// `getShape()`, sorted by key.
    pub fn get_shape(&self) -> &[(Key, ShapeItem)] {
        &self.shape
    }

    pub const fn is_sealed(&self) -> bool {
        self.extra_value_type.is_none()
    }

    pub fn get_extra_key_type(&self) -> Option<&Type> {
        self.extra_key_type.as_deref()
    }

    pub fn get_extra_value_type(&self) -> Option<&Type> {
        self.extra_value_type.as_deref()
    }

    fn item(&self, key: &Key) -> Option<&ShapeItem> {
        self.shape.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn accepts(&self, value: &Value) -> Result<bool, Thrown> {
        let Value::Array(array) = value else {
            return Ok(false);
        };
        if self.collection.is_list() && !array.is_list() {
            return Ok(false);
        }
        for (key, item) in &self.shape {
            if !item.optional && !array.contains_key(key) {
                return Ok(false);
            }
        }
        for (key, item_value) in array.iter() {
            if let Some(item) = self.item(key) {
                if !item.ty.accepts(item_value)? {
                    return Ok(false);
                }
                continue;
            }
            let (Some(extra_key), Some(extra_value)) =
                (&self.extra_key_type, &self.extra_value_type)
            else {
                return Ok(false);
            };
            if !extra_key.accepts(&key.to_value())? || !extra_value.accepts(item_value)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// `addcslashes($key, "'\\")`.
pub(crate) fn quote_key(key: &[u8]) -> String {
    let mut quoted = String::from("'");
    for c in String::from_utf8_lossy(key).chars() {
        if c == '\'' || c == '\\' {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('\'');
    quoted
}

impl fmt::Display for ArrayShapeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut items = Vec::new();
        for (key, value) in &self.shape {
            let mut item_key = match key {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => quote_key(s.as_bytes()),
            };
            if value.optional {
                item_key.push('?');
            }
            items.push(format!("{item_key}: {}", value.ty));
        }
        if let (Some(key), Some(value)) = (&self.extra_key_type, &self.extra_value_type) {
            let mixed = value.is_identified_by(&[TypeIdentifier::Mixed.into()]);
            items.push(if self.collection.is_list() {
                if mixed {
                    "...".to_owned()
                } else {
                    format!("...<{value}>")
                }
            } else if key.is_identified_by(&[TypeIdentifier::Int.into()])
                && key.is_identified_by(&[TypeIdentifier::String.into()])
                && mixed
            {
                "...".to_owned()
            } else {
                format!("...<{key}, {value}>")
            });
        }
        let kind = if self.collection.is_list() {
            "list"
        } else {
            "array"
        };
        write!(f, "{kind}{{{}}}", items.join(", "))
    }
}
