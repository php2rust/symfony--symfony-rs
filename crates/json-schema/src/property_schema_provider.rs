//! Port of
//! Symfony\Component\JsonSchema\PropertySchemaProvider\PropertySchemaProviderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema PropertySchemaProvider/PropertySchemaProviderInterface.php

use php2rs_compatibility_tools::value::PhpArray;

use crate::{Configuration, Result, SchemaDocument};

/// `PropertySchemaProviderInterface`: supplies the whole schema of a
/// property, replacing the one generated from its type.
///
/// Providers are asked in order for each property and the first schema
/// wins. It is used as is: the property type is not visited, no definition
/// is created and no null syntax is applied. The default value,
/// readOnly/writeOnly and the property schema enrichers still apply on top
/// of it.
///
/// The configuration is the one of the class owning the property.
///
/// [`SchemaDocument::describe`] gives the schema of other types, to
/// reference them from the provided schema.
pub trait PropertySchemaProviderInterface: Send + Sync {
    /// `provide($class, $property, $config, $document)`: `None` to let the
    /// schema be generated from the property type.
    ///
    /// # Errors
    ///
    /// What the provider throws.
    fn provide(
        &self,
        class: &str,
        property: &str,
        config: &Configuration,
        document: &SchemaDocument,
    ) -> Result<Option<PhpArray>>;
}
