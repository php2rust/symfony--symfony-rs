//! Port of Symfony\Component\TypeInfo\Type\TemplateType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/TemplateType.php

use std::fmt;

use crate::Type;

/// A template placeholder, such as `T` in `Collection<T>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TemplateType {
    name: String,
    bound: Box<Type>,
}

impl TemplateType {
    pub fn new(name: impl Into<String>, bound: Type) -> Self {
        Self {
            name: name.into(),
            bound: Box::new(bound),
        }
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_bound(&self) -> &Type {
        &self.bound
    }

    /// `getWrappedType()`: the bound.
    pub fn get_wrapped_type(&self) -> &Type {
        &self.bound
    }
}

impl fmt::Display for TemplateType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}
