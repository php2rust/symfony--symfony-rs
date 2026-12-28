//! Port of symfony/json-streamer Mapping/PropertyMetadata.php.
//!
//! A value transformer is a service id or a closure ([`Closure`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Mapping/PropertyMetadata.php

use php2rs_compatibility_tools::value::Thrown;
use symfony_type_info::Type;

use crate::php::Closure;
use crate::{Error, Result};

/// A value transformer: a service id, or a closure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueTransformerRef {
    /// The id of a `PropertyValueTransformerInterface` service.
    Service(String),
    /// A closure.
    Closure(Closure),
}

impl From<&str> for ValueTransformerRef {
    fn from(id: &str) -> Self {
        Self::Service(id.to_owned())
    }
}

/// `PropertyMetadata`: a property's name (none for a synthetic one), type
/// and value transformers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyMetadata {
    name: Option<String>,
    ty: Type,
    value_transformers: Vec<ValueTransformerRef>,
}

impl PropertyMetadata {
    /// `new PropertyMetadata($name, $type, $valueTransformers)`.
    pub const fn new(
        name: Option<String>,
        ty: Type,
        value_transformers: Vec<ValueTransformerRef>,
    ) -> Self {
        Self {
            name,
            ty,
            value_transformers,
        }
    }

    /// `PropertyMetadata::createSynthetic($type, $valueTransformers)`.
    pub const fn create_synthetic(ty: Type, value_transformers: Vec<ValueTransformerRef>) -> Self {
        Self::new(None, ty, value_transformers)
    }

    /// `getName()`.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// `withName($name)`.
    #[must_use]
    pub fn with_name(&self, name: Option<String>) -> Self {
        Self::new(name, self.ty.clone(), self.value_transformers.clone())
    }

    /// `getType()`.
    pub const fn get_type(&self) -> &Type {
        &self.ty
    }

    /// `withType($type)`.
    #[must_use]
    pub fn with_type(&self, ty: Type) -> Self {
        Self::new(self.name.clone(), ty, self.value_transformers.clone())
    }

    /// `getValueTransformers()`.
    pub fn value_transformers(&self) -> &[ValueTransformerRef] {
        &self.value_transformers
    }

    /// `withValueTransformers($valueTransformers)`.
    #[must_use]
    pub fn with_value_transformers(&self, value_transformers: Vec<ValueTransformerRef>) -> Self {
        Self::new(self.name.clone(), self.ty.clone(), value_transformers)
    }

    /// `withAdditionalValueTransformer($valueTransformer)`: added once
    /// (`array_unique()`).
    ///
    /// # Errors
    ///
    /// PHP's `Error` when `array_unique()` compares a closure (it cannot
    /// be converted to a string).
    pub fn with_additional_value_transformer(
        &self,
        value_transformer: ValueTransformerRef,
    ) -> Result<Self> {
        let mut value_transformers = self.value_transformers.clone();
        value_transformers.push(value_transformer);
        if value_transformers.len() > 1
            && value_transformers
                .iter()
                .any(|t| matches!(t, ValueTransformerRef::Closure(_)))
        {
            return Err(Error::php(Thrown::new(
                "Error",
                "Object of class Closure could not be converted to string",
                0,
            )));
        }
        let mut unique: Vec<ValueTransformerRef> = Vec::new();
        for transformer in value_transformers {
            if !unique.contains(&transformer) {
                unique.push(transformer);
            }
        }
        Ok(self.with_value_transformers(unique))
    }
}
