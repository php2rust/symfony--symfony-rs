//! Port of Symfony\Component\Security\Core\Validator\Constraints\UserPassword.php:
//! the constraint that a value is the user's current password.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Validator/Constraints/UserPassword.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_validator::constraint::{ConstraintBase, ConstraintRef};
use symfony_validator::constraints::Common;
use symfony_validator::constraints::arguments::{self, Bound, Signature};
use symfony_validator::exception::Error;

/// `#[UserPassword]`: a property or method attribute, repeatable.
#[derive(Debug, Clone, PartialEq)]
pub struct UserPassword {
    pub base: ConstraintBase,
    pub message: String,
    pub service: String,
}

impl UserPassword {
    /// `UserPassword::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Core\\Validator\\Constraints\\UserPassword";
    /// `INVALID_PASSWORD_ERROR`.
    pub const INVALID_PASSWORD_ERROR: &'static str = "2d2a8bb4-ddc8-45e4-9b0f-8670d3a3e290";
    /// `ERROR_NAMES`.
    pub const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::INVALID_PASSWORD_ERROR, "INVALID_PASSWORD_ERROR")];
    /// The default `$message`.
    pub const MESSAGE: &'static str = "This value should be the user's current password.";
    /// The default `$service`.
    pub const SERVICE: &'static str = "security.validator.user_password";

    /// `new UserPassword(message: $message, service: $service, groups:
    /// $groups, payload: $payload)`.
    pub fn new(message: Option<&str>, service: Option<&str>, common: Common) -> Self {
        Self {
            base: ConstraintBase::new(common.groups, common.payload),
            message: message.unwrap_or(Self::MESSAGE).to_owned(),
            service: service.unwrap_or(Self::SERVICE).to_owned(),
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("service", Value::from(self.service.as_str()));
        properties
    }

    /// The constructor's signature: `?array $options, ?string $message,
    /// ?string $service, ?array $groups, mixed $payload` (with
    /// `#[HasNamedArguments]`).
    pub const SIGNATURE: Signature = Signature {
        class: Self::CLASS,
        parameters: &["options", "message", "service", "groups", "payload"],
        required: 0,
    };

    /// `new UserPassword(...)` from bound arguments.
    ///
    /// # Errors
    ///
    /// Upstream's errors for an options array or arguments of the wrong
    /// type.
    pub fn from_arguments(bound: &mut Bound) -> Result<ConstraintRef, Error> {
        bound.no_options("?array")?;
        let message = bound.string("message")?;
        let service = bound.string("service")?;
        Ok(Arc::new(Self::new(
            message.as_deref(),
            service.as_deref(),
            bound.common()?,
        )))
    }

    /// Lets the validator build the constraint from attributes and
    /// arguments, as PHP's autoloader finds the class.
    pub fn register() {
        arguments::register(Self::SIGNATURE, Self::from_arguments);
    }
}

impl symfony_validator::constraints::ClassName for UserPassword {
    const NAME: &'static str = Self::CLASS;
}

symfony_validator::constraint!(UserPassword {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }

    /// `validatedBy()`: the service id.
    fn validated_by(&self) -> String {
        self.service.clone()
    }
});
