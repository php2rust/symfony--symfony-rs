//! Port of Symfony\Component\Security\Http\Authentication\AuthenticatorManager.php
//! and AuthenticatorManagerInterface.php: the manager that finds the
//! authenticators that support a request and runs them: the passport, its
//! check (`CheckPassportEvent`), the token (`AuthenticationTokenCreatedEvent`)
//! and the login events.
//!
//! An `AuthenticationException` that the authenticator or a listener
//! throws is a [`symfony_security_core::Error`] in the throwable; it goes
//! to `onAuthenticationFailure()` as in PHP. Other throwables go up.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/AuthenticatorManager.php Authentication/AuthenticatorManagerInterface.php Authentication/UserAuthenticatorInterface.php Authenticator/AuthenticatorInterface.php Authenticator/InteractiveAuthenticatorInterface.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use psr_log::{ContextValue, LoggerInterface, context};
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_event_dispatcher::EventDispatcherInterface;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::authentication_events::AUTHENTICATION_SUCCESS;
use symfony_security_core::event::AuthenticationSuccessEvent;
use symfony_security_core::exception::Class;
use symfony_security_core::user::UserRef;

use crate::application_objects::ApplicationObject;
use crate::authentication::expose_security_level::ExposeSecurityLevel;
use crate::authenticator::passport::Passport;
use crate::authenticator::passport::badge::{BadgeRef, UserBadge};
use crate::entry_point::{
    AuthenticationEntryPointInterface, NotAnEntryPointException,
    ReAuthenticationEntryPointInterface,
};
use crate::event::{
    AuthenticationTokenCreatedEvent, CheckPassportEvent, InteractiveLoginEvent, LoginFailureEvent,
    LoginSuccessEvent,
};
use crate::security_events::INTERACTIVE_LOGIN;

/// `AuthenticatorManager::class`.
pub const AUTHENTICATOR_MANAGER: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticatorManager";

/// `AuthenticatorInterface::class`.
pub const AUTHENTICATOR_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface";

const AUTHENTICATORS: &str = "_security_authenticators";
const SKIPPED_AUTHENTICATORS: &str = "_security_skipped_authenticators";

/// `interface AuthenticatorInterface`.
pub trait AuthenticatorInterface: Send + Sync {
    /// The authenticator's class, as `$authenticator::class` gives it.
    fn class(&self) -> &str;

    /// `supports($request)`: whether the authenticator applies to the
    /// request; `None` when it can only tell lazily.
    ///
    /// # Errors
    ///
    /// What the authenticator throws.
    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable>;

    /// `authenticate($request)`: the passport of the request.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the request cannot be
    /// authenticated, or what the authenticator throws.
    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable>;

    /// `createToken($passport, $firewallName)`: the token of an
    /// authenticated passport.
    ///
    /// # Errors
    ///
    /// What loading the user throws.
    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable>;

    /// `onAuthenticationSuccess($request, $token, $firewallName)`: a
    /// response, or `None` to let the request go on.
    ///
    /// # Errors
    ///
    /// What the authenticator throws.
    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
        firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable>;

    /// `onAuthenticationFailure($request, $exception)`: a response, or
    /// `None` to let the request go on.
    ///
    /// # Errors
    ///
    /// What the authenticator throws.
    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable>;

    /// `$authenticator instanceof AuthenticationEntryPointInterface`: the
    /// authenticator as an entry point, when it is one.
    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        None
    }

    /// `$authenticator instanceof InteractiveAuthenticatorInterface &&
    /// $authenticator->isInteractive()`.
    fn is_interactive(&self) -> bool {
        false
    }

    /// The PHP object that this authenticator stands for, when it is an
    /// application's ([`ApplicationObject`]).
    fn object(&self) -> Option<Object> {
        None
    }

    /// The authenticator a decorator (`TraceableAuthenticator`) wraps.
    fn decorated(&self) -> Option<&Arc<dyn AuthenticatorInterface>> {
        None
    }

    /// `$authenticator instanceof TraceableAuthenticator`: the
    /// authenticator as one, when it is.
    fn traceable(
        self: Arc<Self>,
    ) -> Option<Arc<crate::authenticator::debug::TraceableAuthenticator>> {
        None
    }
}

/// `$authenticator instanceof TraceableAuthenticator ?
/// $authenticator->getAuthenticator() : $authenticator`.
pub fn undecorated(
    authenticator: &Arc<dyn AuthenticatorInterface>,
) -> Arc<dyn AuthenticatorInterface> {
    authenticator
        .decorated()
        .map_or_else(|| Arc::clone(authenticator), Arc::clone)
}

