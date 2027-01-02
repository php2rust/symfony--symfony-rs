//! Port of Symfony\Component\Security\Http\Authenticator\Debug\TraceableAuthenticator.php:
//! an authenticator that keeps what it did, for the profiler.
//!
//! `getInfo()` gives a [`TraceableAuthenticatorInfo`]; its `stub` is the
//! class name (no var-dumper `ClassStub`). `__call()` has no equivalent:
//! [`TraceableAuthenticator::get_authenticator`] gives the authenticator.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Debug/TraceableAuthenticator.php

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;

use super::unsupported_reasons::UnsupportedReasons;
use crate::authentication::authenticator_manager::AuthenticatorInterface;
use crate::authenticator::passport::Passport;
use crate::entry_point::{AuthenticationEntryPointInterface, NotAnEntryPointException};
use crate::security_request_attributes::SecurityRequestAttributes;

/// `TraceableAuthenticator::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Debug\\TraceableAuthenticator";

/// What `getInfo()` returns.
#[derive(Debug, Clone)]
pub struct TraceableAuthenticatorInfo {
    /// `supports`.
    pub supports: Option<bool>,
    /// `passport`.
    pub passport: Option<Passport>,
    /// `duration`, in seconds.
    pub duration: Option<f64>,
    /// `stub`: the authenticator's class.
    pub stub: String,
    /// `authenticated`.
    pub authenticated: Option<bool>,
    /// `badges`: each badge's class and whether it is resolved.
    pub badges: Vec<(String, bool)>,
    /// `exception`.
    pub exception: Option<Error>,
    /// `unsupportedReasons`: why the authenticator did not support the
    /// request.
    pub unsupported_reasons: Vec<String>,
}

#[derive(Default)]
struct State {
    supports: Option<bool>,
    passport: Option<Passport>,
    duration: Option<f64>,
    authenticated: Option<bool>,
    exception: Option<Error>,
    unsupported_reasons: Vec<String>,
}

/// `final class TraceableAuthenticator`.
pub struct TraceableAuthenticator {
    authenticator: Arc<dyn AuthenticatorInterface>,
    state: Mutex<State>,
}

impl TraceableAuthenticator {
    /// `new TraceableAuthenticator($authenticator)`.
    pub fn new(authenticator: Arc<dyn AuthenticatorInterface>) -> Self {
        Self {
            authenticator,
            state: Mutex::new(State {
                supports: Some(false),
                ..State::default()
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getInfo()`.
    pub fn get_info(&self) -> TraceableAuthenticatorInfo {
        let state = self.lock();
        let badges = state.passport.as_ref().map_or_else(Vec::new, |passport| {
            passport
                .get_badges()
                .iter()
                .map(|(_, badge)| (badge.class().to_owned(), badge.is_resolved()))
                .collect()
        });
        TraceableAuthenticatorInfo {
            supports: state.supports,
            passport: state.passport.clone(),
            duration: state.duration,
            stub: self.authenticator.class().to_owned(),
            authenticated: state.authenticated,
            badges,
            exception: state.exception.clone(),
            unsupported_reasons: state.unsupported_reasons.clone(),
        }
    }

    /// `getAuthenticator()`.
    pub fn get_authenticator(&self) -> &Arc<dyn AuthenticatorInterface> {
        &self.authenticator
    }
}

impl AuthenticatorInterface for TraceableAuthenticator {
    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        {
            let mut state = self.lock();
            state.passport = None;
            state.duration = None;
            state.authenticated = None;
            state.exception = None;
        }

        let reasons = Arc::new(UnsupportedReasons::default());
        request.with_mut(|r| {
            r.attributes_mut().set(
                SecurityRequestAttributes::UNSUPPORTED_REASONS,
                reasons.value(),
            );
        });
        let supports = self.authenticator.supports(request);
        request.with_mut(|r| {
            r.attributes_mut()
                .remove(SecurityRequestAttributes::UNSUPPORTED_REASONS);
        });
        let mut state = self.lock();
        state.unsupported_reasons = reasons.all();
        let supports = supports?;
        state.supports = supports;
        Ok(supports)
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let start = Instant::now();
        let passport = self.authenticator.authenticate(request);
        let mut state = self.lock();
        state.duration = Some(start.elapsed().as_secs_f64());
        let passport = passport?;
        state.passport = Some(passport.clone());
        Ok(passport)
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        self.authenticator.create_token(passport, firewall_name)
    }

    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
        firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.lock().authenticated = Some(true);
        self.authenticator
            .on_authentication_success(request, token, firewall_name)
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        {
            let mut state = self.lock();
            state.authenticated = Some(false);
            state.exception = Some(match &exception.previous {
                Some(previous) if previous.is_authentication_exception() => (**previous).clone(),
                _ => exception.clone(),
            });
        }
        self.authenticator
            .on_authentication_failure(request, exception)
    }

    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        Some(self)
    }

    fn is_interactive(&self) -> bool {
        self.authenticator.is_interactive()
    }

    fn decorated(&self) -> Option<&Arc<dyn AuthenticatorInterface>> {
        Some(&self.authenticator)
    }

    fn traceable(self: Arc<Self>) -> Option<Arc<Self>> {
        Some(self)
    }
}

impl AuthenticationEntryPointInterface for TraceableAuthenticator {
    fn start(
        &self,
        request: &RequestHandle,
        auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable> {
        match self.authenticator.as_entry_point() {
            Some(entry_point) => entry_point.start(request, auth_exception),
            None => Err(Arc::new(NotAnEntryPointException::default())),
        }
    }
}
