//! Port of Symfony\Component\Security\Http\RememberMe\SignatureRememberMeHandler.php:
//! a stateless remember-me cookie, signed with the user's properties.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http RememberMe/SignatureRememberMeHandler.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_clock::PsrClockInterface;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_core::signature::SignatureHasher;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::{
    AbstractRememberMeHandler, RememberMeDetails, RememberMeHandlerInterface, RememberMeOptions,
};

/// `final class SignatureRememberMeHandler extends AbstractRememberMeHandler`.
pub struct SignatureRememberMeHandler {
    parent: AbstractRememberMeHandler,
    signature_hasher: Arc<SignatureHasher>,
    clock: Option<Arc<dyn PsrClockInterface>>,
}

/// `InvalidSignatureException` and `ExpiredSignatureException` as an
/// `AuthenticationException` with the exception as previous.
fn authentication(e: Error) -> Error {
    let message = match e.class {
        Class::InvalidSignature => "The cookie's hash is invalid.",
        Class::ExpiredSignature => "The cookie has expired.",
        _ => return e,
    };
    Error::new(Class::Authentication, message).with_previous(e)
}

impl SignatureRememberMeHandler {
    /// `new SignatureRememberMeHandler($signatureHasher, $userProvider,
    /// $requestStack, $options, $logger)`.
    pub fn new(
        signature_hasher: Arc<SignatureHasher>,
        user_provider: Arc<dyn UserProviderInterface>,
        request_stack: RequestStack,
        options: RememberMeOptions,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            parent: AbstractRememberMeHandler::new(user_provider, request_stack, options, logger),
            signature_hasher,
            clock: None,
        }
    }

    /// `$clock`: the clock of the expiration times.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn PsrClockInterface>) -> Self {
        self.clock = Some(clock);
        self
    }

    /// `processRememberMe($rememberMeDetails, $user)`: checks the hash and
    /// renews the cookie.
    ///
    /// # Errors
    ///
    /// `AuthenticationException` for an invalid or expired hash.
    pub fn process_remember_me(
        &self,
        remember_me_details: &RememberMeDetails,
        user: &UserRef,
    ) -> Result<(), Error> {
        self.signature_hasher
            .verify_signature_hash(
                user,
                remember_me_details.get_expires(),
                remember_me_details.get_value(),
            )
            .map_err(authentication)?;

        self.create_remember_me_cookie(user)
    }
}

impl RememberMeHandlerInterface for SignatureRememberMeHandler {
    fn create_remember_me_cookie(&self, user: &UserRef) -> Result<(), Error> {
        let now = self
            .clock
            .as_ref()
            .map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
                clock.now().get_timestamp()
            });
        let expires = now + self.parent.options().lifetime;
        let value = self
            .signature_hasher
            .compute_signature_hash(user, expires)?;

        let details = RememberMeDetails::new(&user.get_user_identifier(), expires, &value);
        self.parent.create_cookie(Some(&details))
    }

    fn consume_remember_me_cookie(
        &self,
        remember_me_details: &RememberMeDetails,
    ) -> Result<UserRef, Error> {
        self.signature_hasher
            .accept_signature_hash(
                remember_me_details.get_user_identifier(),
                remember_me_details.get_expires(),
                remember_me_details.get_value(),
            )
            .map_err(authentication)?;

        self.parent
            .consume_remember_me_cookie(remember_me_details, |details, user| {
                self.process_remember_me(details, user)
            })
    }

    fn clear_remember_me_cookie(&self) -> Result<(), Error> {
        self.parent.clear_remember_me_cookie()
    }
}
