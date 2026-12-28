//! Port of Symfony\Component\TypeInfo\Type\CollectionType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/CollectionType.php

use std::collections::HashSet;
use std::fmt;

use php2rs_compatibility_tools::value::{Thrown, Value};

use crate::ty::{Identifier, base_accepts};
use crate::{Exception, Type, TypeIdentifier, php};

const COLLECTION_TYPE: &str = "Symfony\\Component\\TypeInfo\\Type\\CollectionType";

/// A key/value collection type: `array`, `iterable`, `list<int>`,
/// `Collection<string, User>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CollectionType {
    ty: Box<Type>,
    is_list: bool,
}

/// Whether a collection is a list (`list<T>`): its keys are `0..n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsList {
    No,
    Yes,
}

impl From<bool> for IsList {
    fn from(is_list: bool) -> Self {
        if is_list { Self::Yes } else { Self::No }
    }
}

impl CollectionType {
    /// `new CollectionType($type, $isList)`: `ty` is a builtin `array` or
    /// `iterable`, an object type or a generic type.
    pub fn new(ty: Type, is_list: IsList) -> Result<Self, Exception> {
        match &ty {
            Type::Builtin(builtin)
                if !matches!(
                    builtin.get_type_identifier(),
                    TypeIdentifier::Array | TypeIdentifier::Iterable
                ) =>
            {
                return Err(Exception::invalid_argument(format!(
                    "Cannot create \"{COLLECTION_TYPE}\" with \"{ty}\" type."
                )));
            }
            Type::Builtin(_)
            | Type::Object(_)
            | Type::Enum(_)
            | Type::BackedEnum(_)
            | Type::Generic(_) => {}
            other => {
                return Err(Exception::TypeError(format!(
                    "{COLLECTION_TYPE}::__construct(): Argument #1 ($type) must be of type Symfony\\Component\\TypeInfo\\Type\\BuiltinType|Symfony\\Component\\TypeInfo\\Type\\ObjectType|Symfony\\Component\\TypeInfo\\Type\\GenericType, {} given",
                    other.php_class()
                )));
            }
        }
        let collection = Self {
            ty: Box::new(ty),
            is_list: is_list == IsList::Yes,
        };
        if collection.is_list {
            if !collection
                .ty
                .is_identified_by(&[TypeIdentifier::Array.into()])
            {
                return Err(Exception::invalid_argument(format!(
                    "Cannot create a \"{COLLECTION_TYPE}\" as list when type is not \"array\"."
                )));
            }
            let key_type = collection.get_collection_key_type();
            if !matches!(&key_type, Type::Builtin(b) if b.get_type_identifier() == TypeIdentifier::Int)
            {
                return Err(Exception::invalid_argument(format!(
                    "\"{key_type}\" is not a valid list key type."
                )));
            }
        } else if let Type::Generic(generic) = &*collection.ty
            && matches!(generic.get_wrapped_type(), Type::Builtin(b) if b.get_type_identifier() == TypeIdentifier::Array)
        {
            let key_type = collection.get_collection_key_type();
            assert_valid_array_key_type(&key_type, &key_type)?;
        }
        Ok(collection)
    }

    /// `mergeCollectionValueTypes()`: one type for the values of a
    /// collection holding `types`.
    pub fn merge_collection_value_types(types: &[Type]) -> Result<Type, Exception> {
        if types.is_empty() {
            return Err(Exception::invalid_argument("The $types cannot be empty."));
        }
        let mut normalized = Vec::new();
        let mut bool_types = Vec::new();
        let mut object_types = Vec::new();
        let mut seen = HashSet::new();
        for ty in types {
            let parts = match ty {
                Type::Union(union) => union.get_types(),
                Type::Nullable(nullable) => nullable.get_types(),
                other => std::slice::from_ref(other),
            };
            for t in parts {
                if !seen.insert(t) {
                    continue;
                }
                if t.is_identified_by(&[TypeIdentifier::Mixed.into()]) {
                    return Ok(Type::mixed());
                }
                if t.is_identified_by(&[
                    TypeIdentifier::True.into(),
                    TypeIdentifier::False.into(),
                    TypeIdentifier::Bool.into(),
                ]) {
                    bool_types.push(t.clone());
                    continue;
                }
                if t.is_identified_by(&[TypeIdentifier::Object.into()]) {
                    object_types.push(t.clone());
                    continue;
                }
                normalized.push(t.clone());
            }
        }
        if let Some(first) = bool_types.first() {
            normalized.push(if bool_types.len() > 1 {
                Type::bool()
            } else {
                first.clone()
            });
        }
        if !object_types.is_empty() {
            let has_builtin_object = object_types
                .iter()
                .any(|t| t.is_satisfied_by(&|t: &Type| matches!(t, Type::Builtin(_))));
            if has_builtin_object {
                normalized.push(Type::object());
            } else {
                normalized.extend(object_types);
            }
        }
        if normalized.len() > 1 {
            Type::union(normalized)
        } else {
            Ok(normalized.remove(0))
        }
    }

    pub fn get_wrapped_type(&self) -> &Type {
        &self.ty
    }

    pub const fn is_list(&self) -> bool {
        self.is_list
    }

    pub fn get_collection_key_type(&self) -> Type {
        if let Type::Generic(generic) = &*self.ty {
            return match generic.get_variable_types() {
                [key, _] => key.clone(),
                [_] => Type::int(),
                _ => Type::array_key(),
            };
        }
        Type::array_key()
    }

    pub fn get_collection_value_type(&self) -> Type {
        if let Type::Generic(generic) = &*self.ty {
            return match generic.get_variable_types() {
                [_, value] | [value] => value.clone(),
                _ => Type::mixed(),
            };
        }
        Type::mixed()
    }

    /// `accepts()`; `this` is the type the collection is part of (an
    /// array shape is a collection too).
    pub(crate) fn accepts(&self, this: &Type, value: &Value) -> Result<bool, Thrown> {
        if self.is_list && !matches!(value, Value::Array(a) if a.is_list()) {
            return Ok(false);
        }
        if !base_accepts(this, value)? {
            return Ok(false);
        }
        let key_type = self.get_collection_key_type();
        let value_type = self.get_collection_value_type();
        // only iterate values that can be traversed again: other iterators may
        // be one-shot (generators) or destructive (heaps)
        if php::is_traversable_again(value) {
            for (k, v) in php::iterate(value)? {
                if !key_type.accepts(&k)? || !value_type.accepts(&v)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}

fn assert_valid_array_key_type(key_type: &Type, root_type: &Type) -> Result<(), Exception> {
    match key_type {
        Type::Union(union) => {
            for ty in union.get_types() {
                assert_valid_array_key_type(ty, root_type)?;
            }
            Ok(())
        }
        Type::Nullable(nullable) => {
            for ty in nullable.get_types() {
                assert_valid_array_key_type(ty, root_type)?;
            }
            Ok(())
        }
        Type::Template(template) => assert_valid_array_key_type(template.get_bound(), root_type),
        Type::Builtin(builtin)
            if matches!(
                builtin.get_type_identifier(),
                TypeIdentifier::Int | TypeIdentifier::String
            ) =>
        {
            Ok(())
        }
        _ => Err(Exception::invalid_argument(format!(
            "\"{root_type}\" is not a valid array key type."
        ))),
    }
}

impl fmt::Display for CollectionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_list
            && self
                .ty
                .is_identified_by(&[Identifier::Type(TypeIdentifier::Array)])
        {
            return write!(f, "list<{}>", self.get_collection_value_type());
        }
        self.ty.fmt(f)
    }
}
