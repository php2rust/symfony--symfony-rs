//! Port of Symfony\Component\Security\Http\Authentication\AuthenticatorManager.php
//! and AuthenticatorManagerInterface.php: the manager that finds the
//! authenticators that support a request and runs them.
//!
//! Only the steps up to the choice of authenticators are ported:
//! `executeAuthenticator()` (the passport events, login events) is not
//! ported, so an authenticator that still
//! supports the request at `authenticateRequest()` gives a `LogicException`.
//! `authenticateUser()` is not ported for the same reason.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/AuthenticatorManager.php Authentication/AuthenticatorManagerInterface.php Authenticator/AuthenticatorInterface.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php_value::{Object, PhpArray, PhpObject, Value};
use psr_log::{ContextValue, LoggerInterface, context};
use symfony_event_dispatcher::EventDispatcherInterface;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;

use crate::authentication::expose_security_level::ExposeSecurityLevel;
use crate::authenticator::passport::Passport;
use crate::entry_point::{AuthenticationEntryPointInterface, NotAnEntryPointException};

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
}

/// An authenticator as the PHP object request attributes hold.
#[derive(Clone)]
pub struct AuthenticatorObject(pub Arc<dyn AuthenticatorInterface>);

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
}

impl AuthenticatorObject {
    /// The authenticator as a PHP value.
    pub fn value(authenticator: &Arc<dyn AuthenticatorInterface>) -> Value {
        Value::Object(Arc::new(Self(Arc::clone(authenticator))))
    }

    /// The authenticator a PHP value holds, when it is one.
    pub fn of(value: &Value) -> Option<Arc<dyn AuthenticatorInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        let object: Object = Arc::clone(object);
        let any: Arc<dyn Any + Send + Sync> = object;
        any.downcast::<Self>()
            .ok()
            .map(|object| Arc::clone(&object.0))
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
    fn authenticate_request(&self, request: &RequestHandle) -> Result<Option<Response>, Throwable>;
}

/// `class AuthenticatorManager`.
pub struct AuthenticatorManager {
    authenticators: Vec<Value>,
    #[expect(dead_code, reason = "used by executeAuthenticator(), not ported")]
    token_storage: Arc<dyn TokenStorageInterface>,
    #[expect(dead_code, reason = "used by executeAuthenticator(), not ported")]
    event_dispatcher: Arc<dyn EventDispatcherInterface>,
    firewall_name: String,
    logger: Option<Arc<dyn LoggerInterface>>,
    #[expect(dead_code, reason = "used by executeAuthenticator(), not ported")]
    expose_security_errors: ExposeSecurityLevel,
    #[expect(dead_code, reason = "used by executeAuthenticator(), not ported")]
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

    /// `executeAuthenticators($authenticators, $request)`.
    fn execute_authenticators(
        &self,
        authenticators: &PhpArray,
        request: &RequestHandle,
    ) -> Result<Option<Response>, Throwable> {
        for value in authenticators.values() {
            let Some(authenticator) = AuthenticatorObject::of(value) else {
                continue;
            };
            // recheck if the authenticator still supports the listener. supports() is called
            // eagerly (before token storage is initialized), whereas authenticate() is called
            // lazily (after initialization).
            if authenticator.supports(request)? == Some(false) {
                if let Some(logger) = &self.logger {
                    logger.debug(
                        "Skipping the \"{authenticator}\" authenticator as it did not support the request.",
                        context([("authenticator", authenticator.class())]),
                    );
                }

                continue;
            }

            return Err(PhpException::new(
                PhpClass::LogicException,
                format!(
                    "{AUTHENTICATOR_MANAGER}::executeAuthenticator() is not ported yet (authenticator \"{}\").",
                    authenticator.class()
                ),
            )
            .throwable());
        }

        Ok(None)
    }
}

impl AuthenticatorManagerInterface for AuthenticatorManager {
    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        if let Some(logger) = &self.logger {
            let count = i64::try_from(self.authenticators.len()).unwrap_or(i64::MAX);
            logger.debug(
                "Checking for authenticator support.",
                vec![
                    (
                        "firewall_name".to_owned(),
                        ContextValue::from(self.firewall_name.as_str()),
                    ),
                    (
                        "authenticators".to_owned(),
                        ContextValue::from(Value::from(count)),
                    ),
                ],
            );
        }

        let mut authenticators = Vec::new();
        let mut skipped_authenticators = Vec::new();
        let mut lazy = true;
        for value in &self.authenticators {
            let class = match value {
                Value::Object(object) => object.class().to_owned(),
                other => other.debug_type(),
            };
            if let Some(logger) = &self.logger {
                logger.debug(
                    "Checking support on authenticator.",
                    context([
                        ("firewall_name", self.firewall_name.as_str()),
                        ("authenticator", class.as_str()),
                    ]),
                );
            }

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
                if let Some(logger) = &self.logger {
                    logger.debug(
                        "Authenticator does not support the request.",
                        context([
                            ("firewall_name", self.firewall_name.as_str()),
                            ("authenticator", class.as_str()),
                        ]),
                    );
                }
                skipped_authenticators.push(value.clone());
            } else {
                authenticators.push(value.clone());
                lazy = lazy && supports.is_none();
            }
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

    fn authenticate_request(&self, request: &RequestHandle) -> Result<Option<Response>, Throwable> {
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
