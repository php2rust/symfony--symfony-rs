//! Port of
//! Symfony\Component\JsonSchema\DefinitionProcessor\DefinitionProcessorInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema DefinitionProcessor/DefinitionProcessorInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_type_info::Type;

use crate::{Configuration, DefinitionParent, Result, SchemaDocument};

/// `DefinitionProcessorInterface`: post-processes every object definition
/// once its properties are assembled.
///
/// Processors run in order on each definition, once per definition name,
/// after the definitions of its properties have been built (children
/// first). They run on every definition, before
/// [`Schema::flatten`](crate::Schema::flatten) inlines any of them, but not
/// on the inline schemas returned by a class schema resolver.
///
/// A processor can only change the definition it receives: wrapping it,
/// adding properties or keywords. [`SchemaDocument::describe`] gives the
/// schema of other types to reference.
pub trait DefinitionProcessorInterface: Send + Sync {
    /// `process($definition, $type, $config, $document, $parent)`: `parent`
    /// is `None` for the root definition.
    ///
    /// # Errors
    ///
    /// What the processor throws.
    fn process(
        &self,
        definition: PhpArray,
        ty: &Type,
        config: &Configuration,
        document: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<PhpArray>;
}
