//! Port of Symfony\Component\Security\Http\Firewall\ContextListener.php:
//! manages the security token between requests: reads it from the session
//! on the request, refreshes its user through the user providers, and
//! writes it back on the response.
//!
//! The session holds the token as PHP's `serialize()` writes it;
//! `unserialize()` accepts the classes of [`symfony_security_core::php`]
//! and those added with [`ContextListener::with_classes`]. A class it does
//! not know fails like upstream's `handleUnserializeCallback()`: the
//! failure is logged and the token is `null`. User objects are not lazy
//! here, so nothing initializes them before serializing.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/ContextListener.php

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::serialize::{Classes, serialize};
use php2rs_compatibility_tools::value::{Key, PhpObject, Value};
use psr_log::{ContextValue, LoggerInterface, context};
use symfony_event_dispatcher::{Callable, EventDispatcherInterface, EventObject, UndefinedMethod};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::event::{RequestEvent, ResponseEvent};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_security_core::Error;
use symfony_security_core::authentication::authentication_trust_resolver::{
    AuthenticationTrustResolver, AuthenticationTrustResolverInterface,
};
use symfony_security_core::authentication::token::abstract_token::ABSTRACT_TOKEN;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::token_interface::is_instance_of;
use symfony_security_core::authentication::token::{SwitchUserToken, TokenRef};
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_interface::LegacyPasswordAuthenticatedUserInterface;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::refresh_user_result::RefreshUserResult;
use crate::authenticator::token::post_authentication_token;
use crate::event::{CheckRefreshedUserEvent, TokenDeauthenticatedEvent};
use crate::firewall::firewall_listener_interface::FirewallListenerInterface;

/// `ContextListener::class`.
pub const CONTEXT_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\ContextListener";

/// The request attribute that names the session key of the firewall that
/// ran.
const FIREWALL_RUN: &str = "_security_firewall_run";

/// The `$sessionTrackerEnabler` callable.
pub type SessionTrackerEnabler = Arc<dyn Fn() + Send + Sync>;

/// What gives the user providers of an `iterable` (the container's
/// iterator), at each use.
pub type UserProviderFactory =
    dyn Fn() -> Result<Vec<Arc<dyn UserProviderInterface>>, Throwable> + Send + Sync;

/// The `$userProviders` of a [`ContextListener`]: an array, or an
/// iterator iterated at each use (as PHP's `foreach` does).
pub enum UserProviders {
    /// An array.
    List(Vec<Arc<dyn UserProviderInterface>>),
    /// An iterator.
    Iterable(Arc<UserProviderFactory>),
}

impl From<Vec<Arc<dyn UserProviderInterface>>> for UserProviders {
    fn from(providers: Vec<Arc<dyn UserProviderInterface>>) -> Self {
        Self::List(providers)
    }
}

impl UserProviders {
    /// The providers, iterated now.
    fn all(&self) -> Result<Vec<Arc<dyn UserProviderInterface>>, Throwable> {
        match self {
            Self::List(providers) => Ok(providers.clone()),
            Self::Iterable(factory) => factory(),
        }
    }
}

/// `ContextListener`.
pub struct ContextListener {
    token_storage: Arc<dyn TokenStorageInterface>,
    user_providers: UserProviders,
    session_key: String,
    logger: Option<Arc<dyn LoggerInterface>>,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    trust_resolver: Arc<dyn AuthenticationTrustResolverInterface>,
    session_tracker_enabler: Option<SessionTrackerEnabler>,
    classes: Classes,
    /// `$tokenFromSession` and `$tokenSessionId`: the token that
    /// `authenticate()` read and the id of its session.
    token_from_session: Mutex<Option<(TokenRef, String)>>,
}