/// An authenticator service used as the firewall's entry point: its
/// `start()`, or a `NotAnEntryPointException` when it is not one.
pub struct AuthenticatorEntryPoint(pub Arc<dyn AuthenticatorInterface>);

impl AuthenticationEntryPointInterface for AuthenticatorEntryPoint {
    fn start(
        &self,
        request: &RequestHandle,
        auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable> {
        match self.0.as_entry_point() {
            Some(entry_point) => entry_point.start(request, auth_exception),
            None => Err(Arc::new(NotAnEntryPointException::default())),
        }
    }

    fn is_fallback(&self) -> bool {
        self.0
            .as_entry_point()
            .is_some_and(AuthenticationEntryPointInterface::is_fallback)
    }

    fn as_re_authentication_entry_point(&self) -> Option<&dyn ReAuthenticationEntryPointInterface> {
        self.0
            .as_entry_point()
            .and_then(AuthenticationEntryPointInterface::as_re_authentication_entry_point)
    }
}

/// An authenticator as the PHP object request attributes hold.
#[derive(Clone)]
pub struct AuthenticatorObject(
    pub Arc<dyn AuthenticatorInterface>,
    /// The methods PHP code calls on it (a container's method calls),
    /// if any.
    Option<AuthenticatorMethods>,
);

/// What runs a method that PHP code calls on an authenticator: `None`
/// for a method it does not have.
pub type AuthenticatorMethods =
    Arc<dyn Fn(&str, &[Value]) -> Option<Result<Value, Thrown>> + Send + Sync>;

impl fmt::Debug for AuthenticatorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("AuthenticatorObject")
            .field(&self.0.class())
            .finish()
    }
}

impl PhpObject for AuthenticatorObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\') == AUTHENTICATOR_INTERFACE
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.1.as_ref().and_then(|methods| methods(name, arguments))
    }
}

impl AuthenticatorObject {
    /// The authenticator as a PHP value.
    pub fn value(authenticator: &Arc<dyn AuthenticatorInterface>) -> Value {
        Value::Object(
            authenticator
                .object()
                .unwrap_or_else(|| Arc::new(Self(Arc::clone(authenticator), None))),
        )
    }

    /// The authenticator as a PHP value whose methods `methods` runs.
    pub fn with_methods(
        authenticator: &Arc<dyn AuthenticatorInterface>,
        methods: AuthenticatorMethods,
    ) -> Value {
        Value::Object(Arc::new(Self(Arc::clone(authenticator), Some(methods))))
    }

    /// The authenticator a PHP value holds, when it is one: an
    /// authenticator of this crate, or an object of an application's class
    /// that implements `AuthenticatorInterface`.
    pub fn of(value: &Value) -> Option<Arc<dyn AuthenticatorInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        let object: Object = Arc::clone(object);
        let any: Arc<dyn Any + Send + Sync> = object;
        match any.downcast::<Self>() {
            Ok(object) => Some(Arc::clone(&object.0)),
            Err(_) => ApplicationObject::of(value, AUTHENTICATOR_INTERFACE)
                .map(|object| object as Arc<dyn AuthenticatorInterface>),
        }
    }
}

/// `interface AuthenticatorManagerInterface`.
pub trait AuthenticatorManagerInterface: Send + Sync {
    /// `supports($request)`: called by the firewall before the token
    /// storage is initialized; `None` when every supporting authenticator
    /// is lazy.
    ///
    /// # Errors
    ///
    /// What an authenticator throws.
    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable>;

    /// `authenticateRequest($request)`: tries to authenticate the request
    /// and gives back the response of the authenticator, if any.
    ///
    /// # Errors
    ///
    /// What an authenticator throws.
    fn authenticate_request(
        &self,
        request: &RequestHandle,
    ) -> Result<Option<ResponseHandle>, Throwable>;

    /// The manager as a `UserAuthenticatorInterface`, when it is one
    /// (`AuthenticatorManager` implements both): what
    /// `security.authenticator.managers_locator` gives the `Security`
    /// helper.
    fn user_authenticator(self: Arc<Self>) -> Option<Arc<dyn UserAuthenticatorInterface>> {
        None
    }
}

