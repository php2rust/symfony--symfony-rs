//! Port of Symfony\Component\Workflow\Validator\DefinitionValidatorInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Validator/DefinitionValidatorInterface.php

use crate::definition::Definition;
use crate::exception::Result;

pub trait DefinitionValidatorInterface: Send + Sync {
    /// `validate($definition, $name)`: an `InvalidDefinitionException`
    /// when the definition is not valid.
    fn validate(&self, definition: &Definition, name: &str) -> Result<()>;
}
