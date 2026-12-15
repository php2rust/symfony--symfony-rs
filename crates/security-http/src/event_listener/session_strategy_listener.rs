//! Port of Symfony\Component\Security\Http\EventListener\SessionStrategyListener.php:
//! after a login, applies the session authentication strategy, unless the
//! same user logged in again with the same kind of token.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/SessionStrategyListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};

use super::listener_call::event_as;
use crate::event::LoginSuccessEvent;
use crate::session::SessionAuthenticationStrategyInterface;

/// `SessionStrategyListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\SessionStrategyListener";

/// `class SessionStrategyListener implements EventSubscriberInterface`.
pub struct SessionStrategyListener {
    session_authentication_strategy: Arc<dyn SessionAuthenticationStrategyInterface>,
}

impl SessionStrategyListener {
    /// `new SessionStrategyListener($sessionAuthenticationStrategy)`.
    pub fn new(
        session_authentication_strategy: Arc<dyn SessionAuthenticationStrategyInterface>,
    ) -> Self {
        Self {
            session_authentication_strategy,
        }
    }

    /// `onSuccessfulLogin($event)`.
    ///
    /// # Errors
    ///
    /// What the request's session or the strategy throws.
    pub fn on_successful_login(
        &self,
        event: &LoginSuccessEvent,
    ) -> Result<(), symfony_http_kernel::exception::Throwable> {
        let request = event.get_request();
        let token = event.get_authenticated_token();

        if !request
            .with_mut(symfony_http_foundation::request::Request::has_previous_session)
            .map_err(|e| Arc::new(e) as symfony_http_kernel::exception::Throwable)?
        {
            return Ok(());
        }

        if let Some(previous_token) = event.get_previous_token() {
            let user = token.get_user_identifier();
            let previous_user = previous_token.get_user_identifier();

            if !user.is_empty() && user == previous_user && token.class() == previous_token.class()
            {
                return Ok(());
            }
        }

        self.session_authentication_strategy
            .on_authentication(request, token)
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            LoginSuccessEvent::CLASS,
            Subscription::Method("onSuccessfulLogin"),
        )]
    }
}

impl Callable for SessionStrategyListener {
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

impl EventSubscriber for SessionStrategyListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
