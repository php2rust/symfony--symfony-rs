//! Port of Symfony\Component\Security\Core\Authentication\AuthenticationTrustResolver.php
//! and its interface.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/AuthenticationTrustResolver.php Authentication/AuthenticationTrustResolverInterface.php

use php_value::PhpObject;

use super::token::remember_me_token::REMEMBER_ME_TOKEN;
use super::token::token_interface::is_instance_of;
use super::token::{SwitchUserToken, TokenInterface};

/// `interface AuthenticationTrustResolverInterface`.
pub trait AuthenticationTrustResolverInterface: Send + Sync {
    /// `isAuthenticated($token)`.
    fn is_authenticated(&self, token: Option<&dyn TokenInterface>) -> bool;

    /// `isRememberMe($token)`.
    fn is_remember_me(&self, token: Option<&dyn TokenInterface>) -> bool;

    /// `isFullFledged($token)`.
    fn is_full_fledged(&self, token: Option<&dyn TokenInterface>) -> bool;
}

/// `class AuthenticationTrustResolver`.
#[derive(Debug, Default, Clone, Copy)]
pub struct AuthenticationTrustResolver;

impl AuthenticationTrustResolverInterface for AuthenticationTrustResolver {
    fn is_authenticated(&self, token: Option<&dyn TokenInterface>) -> bool {
        token.is_some_and(|token| token.get_user().is_some())
    }

    fn is_remember_me(&self, token: Option<&dyn TokenInterface>) -> bool {
        // an impersonation is only as trusted as the authentication of the
        // impersonator
        let token = token.map(|token| {
            (token as &dyn PhpObject)
                .downcast_ref::<SwitchUserToken>()
                .map_or(token, |switch| &**switch.get_original_token())
        });
        token.is_some_and(|token| is_instance_of(token, REMEMBER_ME_TOKEN))
    }

    fn is_full_fledged(&self, token: Option<&dyn TokenInterface>) -> bool {
        self.is_authenticated(token) && !self.is_remember_me(token)
    }
}
