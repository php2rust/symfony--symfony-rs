//! Port of Symfony\Component\Security\Http\EventListener\AuthenticationProofsListener.php:
//! records on the token which authentication methods the user proved, and
//! when: what `IS_AUTHENTICATED_RECENTLY` is decided on.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/AuthenticationProofsListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_clock::PsrClockInterface;
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_security_core::Error;
use symfony_security_core::authentication::authentication_method::UNSPECIFIED;
use symfony_security_core::authentication::token::token_interface::TOKEN_INTERFACE;
use symfony_security_core::authentication::token::{RememberMeToken, TokenRef};

use super::listener_call::{event_as, thrown};
use crate::authenticator::passport::badge::{
    AuthenticationMethodBadge, authentication_method_badge,
};
use crate::event::LoginSuccessEvent;

/// `AuthenticationProofsListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\AuthenticationProofsListener";

/// `final class AuthenticationProofsListener implements
/// EventSubscriberInterface`.
#[derive(Default)]
pub struct AuthenticationProofsListener {
    clock: Option<Arc<dyn PsrClockInterface>>,
}

impl AuthenticationProofsListener {
    /// `new AuthenticationProofsListener($clock)`.
    pub fn new(clock: Option<Arc<dyn PsrClockInterface>>) -> Self {
        Self { clock }
    }

    /// `onLoginSuccess($event)`.
    ///
    /// # Errors
    ///
    /// What the token throws.
    pub fn on_login_success(&self, event: &mut LoginSuccessEvent) -> Result<(), Error> {
        let token = Arc::clone(event.get_authenticated_token());
        let Some(mut proofs) = token.get_authentication_proofs() else {
            trigger_deprecation(
                b"symfony/security-http",
                b"8.2",
                format!(
                    "Not implementing \"{}::setAuthenticationProofs()\" is deprecated, the method will be added to \"{TOKEN_INTERFACE}\" in 9.0; no authentication proof is recorded until then.",
                    token.class()
                )
                .as_bytes(),
            );

            return Ok(());
        };

        // a remember-me login is interactive, but presenting a cookie proves
        // nothing about the credentials, and the entry would outlive the
        // token when it is carried over to the next one
        let is_remember_me = (&*token as &dyn php2rs_compatibility_tools::value::PhpObject)
            .downcast_ref::<RememberMeToken>()
            .is_some();
        if event.get_authenticator().is_interactive() && !is_remember_me {
            let badge = event
                .get_passport()
                .badge::<AuthenticationMethodBadge>(authentication_method_badge::CLASS);
            let now = Value::Int(
                self.clock
                    .as_ref()
                    .map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
                        clock.now().get_timestamp()
                    }),
            );

            // a stated method is a new proof even on a token that already
            // holds some, as the second step of a 2FA flow authenticates the
            // first step's token again; an unstated one only fills the gap
            // left by an authenticator that recorded nothing
            if let Some(badge) = badge {
                let mut stated = PhpArray::new();
                for method in &badge.methods {
                    stated.insert(method.as_str(), now.clone());
                }
                stated.union(&proofs);
                proofs = stated;
                set_proofs(&token, &proofs)?;
            } else if proofs.is_empty() {
                proofs.insert(UNSPECIFIED, now);
                set_proofs(&token, &proofs)?;
            }
        }

        let Some(previous_proofs) = event
            .get_previous_token()
            .filter(|previous| previous.get_user_identifier() == token.get_user_identifier())
            .and_then(|previous| previous.get_authentication_proofs())
            .filter(|previous_proofs| !previous_proofs.is_empty())
        else {
            return Ok(());
        };

        proofs.union(&previous_proofs);
        set_proofs(&token, &proofs)
    }

    /// `getSubscribedEvents()`: a high priority, so that a listener that
    /// stops the propagation cannot leave the token without the record
    /// `IS_AUTHENTICATED_RECENTLY` is decided on.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            LoginSuccessEvent::CLASS,
            Subscription::Prioritized("onLoginSuccess", 256),
        )]
    }
}

fn set_proofs(token: &TokenRef, proofs: &PhpArray) -> Result<(), Error> {
    token
        .set_authentication_proofs(proofs.clone())
        .unwrap_or(Ok(()))
}

impl Callable for AuthenticationProofsListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "onLoginSuccess" => self
                .on_login_success(event_as(event, CLASS, method, LoginSuccessEvent::CLASS)?)
                .map_err(thrown),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for AuthenticationProofsListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
