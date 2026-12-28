//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\RateLimitValueResolver.php:
//! gives the controller the most restrictive rate limit that its
//! `#[RateLimit]` attributes applied.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/RateLimitValueResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_rate_limiter::service_object::{RATE_LIMIT, RateLimitObject};

use crate::applied_rate_limit::AppliedRateLimit;
use crate::argument_resolver::ValueResolverInterface;
use crate::controller_metadata::ArgumentMetadata;
use crate::event::ControllerArgumentsEvent;
use crate::exception::Throwable;
use crate::lock_value_resolver::{
    call, cannot_resolve, pending, replace_pending, subscribed_events,
};
use crate::rate_limit_attribute_listener::RATE_LIMIT_ATTRIBUTE;
use crate::weak_map::WeakMap;

/// `RateLimitValueResolver`. Clones share their state.
#[derive(Clone, Default)]
pub struct RateLimitValueResolver {
    rate_limit_arguments: Arc<WeakMap<Request, Vec<Value>>>,
}

impl std::fmt::Debug for RateLimitValueResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RateLimitValueResolver")
            .finish_non_exhaustive()
    }
}

impl RateLimitValueResolver {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RateLimitValueResolver";

    /// `new RateLimitValueResolver()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `onKernelControllerArguments($event)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` when no rate limit applies to the request, for an
    /// argument that has no default value and is not nullable.
    pub fn on_kernel_controller_arguments(
        &self,
        event: &ControllerArgumentsEvent,
    ) -> Result<(), Throwable> {
        replace_pending(&self.rate_limit_arguments, event, get_rate_limit)
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        subscribed_events()
    }
}

/// `getRateLimit($request, $argument)`.
fn get_rate_limit(
    request: &RequestHandle,
    argument: &ArgumentMetadata,
) -> Result<Value, Throwable> {
    let applied = request.with(|r| r.attributes().get(RATE_LIMIT_ATTRIBUTE, Value::Null));
    let mut selected: Option<AppliedRateLimit> = None;
    for candidate in AppliedRateLimit::list_of(&applied) {
        if selected
            .as_ref()
            .is_none_or(|selected| candidate.get_remaining_calls() < selected.get_remaining_calls())
        {
            selected = Some(candidate);
        }
    }
    match selected {
        Some(selected) => Ok(RateLimitObject::value(selected.rate_limit)),
        None if argument.has_default_value() => argument.get_default_value(),
        None if argument.is_nullable() => Ok(Value::Null),
        None => Err(cannot_resolve(
            argument,
            "no \"#[RateLimit]\" attribute applies to the request, either because the controller has none or because their \"$methods\" or \"$if\" options exclude the request. Make the argument nullable if this is expected.",
        )),
    }
}

impl ValueResolverInterface for RateLimitValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        if argument.get_type() != Some(RATE_LIMIT) || argument.is_variadic() {
            return Ok(Vec::new());
        }
        Ok(pending(&self.rate_limit_arguments, request, argument))
    }
}

impl Callable for RateLimitValueResolver {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        call(Self::CLASS, method, event, |event| {
            self.on_kernel_controller_arguments(event)
        })
    }
}

impl EventSubscriber for RateLimitValueResolver {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
