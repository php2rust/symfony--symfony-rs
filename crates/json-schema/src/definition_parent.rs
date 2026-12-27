//! Port of Symfony\Component\JsonSchema\DefinitionParent.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema DefinitionParent.php

use std::sync::Arc;

use crate::Configuration;

/// `DefinitionParent`: the property through which a nested definition is
/// reached, chained up to the root definition.
///
/// The configuration is the one in effect for the owning class, before it
/// is narrowed for the property.
#[derive(Debug, Clone, PartialEq)]
pub struct DefinitionParent {
    pub class: String,
    pub property: String,
    pub config: Configuration,
    pub parent: Option<Arc<Self>>,
}

impl DefinitionParent {
    /// `new DefinitionParent($class, $property, $config, $parent)`.
    pub fn new(
        class: &str,
        property: &str,
        config: Configuration,
        parent: Option<Arc<Self>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            class: class.to_owned(),
            property: property.to_owned(),
            config,
            parent,
        })
    }
}
