//! Port of Symfony\Component\Security\Http\EventListener\LoginThrottlingListener.php:
//! throttles the login attempts with a request rate limiter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/LoginThrottlingListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_http_foundation::rate_limiter::RequestRateLimiterInterface;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_rate_limiter::{RateLimit, RateLimitExceededEvent};
use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use super::listener_call::{event_as, thrown};
use crate::authenticator::passport::badge::{UserBadge, user_badge};
use crate::event::{CheckPassportEvent, LoginFailureEvent, LoginSuccessEvent};
use crate::security_request_attributes::SecurityRequestAttributes;

/// `LoginThrottlingListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\LoginThrottlingListener";

/// `UNTOUCHED_LIMITER_ATTRIBUTE`.
const UNTOUCHED_LIMITER_ATTRIBUTE: &str = "_security_login_throttling_untouched";
/// `CONSUMED_ATTRIBUTE`.
const CONSUMED_ATTRIBUTE: &str = "_security_login_throttling_consumed";

/// `final class LoginThrottlingListener implements
/// EventSubscriberInterface`.
pub struct LoginThrottlingListener {
    request_stack: RequestStack,
    limiter: Arc<dyn RequestRateLimiterInterface>,
    stateless: bool,
    limiter_name: Option<String>,
}

/// `new TooManyLoginAttemptsAuthenticationException($this->getThreshold($limit))`.
///
/// `getRetryAfter()` is rounded up to the second and `time()` is rounded down,
/// so one second of the difference is only rounding.
fn too_many_login_attempts(limit: &RateLimit) -> Throwable {
    let seconds = limit.get_retry_after().get_timestamp()
        - php2rs_compatibility_tools::value::clock::time()
        - 1;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "(int) ceil() of minutes"
    )]
    let minutes = (seconds as f64 / 60.0).ceil() as i64;

    thrown(Error::new(Class::TooManyLoginAttempts(Some(minutes)), ""))
}

impl LoginThrottlingListener {
    /// `new LoginThrottlingListener($requestStack, $limiter, $stateless,
    /// $limiterName)`: whether the firewall is stateless (PHP's default),
    /// and the limiter's name for the `RateLimitExceededEvent`. On stateless
    /// firewalls, a successful login in an untouched window doesn't write to
    /// the storage of the limiter.
    pub fn new(
        request_stack: RequestStack,
        limiter: Arc<dyn RequestRateLimiterInterface>,
        stateless: bool,
        limiter_name: Option<String>,
    ) -> Self {
        Self {
            request_stack,
            limiter,
            stateless,
            limiter_name,
        }
    }

    /// `checkPassport($event, $eventName, $dispatcher)`: the dispatcher gets
    /// a `RateLimitExceededEvent` over the limit.
    ///
    /// # Errors
    ///
    /// `TooManyLoginAttemptsAuthenticationException` over the limit, and
    /// what the limiter or the user badge throws.
    pub fn check_passport(
        &self,
        event: &mut CheckPassportEvent,
        dispatcher: Option<&dyn EventDispatcherInterface>,
    ) -> Result<(), Throwable> {
        let passport = event.get_passport();
        let Some(badge) = passport.badge::<UserBadge>(user_badge::CLASS) else {
            return Ok(());
        };
        let identifier = badge.get_user_identifier().map_err(thrown)?;

        let Some(request) = self.request_stack.get_main_request() else {
            return Err(Box::new(PhpException::new(
                PhpClass::Error,
                "Call to a member function attributes() on null",
            )));
        };

        let exceeded = request.with_mut(|request: &mut Request| -> Result<_, Throwable> {
            request.attributes_mut().set(
                SecurityRequestAttributes::LAST_USERNAME,
                Value::from(identifier.as_str()),
            );

            let limiter = self.limiter.as_peekable().filter(|_| self.stateless);
            let untouched = if let Some(limiter) = limiter {
                let limit = limiter.peek(request)?;
                // Checking isAccepted here is not enough as peek consumes 0
                // token, it will be accepted even if there are 0 tokens
                // remaining to be consumed. We check both anyway for safety
                // in case third party implementations behave unexpectedly.
                if !limit.is_accepted() || limit.get_remaining_tokens() == 0 {
                    return Ok(Some(limit));
                }

                limit.get_remaining_tokens() == limit.get_limit()
            } else {
                false
            };

            // Remember an untouched window, a successful login then has
            // nothing to reset.
            request
                .attributes_mut()
                .set(UNTOUCHED_LIMITER_ATTRIBUTE, Value::Bool(untouched));
            request
                .attributes_mut()
                .set(CONSUMED_ATTRIBUTE, Value::Bool(!untouched));

            if untouched {
                return Ok(None);
            }

            // consume before checking the credentials, so that concurrent
            // attempts are counted too
            let limit = self.limiter.consume(request)?;

            Ok((!limit.is_accepted()).then_some(limit))
        })?;

        match exceeded {
            Some(limit) => self.throw_too_many_login_attempts(&limit, dispatcher),
            None => Ok(()),
        }
    }

