//! Port of Symfony\Component\Security\Core\Validator\Constraints\UserPasswordValidator.php:
//! a value is valid when it is the current user's password.
//!
//! The user's salt: PHP passes `getSalt()` for a
//! `LegacyPasswordAuthenticatedUserInterface`. Security Core's users here
//! have no such interface, so no salt is passed, as the
//! `CheckCredentialsListener` port does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Validator/Constraints/UserPasswordValidator.php

use std::sync::Arc;

use php_value::{Thrown, Value};
use symfony_password_hasher::PasswordHasherFactoryInterface;
use symfony_password_hasher::hasher::password_hasher_factory_interface::HasherSubject;
use symfony_validator::constraint::Constraint;
use symfony_validator::constraint_validator::ConstraintValidatorInterface;
use symfony_validator::constraints::expect_constraint;
use symfony_validator::context::execution_context::ExecutionContext;
use symfony_validator::exception::{Class, Error};

use super::UserPassword;
use crate::authentication::token::storage::TokenStorageInterface;
use crate::user::password_user::{PASSWORD_AUTHENTICATED_USER_INTERFACE, PasswordUser};

/// `class UserPasswordValidator extends ConstraintValidator`.
pub struct UserPasswordValidator {
    token_storage: Arc<dyn TokenStorageInterface>,
    hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
}

impl std::fmt::Debug for UserPasswordValidator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UserPasswordValidator")
            .finish_non_exhaustive()
    }
}

impl UserPasswordValidator {
    /// `UserPasswordValidator::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Core\\Validator\\Constraints\\UserPasswordValidator";

    /// `new UserPasswordValidator($tokenStorage, $hasherFactory)`.
    pub fn new(
        token_storage: Arc<dyn TokenStorageInterface>,
        hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
    ) -> Self {
        Self {
            token_storage,
            hasher_factory,
        }
    }
}

/// What PHP throws as an exception the validator does not know.
fn thrown(class: &str, message: impl Into<String>) -> Error {
    Error::php(Thrown::new(class, message.into(), 0))
}

impl ConstraintValidatorInterface for UserPasswordValidator {
    fn validate(
        &self,
        password: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<UserPassword>(constraint)?;

        let password = match password {
            Value::Null => None,
            Value::String(password) if password.is_empty() => None,
            Value::String(password) => Some(password.to_string_lossy().into_owned()),
            other => return Err(Error::unexpected_type(other, "string")),
        };
        let Some(password) = password else {
            context
                .build_violation(constraint.message.as_str())?
                .set_code(UserPassword::INVALID_PASSWORD_ERROR)
                .add_violation()?;
            return Ok(());
        };

        let token = self
            .token_storage
            .get_token()
            .map_err(|e| Error::php(e.to_thrown()))?
            .ok_or_else(|| thrown("Error", "Call to a member function getUser() on null"))?;
        let user = token.get_user();
        let Some(user) = user.as_ref().and_then(PasswordUser::of) else {
            let debug_type = user
                .as_ref()
                .map_or_else(|| "null".to_owned(), |user| user.class().to_owned());
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The \"{debug_type}\" class must implement the \"{PASSWORD_AUTHENTICATED_USER_INTERFACE}\" interface."
                ),
            ));
        };

        let hasher = self
            .hasher_factory
            .get_password_hasher(HasherSubject::Object(&user))
            .map_err(|e| thrown("RuntimeException", e.to_string()))?;

        let valid = match user.get_password_of_user() {
            None => false,
            Some(user_password) => hasher
                .verify(&user_password, &password, None)
                .map_err(|e| thrown("RuntimeException", e.to_string()))?,
        };
        if !valid {
            context
                .build_violation(constraint.message.as_str())?
                .set_code(UserPassword::INVALID_PASSWORD_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