/// `interface UserAuthenticatorInterface`.
pub trait UserAuthenticatorInterface: Send + Sync {
    /// `authenticateUser($user, $authenticator, $request, $badges,
    /// $attributes)`: logs in the user with the authenticator, as if the
    /// authenticator gave a passport for the user.
    ///
    /// # Errors
    ///
    /// What the authenticator or a listener throws.
    fn authenticate_user(
        &self,
        user: UserRef,
        authenticator: &Arc<dyn AuthenticatorInterface>,
        request: &RequestHandle,
        badges: Vec<BadgeRef>,
        attributes: PhpArray,
    ) -> Result<Option<ResponseHandle>, Throwable>;
}

/// `class AuthenticatorManager`.
pub struct AuthenticatorManager {
    authenticators: Vec<Value>,
    token_storage: Arc<dyn TokenStorageInterface>,
    event_dispatcher: Arc<dyn EventDispatcherInterface>,
    firewall_name: String,
    logger: Option<Arc<dyn LoggerInterface>>,
    expose_security_errors: ExposeSecurityLevel,
    required_badges: Vec<String>,
}

impl AuthenticatorManager {
    /// `new AuthenticatorManager($authenticators, $tokenStorage,
    /// $eventDispatcher, $firewallName, $logger, $exposeSecurityErrors,
    /// $requiredBadges)`. The authenticators are PHP values, as the
    /// container's iterator gives them: one that is not an
    /// [`AuthenticatorObject`] fails in `supports()`, as in PHP.
    pub fn new(
        authenticators: Vec<Value>,
        token_storage: Arc<dyn TokenStorageInterface>,
        event_dispatcher: Arc<dyn EventDispatcherInterface>,
        firewall_name: impl Into<String>,
        logger: Option<Arc<dyn LoggerInterface>>,
        expose_security_errors: ExposeSecurityLevel,
        required_badges: Vec<String>,
    ) -> Self {
        Self {
            authenticators,
            token_storage,
            event_dispatcher,
            firewall_name: firewall_name.into(),
            logger,
            expose_security_errors,
            required_badges,
        }
    }

