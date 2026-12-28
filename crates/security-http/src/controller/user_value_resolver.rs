//! Port of Symfony\Component\Security\Http\Controller\UserValueResolver.php:
//! supports the argument type of `UserInterface`, or any type with the
//! `#[CurrentUser]` attribute.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Controller/UserValueResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::argument_resolver::ValueResolverInterface;
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::user::user_interface::{USER_INTERFACE, user_value};

use crate::attribute::current_user::CURRENT_USER;

/// `UserValueResolver::class`.
pub const USER_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Security\\Http\\Controller\\UserValueResolver";

/// `UserValueResolver`.
pub struct UserValueResolver {
    token_storage: Arc<dyn TokenStorageInterface>,
}

impl UserValueResolver {
    /// `new UserValueResolver($tokenStorage)`.
    pub fn new(token_storage: Arc<dyn TokenStorageInterface>) -> Self {
        Self { token_storage }
    }
}

impl ValueResolverInterface for UserValueResolver {
    fn class(&self) -> &str {
        USER_VALUE_RESOLVER
    }

    fn resolve(
        &self,
        _request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        // with the attribute, the type can be any UserInterface implementation
        // otherwise, the type must be UserInterface
        if argument.get_type() != Some(USER_INTERFACE)
            && argument
                .get_attributes_of_type(CURRENT_USER, ArgumentMetadata::IS_INSTANCEOF)
                .is_empty()
        {
            return Ok(Vec::new());
        }

        let Some(user) = self
            .token_storage
            .get_token()
            .map_err(|e| Arc::new(e) as Throwable)?
            .and_then(|t| t.get_user())
        else {
            // if no user is present but a default value exists we use it to prevent the EntityValueResolver or others
            // from attempting resolution of the User as the current logged in user was requested here
            if argument.has_default_value() {
                return Ok(vec![argument.get_default_value()?]);
            }

            if !argument.is_nullable() {
                return Err(Arc::new(Error::access_denied(format!(
                    "There is no logged-in user to pass to ${}, make the argument nullable if you want to allow anonymous access to the action.",
                    argument.get_name()
                ))));
            }

            return Ok(vec![Value::Null]);
        };

        let is_a = |class: &str| user.class() == class || user.instance_of(class);
        let Some(declared) = argument.get_type() else {
            return Ok(vec![user_value(&user)]);
        };
        if is_a(declared) || declared.split('|').any(is_a) {
            return Ok(vec![user_value(&user)]);
        }

        Err(Arc::new(Error::access_denied(format!(
            "The logged-in user is an instance of \"{}\" but a user of type \"{declared}\" is expected.",
            user.class()
        ))))
    }
}
