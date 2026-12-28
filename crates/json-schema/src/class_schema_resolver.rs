//! Port of
//! Symfony\Component\JsonSchema\ClassSchemaResolver\ClassSchemaResolverInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema ClassSchemaResolver/ClassSchemaResolverInterface.php

pub mod native_class_schema_resolver;

use std::sync::Arc;

pub use native_class_schema_resolver::NativeClassSchemaResolver;
use php2rs_compatibility_tools::value::PhpArray;
use symfony_type_info::Type;

use crate::{Configuration, DefinitionParent, Result, SchemaDocument};

/// `ClassSchemaResolverInterface`: describes a class with an inline schema
/// instead of a definition.
///
/// Resolvers are asked in order every time a class is reached (root type,
/// property, collection value, union member) before a definition is named,
/// and the first schema is inlined as is. Value objects serialized as
/// scalars (dates, UUIDs, enums) or relations rendered as links are
/// typical use cases: the parent tells through which property the class is
/// reached.
///
/// The schema is still subject to the null syntax of the dialect when the
/// type is nullable, definition processors do not run on it.
///
/// [`SchemaDocument::describe`] gives the schema of other types, for
/// example the classes a value can be one of.
pub trait ClassSchemaResolverInterface: Send + Sync {
    /// `resolve($type, $config, $document, $parent)`: `None` when the class
    /// is not supported. `ty` is an object type or a generic type around
    /// one, `parent` the property through which the class is reached,
    /// `None` for the root type.
    ///
    /// # Errors
    ///
    /// What the resolver throws.
    fn resolve(
        &self,
        ty: &Type,
        config: &Configuration,
        document: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<Option<PhpArray>>;
}
