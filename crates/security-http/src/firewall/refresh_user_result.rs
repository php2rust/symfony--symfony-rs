//! Port of Symfony\Component\Security\Http\Firewall\RefreshUserResult.php:
//! what `ContextListener::refreshUser()` found.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/RefreshUserResult.php

use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;

/// `final class RefreshUserResult`.
#[derive(Default)]
pub(super) struct RefreshUserResult {
    /// `$token`: `None` when the token is deauthenticated.
    pub(super) token: Option<TokenRef>,
    /// `$deauthenticationReason`.
    pub(super) deauthentication_reason: Option<String>,
    /// `$providerClasses`.
    pub(super) provider_classes: Vec<String>,
    /// `$exception`.
    pub(super) exception: Option<Error>,
}

impl RefreshUserResult {
    /// `new RefreshUserResult($token)`.
    pub(super) fn refreshed(token: TokenRef) -> Self {
        Self {
            token: Some(token),
            ..Self::default()
        }
    }

    /// `new RefreshUserResult(null, $deauthenticationReason,
    /// $providerClasses, $exception)`.
    pub(super) fn deauthenticated(
        reason: String,
        provider_classes: Vec<String>,
        exception: Option<Error>,
    ) -> Self {
        Self {
            token: None,
            deauthentication_reason: Some(reason),
            provider_classes,
            exception,
        }
    }
}