    /// `new AuthenticatorManager(..., $eraseCredentials, ...)`: the
    /// pre-8.1 signature, with the removed `bool $eraseCredentials` as 6th
    /// argument. It triggers a deprecation; `expose_security_errors` and
    /// `required_badges` are the 7th and 8th arguments.
    #[expect(
        clippy::too_many_arguments,
        reason = "the arguments of upstream's legacy constructor"
    )]
    pub fn with_erase_credentials(
        authenticators: Vec<Value>,
        token_storage: Arc<dyn TokenStorageInterface>,
        event_dispatcher: Arc<dyn EventDispatcherInterface>,
        firewall_name: impl Into<String>,
        logger: Option<Arc<dyn LoggerInterface>>,
        _erase_credentials: bool,
        expose_security_errors: Option<ExposeSecurityLevel>,
        required_badges: Vec<String>,
    ) -> Self {
        trigger_deprecation(
            b"symfony/security-http",
            b"8.1",
            format!("Passing the \"$eraseCredentials\" argument to \"{AUTHENTICATOR_MANAGER}::__construct()\" is deprecated, as the \"eraseCredentials()\" method was removed in Symfony 8.0.").as_bytes(),
        );
        Self::new(
            authenticators,
            token_storage,
            event_dispatcher,
            firewall_name,
            logger,
            expose_security_errors.unwrap_or(ExposeSecurityLevel::None),
            required_badges,
        )
    }

    /// The `$exposeSecurityErrors` property.
    pub const fn expose_security_errors(&self) -> ExposeSecurityLevel {
        self.expose_security_errors
    }

    /// The `$requiredBadges` property.
    pub fn required_badges(&self) -> &[String] {
        &self.required_badges
    }

    fn debug(&self, message: &str, authenticator: &Arc<dyn AuthenticatorInterface>) {
        if let Some(logger) = &self.logger {
            logger.debug(
                message,
                context([("authenticator", undecorated(authenticator).class())]),
            );
        }
    }

    /// `executeAuthenticators($authenticators, $request)`.
    fn execute_authenticators(
        &self,
        authenticators: &PhpArray,
        request: &RequestHandle,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        for value in authenticators.values() {
            let Some(authenticator) = AuthenticatorObject::of(value) else {
                continue;
            };
            // recheck if the authenticator still supports the listener. supports() is called
            // eagerly (before token storage is initialized), whereas authenticate() is called
            // lazily (after initialization).
            if authenticator.supports(request)? == Some(false) {
                self.debug(
                    "Skipping the \"{authenticator}\" authenticator as it did not support the request.",
                    &authenticator,
                );

                continue;
            }

            let response = self.execute_authenticator(&authenticator, request)?;
            if response.is_some() {
                self.debug(
                    "The \"{authenticator}\" authenticator set the response. Any later authenticator will not be called",
                    &authenticator,
                );

                return Ok(response);
            }
        }

        Ok(None)
    }

    /// `executeAuthenticator($authenticator, $request)`.
    fn execute_authenticator(
        &self,
        authenticator: &Arc<dyn AuthenticatorInterface>,
        request: &RequestHandle,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let previous_token = self.token_storage.get_token().map_err(throwable)?;
        let mut passport = None;

        let authenticated = (|| -> Result<TokenRef, Throwable> {
            // get the passport from the Authenticator
            let authenticated_passport = authenticator.authenticate(request)?;

            // check the passport (e.g. password checking)
            let mut event =
                CheckPassportEvent::new(Arc::clone(authenticator), authenticated_passport);
            let dispatched = self.event_dispatcher.dispatch(&mut event, None);
            passport = Some(event.into_passport());
            dispatched.map_err(Arc::from)?;
            let Some(checked) = passport.as_mut() else {
                unreachable!("the passport was just set");
            };

            // check if all badges are resolved
            let mut resolved_badges = Vec::new();
            for (_, badge) in checked.get_badges() {
                if !badge.is_resolved() {
                    return Err(throwable(Error::new(
                        Class::BadCredentials,
                        format!(
                            "Authentication failed: Security badge \"{}\" is not resolved, did you forget to register the correct listeners?",
                            badge.class()
                        ),
                    )));
                }

                resolved_badges.push(badge.class().to_owned());
            }

            let missing_required_badges: Vec<&str> = self
                .required_badges
                .iter()
                .filter(|badge| !resolved_badges.contains(badge))
                .map(String::as_str)
                .collect();
            if !missing_required_badges.is_empty() {
                return Err(throwable(Error::new(
                    Class::BadCredentials,
                    format!(
                        "Authentication failed; Some badges marked as required by the firewall config are not available on the passport: \"{}\".",
                        missing_required_badges.join("\", \"")
                    ),
                )));
            }

            // create the authentication token
            let authenticated_token = authenticator.create_token(checked, &self.firewall_name)?;

            // announce the authentication token
            let authenticated_token = self.announce(authenticated_token, &mut passport)?;

            let mut success = AuthenticationSuccessEvent::new(Arc::clone(&authenticated_token));
            self.event_dispatcher
                .dispatch(&mut success, Some(AUTHENTICATION_SUCCESS))
                .map_err(Arc::from)?;

            if let Some(logger) = &self.logger {
                logger.info(
                    "Authenticator successful!",
                    vec![
                        (
                            "token".to_owned(),
                            ContextValue::from(token_value(&authenticated_token)),
                        ),
                        (
                            "authenticator".to_owned(),
                            ContextValue::from(undecorated(authenticator).class()),
                        ),
                    ],
                );
            }

            Ok(authenticated_token)
        })();

        let authenticated_token = match authenticated {
            Ok(token) => token,
            Err(e) => {
                let Some(exception) = authentication_exception(&e) else {
                    return Err(e);
                };
                // oh no! Authentication failed!
                return self.handle_authentication_failure(
                    exception,
                    request,
                    authenticator,
                    passport,
                );
            }
        };

        // success! (sets the token on the token storage, etc)
        let passport = passport.unwrap_or_default();
        let response = self.handle_authentication_success(
            authenticated_token,
            passport,
            request,
            authenticator,
            previous_token,
        )?;
        if response.is_some() {
            return Ok(response);
        }

        self.debug(
            "Authenticator set no success response: request continues.",
            authenticator,
        );

        Ok(None)
    }

    /// Dispatches `AuthenticationTokenCreatedEvent`: the token a listener
    /// set, and the passport back in `passport`.
    fn announce(
        &self,
        token: TokenRef,
        passport: &mut Option<Passport>,
    ) -> Result<TokenRef, Throwable> {
        let mut event =
            AuthenticationTokenCreatedEvent::new(token, passport.take().unwrap_or_default());
        let dispatched = self.event_dispatcher.dispatch(&mut event, None);
        let (token, announced) = event.into_parts();
        *passport = Some(announced);
        dispatched.map_err(Arc::from)?;
        Ok(token)
    }

    /// `handleAuthenticationSuccess($authenticatedToken, $passport,
    /// $request, $authenticator, $previousToken)`.
    fn handle_authentication_success(
        &self,
        authenticated_token: TokenRef,
        passport: Passport,
        request: &RequestHandle,
        authenticator: &Arc<dyn AuthenticatorInterface>,
        previous_token: Option<TokenRef>,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.token_storage
            .set_token(Some(Arc::clone(&authenticated_token)))
            .map_err(throwable)?;

        let response = authenticator.on_authentication_success(
            request,
            &authenticated_token,
            &self.firewall_name,
        )?;
        if authenticator.is_interactive() {
            let mut login_event =
                InteractiveLoginEvent::new(request.clone(), Arc::clone(&authenticated_token));
            self.event_dispatcher
                .dispatch(&mut login_event, Some(INTERACTIVE_LOGIN))
                .map_err(Arc::from)?;
        }

        let mut login_success_event = LoginSuccessEvent::new(
            Arc::clone(authenticator),
            passport,
            authenticated_token,
            request.clone(),
            response,
            self.firewall_name.clone(),
            previous_token,
        );
        self.event_dispatcher
            .dispatch(&mut login_success_event, None)
            .map_err(Arc::from)?;

        Ok(login_success_event.into_response())
    }

    /// `handleAuthenticationFailure($authenticationException, $request,
    /// $authenticator, $passport)`: the response of the authenticator.
    fn handle_authentication_failure(
        &self,
        authentication_exception: Error,
        request: &RequestHandle,
        authenticator: &Arc<dyn AuthenticatorInterface>,
        passport: Option<Passport>,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        if let Some(logger) = &self.logger {
            logger.info(
                "Authenticator failed.",
                vec![
                    (
                        "exception".to_owned(),
                        ContextValue::Exception(Arc::new(authentication_exception.clone())),
                    ),
                    (
                        "authenticator".to_owned(),
                        ContextValue::from(undecorated(authenticator).class()),
                    ),
                ],
            );
        }

        // Avoid leaking error details in case of invalid user (e.g. user not found or invalid account status)
        // to prevent user enumeration via response content comparison
        let authentication_exception = if self.is_sensitive_exception(&authentication_exception) {
            Error::new(Class::BadCredentials, "Bad credentials.")
                .with_previous(authentication_exception)
        } else {
            authentication_exception
        };

        let response =
            authenticator.on_authentication_failure(request, &authentication_exception)?;
        if response.is_some() {
            self.debug(
                "The \"{authenticator}\" authenticator set the failure response.",
                authenticator,
            );
        }

        let mut login_failure_event = LoginFailureEvent::new(
            authentication_exception,
            Arc::clone(authenticator),
            request.clone(),
            response,
            self.firewall_name.clone(),
            passport,
        );
        self.event_dispatcher
            .dispatch(&mut login_failure_event, None)
            .map_err(Arc::from)?;

        // returning null is ok, it means they want the request to continue
        Ok(login_failure_event.into_response())
    }

    /// `isSensitiveException($exception)`.
    fn is_sensitive_exception(&self, exception: &Error) -> bool {
        if self.expose_security_errors != ExposeSecurityLevel::All
            && exception.is_a("UserNotFoundException")
        {
            return true;
        }

        self.expose_security_errors == ExposeSecurityLevel::None
            && exception.is_a("AccountStatusException")
            && !exception.is_a("CustomUserMessageAccountStatusException")
    }
}