impl ContextListener {
    /// `new ContextListener($tokenStorage, $userProviders, $contextKey,
    /// $logger, $dispatcher, $trustResolver, $sessionTrackerEnabler)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an empty context key.
    pub fn new(
        token_storage: Arc<dyn TokenStorageInterface>,
        user_providers: impl Into<UserProviders>,
        context_key: &str,
        logger: Option<Arc<dyn LoggerInterface>>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        trust_resolver: Option<Arc<dyn AuthenticationTrustResolverInterface>>,
        session_tracker_enabler: Option<SessionTrackerEnabler>,
    ) -> Result<Arc<Self>, Throwable> {
        if context_key.is_empty() {
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                "$contextKey must not be empty.",
            )
            .throwable());
        }
        // A new process reads sessions before it makes its first token.
        post_authentication_token::register();

        Ok(Arc::new(Self {
            token_storage,
            user_providers: user_providers.into(),
            session_key: format!("_security_{context_key}"),
            logger,
            dispatcher,
            trust_resolver: trust_resolver
                .unwrap_or_else(|| Arc::new(AuthenticationTrustResolver::default())),
            session_tracker_enabler,
            classes: Classes::default(),
            token_from_session: Mutex::new(None),
        }))
    }

    /// The listener with more classes `unserialize()` may create (a
    /// token class of a bundle, a user class of the application).
    #[must_use]
    pub fn with_classes(self: Arc<Self>, add: impl FnOnce(&mut Classes)) -> Arc<Self> {
        let Ok(mut listener) = Arc::try_unwrap(self) else {
            unreachable!("with_classes() is called on a listener nothing else holds");
        };
        add(&mut listener.classes);
        Arc::new(listener)
    }

    /// `onKernelResponse($event)`: writes the security token into the
    /// session. The application registers it on the `kernel.response`
    /// event (`SecurityBundle` does).
    ///
    /// # Errors
    ///
    /// The session's errors.
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), Throwable> {
        if !event.is_main_request() {
            return Ok(());
        }

        let request = event.get_request();
        let firewall_run = request.with(|r| r.attributes().get(FIREWALL_RUN, Value::Null));
        if !request.with(|r| r.has_session(false))
            || !firewall_run.identical(&Value::from(self.session_key.as_str()))
        {
            return Ok(());
        }

        let session = session_of(request)?;
        let session_id = session.get_id();
        let usage = UsageIndex::suspend(&*session);
        let token = self
            .token_storage
            .get_token()
            .map_err(|e| Arc::new(e) as Throwable)?;
        let token_from_session = self.lock_token_from_session().take();

        let stored = (|| {
            if !self.trust_resolver.is_authenticated(token.as_ref()) {
                if request.with_mut(Request::has_previous_session)? {
                    session.remove(&self.session_key)?;
                }
            } else if let (Some(token), Some((read, read_from))) = (&token, &token_from_session)
                && Arc::ptr_eq(token, read)
                && !session.has(&self.session_key)?
                && session.get_id() != *read_from
            {
                if let Some(logger) = &self.logger {
                    logger.debug(
                        "Did not store the security token in the session because the session it was read from has been destroyed.",
                        context([("key", self.session_key.as_str())]),
                    );
                }
            } else {
                let token_value = token.as_ref().map_or(Value::Null, token_value);
                session.set(&self.session_key, Value::String(serialize(&token_value)))?;

                if let Some(logger) = &self.logger {
                    logger.debug(
                        "Stored the security token in the session.",
                        context([("key", self.session_key.as_str())]),
                    );
                }
            }
            Ok(())
        })();

        let restore = self.session_tracker_enabler.is_some() && session.get_id() == session_id;
        usage.resume(restore);

        stored.map_err(|e: symfony_http_foundation::exception::Error| Arc::new(e) as Throwable)
    }

    fn lock_token_from_session(&self) -> MutexGuard<'_, Option<(TokenRef, String)>> {
        self.token_from_session
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Refreshes the user by reloading it from the user provider.
    #[expect(clippy::too_many_lines, reason = "one function per PHP method")]
    fn refresh_user(&self, token: &TokenRef) -> Result<RefreshUserResult, Throwable> {
        if let Some(switch) = (&**token as &dyn PhpObject).downcast_ref::<SwitchUserToken>() {
            let original = switch.get_original_token();
            if original.get_user().is_some() {
                let original_result = self.refresh_user(original)?;
                if original_result.token.is_none() {
                    return Ok(original_result);
                }
            }
        }

        let Some(user) = token.get_user() else {
            return Ok(RefreshUserResult::refreshed(Arc::clone(token)));
        };

        let mut user_changed_by = Vec::new();
        let mut user_not_found_by = Vec::new();
        let mut user_changed_because: Option<Error> = None;
        let user_class = user.class().to_owned();

        for provider in &self.user_providers.all()? {
            if !provider.supports_class(&user_class) {
                continue;
            }

            match provider.refresh_user(&user) {
                Ok(refreshed_user) => {
                    // tokens can be deauthenticated if the user has been changed.
                    let mut user_changed = is_instance_of(&**token, ABSTRACT_TOKEN)
                        && has_user_changed(token, &user, &refreshed_user);

                    if let Some(dispatcher) = &self.dispatcher {
                        let mut event = CheckRefreshedUserEvent::new(
                            Arc::clone(token),
                            Arc::clone(&user),
                            Arc::clone(&refreshed_user),
                            user_changed,
                        );
                        dispatcher
                            .dispatch(&mut event, None)
                            .map_err(symfony_http_kernel::exception::from_box)?;
                        user_changed = event.is_user_changed();
                        if user_changed_because.is_none() {
                            user_changed_because = event.get_exception().cloned();
                        }
                    }

                    if user_changed {
                        user_changed_by.push(provider_class(provider));

                        if let Some(logger) = &self.logger {
                            logger.debug(
                                "Cannot refresh token because user has changed.",
                                context([
                                    ("username", refreshed_user.get_user_identifier()),
                                    ("provider", provider_class(provider)),
                                ]),
                            );
                        }

                        continue;
                    }

                    token
                        .set_user(Arc::clone(&refreshed_user))
                        .map_err(|e| Arc::new(e) as Throwable)?;

                    if let Some(logger) = &self.logger {
                        let mut log_context = context([
                            ("provider", provider_class(provider)),
                            ("username", refreshed_user.get_user_identifier()),
                        ]);
                        if let Some(switch) =
                            (&**token as &dyn PhpObject).downcast_ref::<SwitchUserToken>()
                        {
                            log_context.push((
                                "impersonator_username".to_owned(),
                                ContextValue::from(
                                    switch.get_original_token().get_user_identifier(),
                                ),
                            ));
                        }
                        logger.debug("User was reloaded from a user provider.", log_context);
                    }

                    return Ok(RefreshUserResult::refreshed(Arc::clone(token)));
                }
                // let's try the next user provider
                Err(e) if e.is_a("UnsupportedUserException") => {}
                Err(e) if e.is_a("UserNotFoundException") => {
                    if let Some(logger) = &self.logger {
                        logger.info(
                            "Username could not be found in the selected user provider.",
                            context([
                                ("username", e.user_identifier().unwrap_or_default()),
                                ("provider", provider_class(provider)),
                            ]),
                        );
                    }

                    user_not_found_by.push(provider_class(provider));
                }
                Err(e) => return Err(Arc::new(e)),
            }
        }

        if !user_changed_by.is_empty() {
            let reason = match &user_changed_because {
                None => "the user has changed".to_owned(),
                Some(e) if e.message.is_empty() || e.message == "0" => e.message_key(),
                Some(e) => e.message.clone(),
            };

            return Ok(RefreshUserResult::deauthenticated(
                reason,
                user_changed_by,
                user_changed_because,
            ));
        }

        if !user_not_found_by.is_empty() {
            return Ok(RefreshUserResult::deauthenticated(
                "the user could not be found by any user provider".to_owned(),
                user_not_found_by,
                None,
            ));
        }

        Err(PhpException::new(
            PhpClass::RuntimeException,
            format!(
                "There is no user provider for user \"{user_class}\". Shouldn't the \"supportsClass()\" method of your user provider return true for this classname?"
            ),
        )
        .throwable())
    }

    /// The session's token (`$session->get($this->sessionKey)`), with the
    /// session's usage index kept as the session tracker wants it.
    fn read_session_token(
        &self,
        request: &RequestHandle,
        session: &dyn SessionInterface,
    ) -> Result<Value, Throwable> {
        let usage = UsageIndex::suspend(session);
        let session_id = request.with(|r| {
            r.cookies()
                .all()
                .get(&Key::from(session.get_name().as_str()))
                .cloned()
                .unwrap_or(Value::Null)
        });
        let read = session.get(&self.session_key, Value::Null);

        // sessionId = true is used in the tests
        let restore = self.session_tracker_enabler.is_some()
            && (session_id.identical(&Value::Bool(true))
                || session_id.identical(&Value::from(session.get_id().as_str())));
        usage.resume(restore);
        read.map_err(boxed)
    }

    /// The unserialized token with its user refreshed; `None` for
    /// something else or a deauthenticated token.
    fn verified_token(
        &self,
        token: &Value,
        request: &RequestHandle,
    ) -> Result<Option<TokenRef>, Throwable> {
        let token = if let Some(token) = symfony_security_core::php::unserialized_token(token) {
            if token.get_user().is_none() {
                return Err(PhpException::new(
                    PhpClass::UnexpectedValueException,
                    format!(
                        "Cannot authenticate a \"{}\" token because it doesn't store a user.",
                        token.class()
                    ),
                )
                .throwable());
            }

            let refreshed = self.refresh_user(&token)?;

            if refreshed.token.is_none() {
                if let Some(logger) = &self.logger {
                    logger.debug(
                        "Token was deauthenticated after trying to refresh it.",
                        Vec::new(),
                    );
                }

                if let Some(dispatcher) = &self.dispatcher {
                    let mut deauthenticated =
                        TokenDeauthenticatedEvent::new(token, request.clone()).with_reason(
                            refreshed.deauthentication_reason,
                            refreshed.provider_classes,
                            refreshed.exception,
                        );
                    dispatcher
                        .dispatch(&mut deauthenticated, None)
                        .map_err(symfony_http_kernel::exception::from_box)?;
                }
            }
            refreshed.token
        } else {
            if !matches!(token, Value::Null)
                && let Some(logger) = &self.logger
            {
                logger.warning(
                    "Expected a security token from the session, got something else.",
                    context([
                        ("key", self.session_key.clone()),
                        ("received", token.debug_type()),
                    ]),
                );
            }
            None
        };

        Ok(token)
    }

    /// `safelyUnserialize($serializedToken)`: `None` (logged) when a
    /// class is unknown.
    fn safely_unserialize(&self, serialized_token: &Value) -> Value {
        let Value::String(data) = serialized_token else {
            return serialized_token.clone();
        };
        match symfony_security_core::php::unserialize_session(data.as_bytes(), &self.classes) {
            Ok(Some(token)) => token,
            Ok(None) => Value::Bool(false),
            Err(e) => {
                if let Some(logger) = &self.logger {
                    logger.warning(
                        "Failed to unserialize the security token from the session.",
                        vec![
                            (
                                "key".to_owned(),
                                ContextValue::from(self.session_key.clone()),
                            ),
                            ("exception".to_owned(), ContextValue::Exception(Arc::new(e))),
                        ],
                    );
                }
                Value::Null
            }
        }
    }
}

