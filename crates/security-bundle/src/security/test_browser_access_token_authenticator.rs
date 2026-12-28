//! Port of Symfony\Bundle\SecurityBundle\Security\TestBrowserAccessTokenAuthenticator.php:
//! authenticates
//! the user that `KernelBrowser::loginUser()` sends with each request, on a
//! firewall that reads an access token.
//!
//! The user is loaded like for a real access token, and the token attributes
//! given to `loginUser()` are added to the authenticated token. When the request
//! contains its own access token, the decorated authenticator handles it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Security/TestBrowserAccessTokenAuthenticator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::token_interface::token_of;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_http::authentication::AuthenticatorInterface;
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::authenticator::passport::badge::UserBadge;
use symfony_security_http::entry_point::AuthenticationEntryPointInterface;

/// `TestBrowserAccessTokenAuthenticator::class`.
pub const CLASS: &str =
    "Symfony\\Bundle\\SecurityBundle\\Security\\TestBrowserAccessTokenAuthenticator";

/// The request attribute that holds the test tokens by firewall name.
const TEST_TOKENS: &str = "_security_test_tokens";

/// `final class TestBrowserAccessTokenAuthenticator implements
/// AuthenticatorInterface, FallbackAuthenticationEntryPointInterface`.
pub struct TestBrowserAccessTokenAuthenticator {
    authenticator: Arc<dyn AuthenticatorInterface>,
    firewall_name: String,
    user_provider: Option<Arc<dyn UserProviderInterface>>,
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

impl TestBrowserAccessTokenAuthenticator {
    /// `new TestBrowserAccessTokenAuthenticator($authenticator,
    /// $firewallName, $userProvider)`: the authenticator is an entry point
    /// too.
    pub fn new(
        authenticator: Arc<dyn AuthenticatorInterface>,
        firewall_name: impl Into<String>,
        user_provider: Option<Arc<dyn UserProviderInterface>>,
    ) -> Self {
        Self {
            authenticator,
            firewall_name: firewall_name.into(),
            user_provider,
        }
    }

    /// `getTestToken($request)`: the test token of the firewall, when it has
    /// a user.
    fn get_test_token(&self, request: &RequestHandle) -> Option<TokenRef> {
        let tokens = request.with(|r| r.attributes().get(TEST_TOKENS, Value::Null));
        let token = tokens
            .as_array()?
            .get(&Key::from(self.firewall_name.as_str()))
            .and_then(token_of)?;
        token.get_user().is_some().then_some(token)
    }
}

impl AuthenticatorInterface for TestBrowserAccessTokenAuthenticator {
    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        let supports = self.authenticator.supports(request)?;

        if supports == Some(false) && self.get_test_token(request).is_some() {
            return Ok(None);
        }
        Ok(supports)
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let user = if self.authenticator.supports(request)? == Some(false) {
            self.get_test_token(request)
                .and_then(|token| token.get_user().map(|user| (token, user)))
        } else {
            None
        };
        let Some((token, user)) = user else {
            return self.authenticator.authenticate(request);
        };

        let identifier = user.get_user_identifier();
        let badge = match &self.user_provider {
            Some(provider) => {
                let badge = UserBadge::new(&identifier, None, None, None).map_err(security)?;
                badge.set_user_loader_provider(Arc::clone(provider));
                badge
            }
            None => UserBadge::with_loader(&identifier, move |_, _| Ok(Some(user.clone())))
                .map_err(security)?,
        };
        let mut passport = Passport::self_validating(badge, Vec::new());
        passport.set_attribute(CLASS, Value::Array(token.get_attributes()));

        Ok(passport)
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        let token = self.authenticator.create_token(passport, firewall_name)?;

        if let Value::Array(mut attributes) = passport.get_attribute(CLASS, Value::Null) {
            for (name, value) in &token.get_attributes() {
                if !attributes.contains_key(name) {
                    attributes.insert(name.clone(), value.clone());
                }
            }
            token.set_attributes(attributes).map_err(security)?;
        }

        Ok(token)
    }

    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
        firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.authenticator
            .on_authentication_success(request, token, firewall_name)
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.authenticator
            .on_authentication_failure(request, exception)
    }

    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        Some(self)
    }
}

impl AuthenticationEntryPointInterface for TestBrowserAccessTokenAuthenticator {
    fn is_fallback(&self) -> bool {
        true
    }

    fn start(
        &self,
        request: &RequestHandle,
        auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable> {
        match self.authenticator.as_entry_point() {
            Some(entry_point) => entry_point.start(request, auth_exception),
            None => Err(security(Error::php(
                "Error",
                format!(
                    "Call to undefined method {}::start()",
                    self.authenticator.class()
                ),
            ))),
        }
    }
}
