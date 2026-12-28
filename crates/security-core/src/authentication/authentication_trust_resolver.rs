//! Port of Symfony\Component\Security\Core\Authentication\AuthenticationTrustResolver.php
//! and its interface.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/AuthenticationTrustResolver.php Authentication/AuthenticationTrustResolverInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpObject, Value};
use symfony_clock::PsrClockInterface;
use symfony_deprecation_contracts::trigger_deprecation;

use super::token::remember_me_token::REMEMBER_ME_TOKEN;
use super::token::token_interface::{TOKEN_INTERFACE, is_instance_of};
use super::token::{SwitchUserToken, TokenInterface};

/// `interface AuthenticationTrustResolverInterface`.
pub trait AuthenticationTrustResolverInterface: Send + Sync {
    /// `isAuthenticated($token)`.
    fn is_authenticated(&self, token: Option<&dyn TokenInterface>) -> bool;

    /// `isRememberMe($token)`.
    fn is_remember_me(&self, token: Option<&dyn TokenInterface>) -> bool;

    /// `isFullFledged($token)`.
    fn is_full_fledged(&self, token: Option<&dyn TokenInterface>) -> bool;

    /// `isAuthenticatedRecently($token)`: whether the user authenticated
    /// recently enough for a sensitive action. `None` is a resolver whose
    /// class does not have the method, whatever the token is; that is
    /// deprecated since Symfony 8.2.
    fn is_authenticated_recently(&self, token: Option<&dyn TokenInterface>) -> Option<bool> {
        let _ = token;
        None
    }

    /// `isAuthenticatedVeryRecently($token)`, for the most sensitive
    /// actions. `None` is as for
    /// [`AuthenticationTrustResolverInterface::is_authenticated_recently`].
    fn is_authenticated_very_recently(&self, token: Option<&dyn TokenInterface>) -> Option<bool> {
        let _ = token;
        None
    }

    /// `get_debug_type($trustResolver)`, for the deprecation messages.
    fn debug_type(&self) -> &str {
        AUTHENTICATION_TRUST_RESOLVER_INTERFACE
    }
}

/// `AuthenticationTrustResolverInterface::class`.
pub const AUTHENTICATION_TRUST_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolverInterface";

/// `AuthenticationTrustResolver::class`.
pub const AUTHENTICATION_TRUST_RESOLVER: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolver";

/// `class AuthenticationTrustResolver`.
#[derive(Debug, Clone)]
pub struct AuthenticationTrustResolver {
    recent_authentication_lifetime: i64,
    very_recent_authentication_lifetime: i64,
    clock: Option<Arc<dyn PsrClockInterface>>,
}

impl Default for AuthenticationTrustResolver {
    /// `new AuthenticationTrustResolver()`: two hours and five minutes.
    fn default() -> Self {
        Self::new(2 * 3600, 5 * 60, None)
    }
}

impl AuthenticationTrustResolver {
    /// `new AuthenticationTrustResolver($recentAuthenticationLifetime,
    /// $veryRecentAuthenticationLifetime, $clock)`: the seconds during which
    /// an interactive authentication counts as recent, and as very recent.
    pub fn new(
        recent_authentication_lifetime: i64,
        very_recent_authentication_lifetime: i64,
        clock: Option<Arc<dyn PsrClockInterface>>,
    ) -> Self {
        Self {
            recent_authentication_lifetime,
            very_recent_authentication_lifetime,
            clock,
        }
    }

    /// `isAuthenticatedWithin($token, $lifetime)`, for a token of which the
    /// caller already knows whether it is full fledged (a subclass can
    /// override `isFullFledged()`).
    pub fn is_authenticated_within(
        &self,
        token: Option<&dyn TokenInterface>,
        is_full_fledged: bool,
        lifetime: i64,
    ) -> bool {
        let Some(token) = token.filter(|_| is_full_fledged) else {
            return false;
        };
        let Some(proofs) = token.get_authentication_proofs() else {
            trigger_deprecation(
                b"symfony/security-core",
                b"8.2",
                format!(
                    "Not implementing \"{}::getAuthenticationProofs()\" is deprecated, the method will be added to \"{TOKEN_INTERFACE}\" in 9.0; no authentication proof is read until then.",
                    token.class()
                )
                .as_bytes(),
            );
            return false;
        };
        let Some(last) = proofs.values().map(proof_time).max() else {
            return false;
        };
        let now = self
            .clock
            .as_ref()
            .map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
                clock.now().get_timestamp()
            });

        now.saturating_sub(last) <= lifetime
    }
}

/// The Unix timestamp of a proof.
fn proof_time(proof: &Value) -> i64 {
    php2rs_compatibility_tools::value::ops::to_int(proof)
}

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

    /// The default answers on time alone, counted from whichever method was
    /// proven last.
    fn is_authenticated_recently(&self, token: Option<&dyn TokenInterface>) -> Option<bool> {
        Some(self.is_authenticated_within(
            token,
            self.is_full_fledged(token),
            self.recent_authentication_lifetime,
        ))
    }

    fn is_authenticated_very_recently(&self, token: Option<&dyn TokenInterface>) -> Option<bool> {
        Some(self.is_authenticated_within(
            token,
            self.is_full_fledged(token),
            self.very_recent_authentication_lifetime,
        ))
    }

    fn debug_type(&self) -> &'static str {
        AUTHENTICATION_TRUST_RESOLVER
    }
}
