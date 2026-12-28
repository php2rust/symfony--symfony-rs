//! Port of Symfony\Component\Security\Http\Controller\SecurityTokenValueResolver.php:
//! resolves an argument typed `TokenInterface` (or a token class) to the
//! token of the token storage.
//!
//! `is_subclass_of($type, TokenInterface::class)` reads the token classes
//! this port knows: security-core's, and those other crates declare with
//! [`register_token_type`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Controller/SecurityTokenValueResolver.php

use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::Value;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::argument_resolver::ValueResolverInterface;
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::exception::{HttpArgs, HttpException, Throwable};
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::token_interface::{TOKEN_INTERFACE, token_value};

/// `SecurityTokenValueResolver::class`.
pub const SECURITY_TOKEN_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Security\\Http\\Controller\\SecurityTokenValueResolver";

/// `Response::HTTP_UNAUTHORIZED`.
const HTTP_UNAUTHORIZED: i64 = 401;

/// The classes that implement `TokenInterface`, beyond security-core's.
static TOKEN_TYPES: LazyLock<RwLock<Vec<String>>> = LazyLock::new(|| {
    RwLock::new(
        [
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\AbstractToken",
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\NullToken",
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\PreAuthenticatedToken",
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\RememberMeToken",
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\SwitchUserToken",
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\UsernamePasswordToken",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
    )
});

/// Declares `class` a class that implements `TokenInterface` (for
/// `is_subclass_of($type, TokenInterface::class)`).
pub fn register_token_type(class: &str) {
    let mut types = TOKEN_TYPES.write().unwrap_or_else(PoisonError::into_inner);
    if !types.iter().any(|t| t.eq_ignore_ascii_case(class)) {
        types.push(class.to_owned());
    }
}

/// `is_subclass_of($type, TokenInterface::class)`.
fn is_token_type(class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    TOKEN_TYPES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .any(|t| t.eq_ignore_ascii_case(class))
}

/// `final class SecurityTokenValueResolver implements ValueResolverInterface`.
pub struct SecurityTokenValueResolver {
    token_storage: Arc<dyn TokenStorageInterface>,
}

impl SecurityTokenValueResolver {
    /// `new SecurityTokenValueResolver($tokenStorage)`.
    pub fn new(token_storage: Arc<dyn TokenStorageInterface>) -> Self {
        Self { token_storage }
    }
}

impl ValueResolverInterface for SecurityTokenValueResolver {
    fn class(&self) -> &str {
        SECURITY_TOKEN_VALUE_RESOLVER
    }

    fn resolve(
        &self,
        _request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let Some(type_name) = argument.get_type() else {
            return Ok(Vec::new());
        };
        if TOKEN_INTERFACE != type_name && !is_token_type(type_name) {
            return Ok(Vec::new());
        }

        if let Some(token) = self
            .token_storage
            .get_token()
            .map_err(|e| Arc::new(e) as Throwable)?
        {
            return Ok(vec![token_value(&token)]);
        }

        if argument.is_nullable() {
            return Ok(Vec::new());
        }

        Err(Arc::new(HttpException::new(
            HTTP_UNAUTHORIZED,
            HttpArgs::message("A security token is required but the token storage is empty."),
        )))
    }
}