impl FirewallListenerInterface for ContextListener {
    fn class(&self) -> &'static str {
        CONTEXT_LISTENER
    }

    fn supports(&self, _request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(None) // always run authenticate() lazily with lazy firewalls
    }

    /// Reads the Security Token from the session.
    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        let request = event.get_request().clone();
        let session = if request
            .with_mut(Request::has_previous_session)
            .map_err(boxed)?
        {
            Some(session_of(&request)?)
        } else {
            None
        };
        *self.lock_token_from_session() = None;

        request.with_mut(|r| {
            r.attributes_mut()
                .set(FIREWALL_RUN, Value::from(self.session_key.as_str()));
        });

        let token = match &session {
            Some(session) => self.read_session_token(&request, &**session)?,
            None => Value::Null,
        };

        if session.is_none() || matches!(token, Value::Null) {
            if let Some(enable) = &self.session_tracker_enabler {
                enable();
            }

            self.token_storage
                .set_token(None)
                .map_err(|e| Arc::new(e) as Throwable)?;

            return Ok(());
        }

        let token = self.safely_unserialize(&token);

        if let Some(logger) = &self.logger {
            logger.debug(
                "Read existing security token from the session.",
                vec![
                    (
                        "key".to_owned(),
                        ContextValue::from(self.session_key.clone()),
                    ),
                    (
                        "token_class".to_owned(),
                        match &token {
                            Value::Object(object) => ContextValue::from(object.class().to_owned()),
                            _ => ContextValue::Value(Value::Null),
                        },
                    ),
                ],
            );
        }

        let token = self.verified_token(&token, &request)?;

        if let Some(enable) = &self.session_tracker_enabler {
            enable();
        }

        *self.lock_token_from_session() = token
            .clone()
            .zip(session.as_ref())
            .map(|(token, session)| (token, session.get_id()));

        self.token_storage
            .set_token(token)
            .map_err(|e| Arc::new(e) as Throwable)?;

        Ok(())
    }
}

