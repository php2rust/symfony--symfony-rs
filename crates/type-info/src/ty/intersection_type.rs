//! Port of Symfony\Component\TypeInfo\Type\IntersectionType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/IntersectionType.php

use std::fmt;

use crate::ty::{sort_unique, union_type};
use crate::{Exception, Type};

const INTERSECTION_TYPE: &str = "Symfony\\Component\\TypeInfo\\Type\\IntersectionType";

/// An intersection of object types, such as `\Traversable&\Countable`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IntersectionType {
    types: Vec<Type>,
}

impl IntersectionType {
    /// `new IntersectionType(...$types)`.
    pub fn new(types: Vec<Type>) -> Result<Self, Exception> {
        if types.len() < 2 {
            return Err(Exception::invalid_argument(format!(
                "\"{INTERSECTION_TYPE}\" expects at least 2 types."
            )));
        }
        for ty in &types {
            if ty.is_composite() {
                return Err(Exception::invalid_argument(format!(
                    "Cannot set \"{ty}\" as a \"{INTERSECTION_TYPE}\" part."
                )));
            }
            let mut ty = ty;
            while let Some(wrapped) = ty.get_wrapped_type() {
                ty = wrapped;
            }
            if !ty.is_object_type() {
                return Err(Exception::invalid_argument(format!(
                    "Cannot set \"{ty}\" as a \"{INTERSECTION_TYPE}\" part."
                )));
            }
        }
        Ok(Self {
            types: sort_unique(types),
        })
    }

    pub fn get_types(&self) -> &[Type] {
        &self.types
    }
}

impl fmt::Display for IntersectionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        union_type::join(f, &self.types, "&")
    }
}