/// `array_map(get_class(...), $authenticators)`.
fn classes(authenticators: &[Value]) -> Value {
    Value::Array(PhpArray::list(authenticators.iter().map(|authenticator| {
        authenticator
            .as_object()
            .map_or(Value::Null, |object| Value::from(object.class()))
    })))
}

/// A security-core error as a throwable.
fn throwable(e: Error) -> Throwable {
    Arc::new(e)
}

/// The `AuthenticationException` a throwable holds, when it is one.
fn authentication_exception(e: &Throwable) -> Option<Error> {
    authentication_exception_in(&**e)
}

/// The `AuthenticationException` an error is, or holds as a shared
/// throwable (a listener's `Box` of an `Arc`), or that PHP-style code
/// threw.
fn authentication_exception_in(
    e: &(dyn std::error::Error + Send + Sync + 'static),
) -> Option<Error> {
    if let Some(error) = e.downcast_ref::<Error>() {
        return error.is_authentication_exception().then(|| error.clone());
    }
    if let Some(thrown) = e.downcast_ref::<Thrown>() {
        let error = Error::from(thrown.clone());
        return error.is_authentication_exception().then_some(error);
    }
    e.downcast_ref::<Throwable>()
        .and_then(|inner| authentication_exception_in(&**inner))
}

impl UserAuthenticatorInterface for AuthenticatorManager {
    fn authenticate_user(
        &self,
        user: UserRef,
        authenticator: &Arc<dyn AuthenticatorInterface>,
        request: &RequestHandle,
        badges: Vec<BadgeRef>,
        attributes: PhpArray,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        // create an authentication token for the User
        let identifier = user.get_user_identifier();
        let user_badge = UserBadge::with_loader(&identifier, move |_, _| Ok(Some(user.clone())))
            .map_err(throwable)?;
        let mut passport = Passport::self_validating(user_badge, badges);
        for (k, v) in attributes.iter() {
            let name = match k {
                php2rs_compatibility_tools::value::Key::Int(i) => i.to_string(),
                php2rs_compatibility_tools::value::Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            passport.set_attribute(&name, v.clone());
        }

        let token = authenticator.create_token(&mut passport, &self.firewall_name)?;

        // announce the authentication token
        let mut passport = Some(passport);
        let token = self.announce(token, &mut passport)?;

        let mut success = AuthenticationSuccessEvent::new(Arc::clone(&token));
        self.event_dispatcher
            .dispatch(&mut success, Some(AUTHENTICATION_SUCCESS))
            .map_err(Arc::from)?;

        // authenticate this in the system
        let previous_token = self.token_storage.get_token().map_err(throwable)?;
        self.handle_authentication_success(
            token,
            passport.unwrap_or_default(),
            request,
            authenticator,
            previous_token,
        )
    }
}

impl AuthenticatorManagerInterface for AuthenticatorManager {
    fn user_authenticator(self: Arc<Self>) -> Option<Arc<dyn UserAuthenticatorInterface>> {
        Some(self)
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        let mut authenticators = Vec::new();
        let mut skipped_authenticators = Vec::new();
        let mut lazy = true;
        for value in &self.authenticators {
            let class = match value {
                Value::Object(object) => object.class().to_owned(),
                other => other.debug_type(),
            };
            let Some(authenticator) = AuthenticatorObject::of(value) else {
                return Err(PhpException::new(
                    PhpClass::InvalidArgumentException,
                    format!(
                        "Authenticator \"{class}\" must implement \"{AUTHENTICATOR_INTERFACE}\"."
                    ),
                )
                .throwable());
            };

            let supports = authenticator.supports(request)?;
            if supports == Some(false) {
                skipped_authenticators.push(value.clone());
            } else {
                authenticators.push(value.clone());
                lazy = lazy && supports.is_none();
            }
        }

        if let Some(logger) = &self.logger {
            logger.debug(
                "Checked for authenticator support.",
                vec![
                    (
                        "firewall_name".to_owned(),
                        ContextValue::from(self.firewall_name.as_str()),
                    ),
                    (
                        "supporting_authenticators".to_owned(),
                        ContextValue::from(classes(&authenticators)),
                    ),
                    (
                        "skipped_authenticators".to_owned(),
                        ContextValue::from(classes(&skipped_authenticators)),
                    ),
                ],
            );
        }

        let empty = authenticators.is_empty();
        request.with_mut(|r| {
            let attributes = r.attributes_mut();
            attributes.set(
                SKIPPED_AUTHENTICATORS,
                Value::Array(PhpArray::list(skipped_authenticators)),
            );
            attributes.set(AUTHENTICATORS, Value::Array(PhpArray::list(authenticators)));
        });

        if empty {
            return Ok(Some(false));
        }

        Ok(if lazy { None } else { Some(true) })
    }

    fn authenticate_request(
        &self,
        request: &RequestHandle,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let authenticators = request.with_mut(|r| {
            let attributes = r.attributes_mut();
            let authenticators = attributes.get(AUTHENTICATORS, Value::Null);
            attributes.remove(AUTHENTICATORS);
            attributes.remove(SKIPPED_AUTHENTICATORS);
            authenticators
        });

        match authenticators {
            Value::Array(authenticators) if !authenticators.is_empty() => {
                self.execute_authenticators(&authenticators, request)
            }
            _ => Ok(None),
        }
    }
}
