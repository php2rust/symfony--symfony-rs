//! Port of
//! Symfony\Component\JsonSchema\DefinitionPolicy\DefinitionPolicyInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema DefinitionPolicy/DefinitionPolicyInterface.php

pub mod short_name_definition_policy;

use std::sync::Arc;

pub use short_name_definition_policy::ShortNameDefinitionPolicy;
use symfony_type_info::Type;

use crate::{Configuration, DefinitionParent, Result, SchemaDocument};

/// `DefinitionPolicyInterface`: names the definition describing a class
/// under a given configuration.
///
/// The name is the identity of a definition: it is asked every time a
/// class is reached and a definition is only built for the first
/// occurrence of a name, with that occurrence's parent. Anything that
/// changes the shape of the definition (groups, attributes, a format, the
/// owning property...) must therefore be part of the name. The generator
/// throws when two different shapes (type arguments, class or
/// shape-relevant configuration) get the same name in a document; a
/// difference coming only from the parent cannot be detected and the first
/// occurrence wins.
///
/// A policy that needs a state for a document can keep it by the
/// document's [`SchemaDocument::identity`].
pub trait DefinitionPolicyInterface: Send + Sync {
    /// `nameFor($type, $config, $document, $parent)`: `type` is an object
    /// type or a generic type around one; `parent` is `None` for the root
    /// definition.
    ///
    /// # Errors
    ///
    /// What the policy throws.
    fn name_for(
        &self,
        ty: &Type,
        config: &Configuration,
        document: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<String>;

    /// `$this::class`, for the message about two shapes with one name.
    fn class(&self) -> &str;
}
