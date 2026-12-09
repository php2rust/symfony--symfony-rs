//! Port of Symfony\Component\TypeInfo\Type\NullableType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/NullableType.php

use std::fmt;

use crate::ty::UnionType;
use crate::{Exception, Type};

/// A nullable type: the union of a type and `null` (`?int`,
/// `int|string|null`) that also wraps the type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NullableType {
    union: UnionType,
    ty: Box<Type>,
}

impl NullableType {
    /// `new NullableType($type)`.
    pub fn new(ty: Type) -> Result<Self, Exception> {
        if ty.is_nullable() {
            return Err(Exception::invalid_argument(format!(
                "Cannot create a \"Symfony\\Component\\TypeInfo\\Type\\NullableType\" with \"{ty}\" because it is already nullable."
            )));
        }
        let mut types = vec![Type::null()];
        match &ty {
            Type::Union(union) => types.extend(union.get_types().iter().cloned()),
            other => types.push(other.clone()),
        }
        Ok(Self {
            union: UnionType::construct(types, true)?,
            ty: Box::new(ty),
        })
    }

    /// `getTypes()`: the wrapped type's parts and `null`, sorted.
    pub fn get_types(&self) -> &[Type] {
        self.union.get_types()
    }

    /// The union part (`NullableType` extends `UnionType`).
    pub const fn as_union(&self) -> &UnionType {
        &self.union
    }

    pub fn get_wrapped_type(&self) -> &Type {
        &self.ty
    }
}

impl fmt::Display for NullableType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.union.fmt(f)
    }
}

impl NullableType {
    /// The wrapped type, taken out of the nullable type.
    pub(crate) fn into_wrapped_type(self) -> Type {
        *self.ty
    }
}