    /// `throwTooManyLoginAttempts($limit, $dispatcher)`.
    fn throw_too_many_login_attempts(
        &self,
        limit: &RateLimit,
        dispatcher: Option<&dyn EventDispatcherInterface>,
    ) -> Result<(), Throwable> {
        if let Some(dispatcher) = dispatcher {
            // peek() accepts a hit that finds no token left, but the event
            // reports a rejection
            let rejected_limit = if limit.is_accepted() {
                RateLimit::new(0, limit.get_retry_after().clone(), false, limit.get_limit())
                    .with_reset_at(limit.get_reset_at().cloned())
            } else {
                limit.clone()
            };
            dispatcher.dispatch(
                &mut RateLimitExceededEvent::new(rejected_limit, self.limiter_name.clone(), None),
                None,
            )?;
        }

        Err(too_many_login_attempts(limit))
    }

    /// `onSuccessfulLogin($event)`.
    ///
    /// # Errors
    ///
    /// What the limiter throws.
    pub fn on_successful_login(&self, event: &mut LoginSuccessEvent) -> Result<(), Throwable> {
        event.get_request().with_mut(|request: &mut Request| {
            if request
                .attributes()
                .get(UNTOUCHED_LIMITER_ATTRIBUTE, Value::Bool(false))
                .is_truthy()
            {
                return Ok(());
            }

            self.limiter.reset(request)
        })
    }

    /// `onFailedLogin($event)`.
    ///
    /// # Errors
    ///
    /// What the limiter throws.
    pub fn on_failed_login(&self, event: &mut LoginFailureEvent) -> Result<(), Throwable> {
        event.get_request().with_mut(|request: &mut Request| {
            if self.limiter.as_peekable().is_some()
                && !request
                    .attributes()
                    .get(CONSUMED_ATTRIBUTE, Value::Bool(false))
                    .is_truthy()
            {
                self.limiter.consume(request)?;
            }

            Ok(())
        })
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                CheckPassportEvent::CLASS,
                Subscription::Prioritized("checkPassport", 2080),
            ),
            (
                LoginFailureEvent::CLASS,
                Subscription::Method("onFailedLogin"),
            ),
            (
                LoginSuccessEvent::CLASS,
                Subscription::Method("onSuccessfulLogin"),
            ),
        ]
    }
}

impl Callable for LoginThrottlingListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "checkPassport" => {
                let event = event_as(event, CLASS, method, CheckPassportEvent::CLASS)?;
                self.check_passport(event, Some(dispatcher))
            }
            "onFailedLogin" => {
                self.on_failed_login(event_as(event, CLASS, method, LoginFailureEvent::CLASS)?)
            }
            "onSuccessfulLogin" => {
                self.on_successful_login(event_as(event, CLASS, method, LoginSuccessEvent::CLASS)?)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for LoginThrottlingListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
