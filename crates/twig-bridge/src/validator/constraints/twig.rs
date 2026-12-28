//! Port of Symfony\Bridge\Twig\Validator\Constraints\Twig.php: the
//! constraint that a value is a valid Twig template.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Validator/Constraints/Twig.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_validator::constraint::{ConstraintBase, ConstraintRef};
use symfony_validator::constraints::arguments::{self, Bound, Signature};
use symfony_validator::constraints::{ClassName, Common};
use symfony_validator::exception::Error;

/// `#[Twig]`: a property or method attribute, repeatable.
#[derive(Debug, Clone, PartialEq)]
pub struct Twig {
    pub base: ConstraintBase,
    pub message: String,
    pub skip_deprecations: bool,
}

impl Twig {
    /// `Twig::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Twig\\Validator\\Constraints\\Twig";
    /// `INVALID_TWIG_ERROR`.
    pub const INVALID_TWIG_ERROR: &'static str = "e7fc55d5-e586-4cc1-924e-d27ee7fcd1b5";
    /// `ERROR_NAMES`.
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::INVALID_TWIG_ERROR, "INVALID_TWIG_ERROR")];
    /// The default `$message`.
    pub const MESSAGE: &'static str = "This value is not a valid Twig template.";

    /// `new Twig(message: $message, skipDeprecations: $skipDeprecations,
    /// groups: $groups, payload: $payload)`.
    #[must_use]
    pub fn new(message: Option<&str>, skip_deprecations: Option<bool>, common: Common) -> Self {
        Self {
            base: ConstraintBase::new(common.groups, common.payload),
            message: message.unwrap_or(Self::MESSAGE).to_owned(),
            skip_deprecations: skip_deprecations.unwrap_or(true),
        }
    }

    /// `(array) $constraint`.
    #[must_use]
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("skipDeprecations", Value::Bool(self.skip_deprecations));
        properties
    }

    /// The constructor's signature: `string $message, bool
    /// $skipDeprecations, ?array $groups, mixed $payload` (with
    /// `#[HasNamedArguments]`).
    pub const SIGNATURE: Signature = Signature {
        class: Self::CLASS,
        parameters: &["message", "skipDeprecations", "groups", "payload"],
        required: 0,
    };

    /// `new Twig(...)` from bound arguments.
    ///
    /// # Errors
    ///
    /// Upstream's errors for arguments of the wrong type.
    pub fn from_arguments(bound: &mut Bound) -> Result<ConstraintRef, Error> {
        let message = bound.string("message")?;
        let skip_deprecations = bound.bool("skipDeprecations")?;
        Ok(Arc::new(Self::new(
            message.as_deref(),
            skip_deprecations,
            bound.common()?,
        )))
    }

    /// Lets the validator build the constraint from attributes and
    /// arguments, as PHP's autoloader finds the class.
    pub fn register() {
        arguments::register(Self::SIGNATURE, Self::from_arguments);
    }
}

impl Default for Twig {
    fn default() -> Self {
        Self::new(None, None, Common::default())
    }
}

impl ClassName for Twig {
    const NAME: &'static str = Self::CLASS;
}

symfony_validator::constraint!(Twig {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});
