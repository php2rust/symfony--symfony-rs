//! Port of Symfony\Component\TypeInfo\Type\BuiltinType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/BuiltinType.php

use std::fmt;

use php2rs_compatibility_tools::value::{Value, stream};

use crate::ty::Identifier;
use crate::{TypeIdentifier, php};

/// A PHP native type: `int`, `string`, `array`, `mixed`, ...
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuiltinType {
    type_identifier: TypeIdentifier,
}

impl BuiltinType {
    pub const fn new(type_identifier: TypeIdentifier) -> Self {
        Self { type_identifier }
    }

    pub const fn get_type_identifier(self) -> TypeIdentifier {
        self.type_identifier
    }

    pub fn is_identified_by(self, identifiers: &[Identifier<'_>]) -> bool {
        identifiers.iter().any(|identifier| match identifier {
            Identifier::Type(id) => *id == self.type_identifier,
            Identifier::Name(name) => *name == self.type_identifier.value(),
        })
    }

    pub const fn is_nullable(self) -> bool {
        matches!(
            self.type_identifier,
            TypeIdentifier::Null | TypeIdentifier::Mixed
        )
    }

    pub fn accepts(self, value: &Value) -> bool {
        match self.type_identifier {
            TypeIdentifier::Array => matches!(value, Value::Array(_)),
            TypeIdentifier::Bool => matches!(value, Value::Bool(_)),
            TypeIdentifier::Callable => php::is_callable(value),
            TypeIdentifier::False => matches!(value, Value::Bool(false)),
            TypeIdentifier::Float => matches!(value, Value::Float(_)),
            TypeIdentifier::Int => matches!(value, Value::Int(_)),
            TypeIdentifier::Iterable => php::is_iterable(value),
            TypeIdentifier::Mixed => true,
            TypeIdentifier::Null => matches!(value, Value::Null),
            TypeIdentifier::Object => matches!(value, Value::Object(_)),
            TypeIdentifier::Resource => stream::is_resource(value),
            TypeIdentifier::String => matches!(value, Value::String(_)),
            TypeIdentifier::True => matches!(value, Value::Bool(true)),
            TypeIdentifier::Never | TypeIdentifier::Void => false,
        }
    }
}

impl fmt::Display for BuiltinType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.type_identifier.value())
    }
}
