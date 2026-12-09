//! Port of Symfony\Component\PropertyInfo\Extractor\ConstructorExtractor.php:
//! the type of a property from the constructor argument of the same name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Extractor/ConstructorExtractor.php

use std::fmt;
use std::sync::Arc;

use symfony_type_info::{Exception, Type};

use crate::{ConstructorArgumentTypeExtractor, Context, PropertyTypeExtractor};

/// Asks the constructor argument type extractors in turn.
#[derive(Default, Clone)]
pub struct ConstructorExtractor {
    extractors: Vec<Arc<dyn ConstructorArgumentTypeExtractor>>,
}

impl fmt::Debug for ConstructorExtractor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConstructorExtractor")
            .field("extractors", &self.extractors.len())
            .finish()
    }
}

impl ConstructorExtractor {
    /// `new ConstructorExtractor($extractors)`.
    pub const fn new(extractors: Vec<Arc<dyn ConstructorArgumentTypeExtractor>>) -> Self {
        Self { extractors }
    }
}

impl PropertyTypeExtractor for ConstructorExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        _context: &Context,
    ) -> Result<Option<Type>, Exception> {
        for extractor in &self.extractors {
            if let Some(value) = extractor.get_type_from_constructor(class, property)? {
                return Ok(Some(value));
            }
        }

        Ok(None)
    }
}
