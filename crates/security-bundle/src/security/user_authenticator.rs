//! Port of Symfony\Bundle\SecurityBundle\Security\UserAuthenticator.php: a
//! decorator that delegates to the authenticator manager of the current
//! firewall.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Security/UserAuthenticator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use psr_container::ContainerInterface;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::user::UserRef;
use symfony_security_http::authentication::authenticator_manager::{
    AuthenticatorInterface, UserAuthenticatorInterface,
};
use symfony_security_http::authenticator::passport::badge::BadgeRef;

use super::firewall_aware::FirewallAware;
use super::firewall_map::FirewallMap;

/// `UserAuthenticator::class`.
pub const USER_AUTHENTICATOR: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\UserAuthenticator";

/// `final class UserAuthenticator implements UserAuthenticatorInterface`.
pub struct UserAuthenticator(FirewallAware);

impl UserAuthenticator {
    /// `new UserAuthenticator($firewallMap, $userAuthenticators,
    /// $requestStack)`.
    pub fn new(
        firewall_map: Arc<FirewallMap>,
        user_authenticators: Arc<dyn ContainerInterface>,
        request_stack: RequestStack,
    ) -> Self {
        Self(FirewallAware::new(
            firewall_map,
            user_authenticators,
            request_stack,
            USER_AUTHENTICATOR,
            None,
        ))
    }
}

impl UserAuthenticatorInterface for UserAuthenticator {
    fn authenticate_user(
        &self,
        user: UserRef,
        authenticator: &Arc<dyn AuthenticatorInterface>,
        request: &RequestHandle,
        badges: Vec<BadgeRef>,
        attributes: PhpArray,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let service = self.0.get_for_firewall()?;
        let user_authenticator = crate::security_helper::user_authenticator_of(&service)
            .ok_or_else(|| {
                Arc::new(Error::php(
                    "TypeError",
                    format!(
                        "{USER_AUTHENTICATOR}::authenticateUser(): the firewall's service is not a Symfony\\Component\\Security\\Http\\Authentication\\UserAuthenticatorInterface"
                    ),
                )) as Throwable
            })?;
        user_authenticator.authenticate_user(user, authenticator, request, badges, attributes)
    }
}
