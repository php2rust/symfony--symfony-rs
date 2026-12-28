//! Port of Symfony\Component\Security\Http\EventListener\CheckRememberMeConditionsListener.php:
//! enables the passport's `RememberMeBadge` when remember-me is always on
//! or the request asks for it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/CheckRememberMeConditionsListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_BOOL, filter_var};
use psr_log::{ContextValue, LoggerInterface};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_http_kernel::exception::Throwable as KernelThrowable;

use super::listener_call::event_as;
use crate::authenticator::passport::badge::{RememberMeBadge, remember_me_badge};
use crate::event::LoginSuccessEvent;
use crate::parameter_bag_utils;

/// `CheckRememberMeConditionsListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\CheckRememberMeConditionsListener";

/// `class CheckRememberMeConditionsListener implements
/// EventSubscriberInterface`.
pub struct CheckRememberMeConditionsListener {
    always_remember_me: bool,
    remember_me_parameter: String,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl CheckRememberMeConditionsListener {
    /// `new CheckRememberMeConditionsListener($options, $logger)`: the
    /// `always_remember_me` (`false`) and `remember_me_parameter`
    /// (`_remember_me`) options.
    pub fn new(
        always_remember_me: bool,
        remember_me_parameter: Option<&str>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            always_remember_me,
            remember_me_parameter: remember_me_parameter.unwrap_or("_remember_me").to_owned(),
            logger,
        }
    }

    /// `onSuccessfulLogin($event)`.
    ///
    /// # Errors
    ///
    /// What reading the request parameter throws.
    pub fn on_successful_login(
        &self,
        event: &mut LoginSuccessEvent,
    ) -> Result<(), KernelThrowable> {
        let request = event.get_request().clone();
        let passport = event.get_passport();
        let Some(badge) = passport.badge::<RememberMeBadge>(remember_me_badge::CLASS) else {
            return Ok(());
        };

        if !self.always_remember_me {
            let parameter = request.with_mut(|r| {
                parameter_bag_utils::get_request_parameter_value(
                    r,
                    &self.remember_me_parameter,
                    &badge.parameters,
                )
            })?;
            if !matches!(
                filter_var(&parameter, FILTER_VALIDATE_BOOL, &Value::Null),
                Ok(Value::Bool(true))
            ) {
                if let Some(logger) = &self.logger {
                    logger.debug(
                        "Remember me disabled; request does not contain remember me parameter (\"{parameter}\").",
                        vec![(
                            "parameter".to_owned(),
                            ContextValue::String(self.remember_me_parameter.clone()),
                        )],
                    );
                }

                return Ok(());
            }
        }

        badge.enable();
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            LoginSuccessEvent::CLASS,
            Subscription::Prioritized("onSuccessfulLogin", -32),
        )]
    }
}

impl Callable for CheckRememberMeConditionsListener {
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
            "onSuccessfulLogin" => self
                .on_successful_login(event_as(event, CLASS, method, LoginSuccessEvent::CLASS)?)
                .map_err(|e| Box::new(e) as Throwable),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for CheckRememberMeConditionsListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