impl Callable for ContextListener {
    fn class(&self) -> &'static str {
        CONTEXT_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onKernelResponse" => {
                let Some(event) = event.downcast_ref::<ResponseEvent>() else {
                    return Err(Box::new(
                        PhpException::new(
                            PhpClass::TypeError,
                            format!(
                                "{CONTEXT_LISTENER}::onKernelResponse(): Argument #1 ($event) must be of type {}",
                                ResponseEvent::CLASS
                            ),
                        )
                        .throwable(),
                    ));
                };
                self.on_kernel_response(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            other => Err(UndefinedMethod::error(CONTEXT_LISTENER, other)),
        }
    }
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

fn session_of(request: &RequestHandle) -> Result<Arc<dyn SessionInterface>, Throwable> {
    request.with_mut(Request::get_session).map_err(boxed)
}

fn token_value(token: &TokenRef) -> Value {
    symfony_security_core::authentication::token::token_interface::token_value(token)
}

fn provider_class(provider: &Arc<dyn UserProviderInterface>) -> String {
    provider.class().to_owned()
}

/// A session's usage index, set aside while the listener reads or writes
/// the token (`$usageIndexReference = \PHP_INT_MIN`), then given back:
/// the value from before, or that value plus the uses in between.
struct UsageIndex(Option<(Arc<std::sync::atomic::AtomicI64>, i64)>);

