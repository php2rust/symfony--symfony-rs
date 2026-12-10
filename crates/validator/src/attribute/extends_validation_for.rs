//! Port of Symfony\Component\Validator\Attribute\ExtendsValidationFor.php:
//! declares that the constraints of the class it is on are added to
//! another class.
//!
//! Classes that use this attribute should contain only properties and
//! methods that exist on the target class (not necessarily all of them).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Attribute/ExtendsValidationFor.php

/// `ExtendsValidationFor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtendsValidationFor {
    /// The class the constraints are added to.
    pub class: String,
}

impl ExtendsValidationFor {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Attribute\\ExtendsValidationFor";

    /// `new ExtendsValidationFor($class)`.
    pub fn new(class: &str) -> Self {
        Self {
            class: class.to_owned(),
        }
    }
}
