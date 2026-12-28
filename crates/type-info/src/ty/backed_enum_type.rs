//! Port of Symfony\Component\TypeInfo\Type\BackedEnumType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/BackedEnumType.php

use std::fmt;

use php2rs_compatibility_tools::value::Value;

use crate::ty::{BuiltinType, Identifier, object_type};
use crate::{Exception, TypeIdentifier};

/// A backed enum, with its `int` or `string` backing type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BackedEnumType {
    class_name: String,
    backing_type: BuiltinType,
}

impl BackedEnumType {
    pub fn new(
        class_name: impl Into<String>,
        backing_type: BuiltinType,
    ) -> Result<Self, Exception> {
        let identifier = backing_type.get_type_identifier();
        if identifier != TypeIdentifier::Int && identifier != TypeIdentifier::String {
            return Err(Exception::invalid_argument(format!(
                "Cannot create \"Symfony\\Component\\TypeInfo\\Type\\BackedEnumType\" with \"{backing_type}\" backing type."
            )));
        }
        Ok(Self {
            class_name: class_name.into(),
            backing_type,
        })
    }

    pub fn get_class_name(&self) -> &str {
        &self.class_name
    }

    pub const fn get_backing_type(&self) -> BuiltinType {
        self.backing_type
    }

    pub fn is_identified_by(&self, identifiers: &[Identifier<'_>]) -> bool {
        object_type::is_identified_by(&self.class_name, identifiers)
    }

    pub fn accepts(&self, value: &Value) -> bool {
        object_type::accepts(&self.class_name, value)
    }
}

impl fmt::Display for BackedEnumType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.class_name)
    }
}