impl UsageIndex {
    fn suspend(session: &dyn SessionInterface) -> Self {
        Self(session.as_session().map(|session| {
            let index = session.get_usage_index();
            let value = index.swap(i64::MIN, Ordering::SeqCst);
            (index, value)
        }))
    }

    /// `restore`: the value from before; else the uses in between are
    /// added to it.
    fn resume(self, restore: bool) {
        let Some((index, value)) = self.0 else {
            return;
        };
        if restore {
            index.store(value, Ordering::SeqCst);
        } else {
            let uses = index.load(Ordering::SeqCst).wrapping_sub(i64::MIN);
            index.store(uses.wrapping_add(value), Ordering::SeqCst);
        }
    }
}

/// `hasUserChanged($token, $originalUser, $refreshedUser)`.
fn has_user_changed(token: &TokenRef, original_user: &UserRef, refreshed_user: &UserRef) -> bool {
    if let Some(equatable) = original_user.as_equatable() {
        return !equatable.is_equal_to_ref(refreshed_user);
    }

    let original = original_user.as_password_authenticated();
    let refreshed = refreshed_user.as_password_authenticated();
    if original.is_some() || refreshed.is_some() {
        let (Some(original), Some(refreshed)) = (original, refreshed) else {
            return true;
        };

        let original_password = original.get_password();
        let refreshed_password = refreshed.get_password();

        if let Some(original_password) = &original_password
            && refreshed_password.as_ref() != Some(original_password)
            && (original_password.len() != 8
                || crc32c_hex(refreshed_password.as_deref().unwrap_or("").as_bytes())
                    != *original_password)
        {
            return true;
        }

        let salts = (
            original
                .as_legacy()
                .map(LegacyPasswordAuthenticatedUserInterface::get_salt),
            refreshed
                .as_legacy()
                .map(LegacyPasswordAuthenticatedUserInterface::get_salt),
        );
        if salts.0 != salts.1 {
            return true;
        }
    }

    let user_roles = refreshed_user.get_roles();
    let token_role_names = token.get_role_names();

    if user_roles.len() != token_role_names.len()
        || user_roles
            .iter()
            .filter(|role| token_role_names.contains(role))
            .count()
            != user_roles.len()
    {
        return true;
    }

    original_user.get_user_identifier() != refreshed_user.get_user_identifier()
}

/// `hash('crc32c', $data)`: CRC-32C (Castagnoli), as 8 lowercase hex
/// digits.
pub fn crc32c_hex(data: &[u8]) -> String {
    let mut crc = !0_u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0x82f6_3b78
            } else {
                crc >> 1
            };
        }
    }
    format!("{:08x}", !crc)
}
