//! Port of Symfony\Component\TypeInfo\Type\ObjectType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/ObjectType.php

use std::fmt;

use php2rs_compatibility_tools::value::Value;

use crate::ty::Identifier;
use crate::{TypeIdentifier, class_table, php};

/// An object of a class: `\DateTime`, `App\Entity\User`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObjectType {
    class_name: String,
}

impl ObjectType {
    pub fn new(class_name: impl Into<String>) -> Self {
        Self {
            class_name: class_name.into(),
        }
    }

    pub fn get_class_name(&self) -> &str {
        &self.class_name
    }

    pub fn is_identified_by(&self, identifiers: &[Identifier<'_>]) -> bool {
        is_identified_by(&self.class_name, identifiers)
    }

    pub fn accepts(&self, value: &Value) -> bool {
        accepts(&self.class_name, value)
    }
}

/// `ObjectType::isIdentifiedBy()`, which the enum types inherit.
pub(crate) fn is_identified_by(class_name: &str, identifiers: &[Identifier<'_>]) -> bool {
    identifiers.iter().any(|identifier| match identifier {
        Identifier::Type(id) => *id == TypeIdentifier::Object,
        Identifier::Name(name) => {
            *name == TypeIdentifier::Object.value() || class_table::is_a(class_name, name)
        }
    })
}

/// `$value instanceof $this->className`.
pub(crate) fn accepts(class_name: &str, value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| php::instance_of(&**object, class_name))
}

impl fmt::Display for ObjectType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.class_name)
    }
}
