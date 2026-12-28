//! Port of Symfony\Component\TypeInfo\Type\EnumType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/EnumType.php

use std::fmt;

use php2rs_compatibility_tools::value::Value;

use crate::ty::{Identifier, object_type};

/// An enum (an `ObjectType` of a `\UnitEnum` class).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EnumType {
    class_name: String,
}

impl EnumType {
    pub fn new(class_name: impl Into<String>) -> Self {
        Self {
            class_name: class_name.into(),
        }
    }

    pub fn get_class_name(&self) -> &str {
        &self.class_name
    }

    pub fn is_identified_by(&self, identifiers: &[Identifier<'_>]) -> bool {
        object_type::is_identified_by(&self.class_name, identifiers)
    }

    pub fn accepts(&self, value: &Value) -> bool {
        object_type::accepts(&self.class_name, value)
    }
}

impl fmt::Display for EnumType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.class_name)
    }
}
