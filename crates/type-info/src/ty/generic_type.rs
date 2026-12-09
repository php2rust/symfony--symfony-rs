//! Port of Symfony\Component\TypeInfo\Type\GenericType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/GenericType.php

use std::fmt;

use crate::{Exception, Type, TypeIdentifier};

/// A generic type: a type that holds variable parts, such as
/// `array<int, string>` or `Collection<User>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GenericType {
    ty: Box<Type>,
    variable_types: Vec<Type>,
}

impl GenericType {
    /// `new GenericType($type, ...$variableTypes)`: `ty` is a builtin
    /// `array` or `iterable`, or an object type.
    pub fn new(ty: Type, variable_types: Vec<Type>) -> Result<Self, Exception> {
        match &ty {
            Type::Builtin(builtin)
                if !matches!(
                    builtin.get_type_identifier(),
                    TypeIdentifier::Array | TypeIdentifier::Iterable
                ) =>
            {
                return Err(Exception::invalid_argument(format!(
                    "Cannot create \"Symfony\\Component\\TypeInfo\\Type\\GenericType\" with \"{ty}\" type."
                )));
            }
            Type::Builtin(_) | Type::Object(_) | Type::Enum(_) | Type::BackedEnum(_) => {}
            other => {
                return Err(Exception::TypeError(format!(
                    "Symfony\\Component\\TypeInfo\\Type\\GenericType::__construct(): Argument #1 ($type) must be of type Symfony\\Component\\TypeInfo\\Type\\BuiltinType|Symfony\\Component\\TypeInfo\\Type\\ObjectType, {} given",
                    other.php_class()
                )));
            }
        }
        Ok(Self {
            ty: Box::new(ty),
            variable_types,
        })
    }

    /// `getWrappedType()`: the main type.
    pub fn get_wrapped_type(&self) -> &Type {
        &self.ty
    }

    pub fn get_variable_types(&self) -> &[Type] {
        &self.variable_types
    }
}

impl fmt::Display for GenericType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}<", self.ty)?;
        let mut glue = "";
        for t in &self.variable_types {
            write!(f, "{glue}{t}")?;
            glue = ", ";
        }
        f.write_str(">")
    }
}
