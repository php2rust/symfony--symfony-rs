//! Port of Symfony\Component\Validator\ObjectInitializerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator ObjectInitializerInterface.php

use php2rs_compatibility_tools::value::Object;

use crate::exception::Error;

/// `ObjectInitializerInterface`: prepares an object before the validator
/// reads it (for example, loads a lazy proxy).
pub trait ObjectInitializerInterface: Send + Sync {
    /// `initialize($object)`.
    fn initialize(&self, object: &Object) -> Result<(), Error>;
}
