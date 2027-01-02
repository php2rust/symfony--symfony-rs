//! The security events as PHP values, for a listener that is a PHP object
//! (a listener service of an application): `$event->getRequest()`,
//! `$event->setResponse($response)`. What the listener changes, changes the
//! event of the port.
//!
//! Not there: `LazyResponseEvent`, and the methods of a voter and of an
//! authenticator of the port.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_event_dispatcher::dependency_injection::{
    CallWithValue, ListenWithEvent, register_event_converter, register_event_reader,
};
use symfony_event_dispatcher::{Event, EventObject, Throwable as ListenerError};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response;
use symfony_http_foundation::response_object::ResponseObject;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::to_thrown;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::token_interface::{token_of, token_value};
use symfony_security_core::event::{AuthenticationEvent, AuthenticationSuccessEvent};
use symfony_security_core::exception_object::ExceptionObject;
use symfony_security_core::user::user_interface::user_value;

use super::{
    AuthenticationTokenCreatedEvent, CheckPassportEvent, CheckRefreshedUserEvent,
    InteractiveLoginEvent, LoginFailureEvent, LoginSuccessEvent, LogoutEvent,
    OidcAuthorizationRequestEvent, SwitchUserEvent, TokenDeauthenticatedEvent,
};
use crate::authentication::authenticator_manager::AuthenticatorObject;
use crate::authenticator::passport::Passport;
use crate::authenticator::passport::passport_object::{PassportObject, known, text, wrong_type};

const TOKEN_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\TokenInterface";
const AUTHENTICATION_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException";

/// The methods of an event as PHP code calls them.
trait CalledByName: EventObject + Clone + Send {
    /// The methods of the class itself.
    const METHODS: &'static [&'static str];

    /// The event classes that the class extends.
    const PARENTS: &'static [&'static str] = &[];

    /// `stopPropagation()`.
    fn stop(&mut self);

    /// `$passport`, when the event has one.
    fn passport(&mut self) -> Option<&mut Passport> {
        None
    }

    /// `$event->$name(...$arguments)`; `name` is one of [`Self::METHODS`].
    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, Thrown>;
}

fn token(token: Option<&TokenRef>) -> Value {
    token.map_or(Value::Null, token_value)
}

fn request(request: &RequestHandle) -> Value {
    RequestObject::value(request.clone())
}

fn response(response: Option<&ResponseHandle>) -> Value {
    response.map_or(Value::Null, |found| ResponseObject::value(found.clone()))
}

fn exception(exception: Option<&Error>) -> Value {
    exception.map_or(Value::Null, |error| ExceptionObject::value(error.clone()))
}

fn given_token(method: &str, parameter: &str, arguments: &[Value]) -> Result<TokenRef, Thrown> {
    let token = arguments.first().and_then(token_of);
    token.ok_or_else(|| wrong_type(method, (0, parameter, TOKEN_INTERFACE), arguments))
}

/// The response that `setResponse()` gets; `None` only for an event that
/// takes null.
fn given_response(
    class: &str,
    nullable: bool,
    arguments: &[Value],
) -> Result<Option<ResponseHandle>, Thrown> {
    let given = arguments.first().unwrap_or(&Value::Null);
    if nullable && given.is_null() {
        return Ok(None);
    }
    let expected = if nullable {
        format!("?{}", response::CLASS)
    } else {
        response::CLASS.to_owned()
    };
    ResponseObject::handle(given).map(Some).ok_or_else(|| {
        let method = format!("{class}::setResponse");
        wrong_type(&method, (0, "response", &expected), arguments)
    })
}

impl CalledByName for LogoutEvent {
    const METHODS: &'static [&'static str] =
        &["getRequest", "getToken", "setResponse", "getResponse"];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        Ok(match name {
            "getRequest" => request(self.get_request()),
            "getToken" => token(self.get_token()),
            "getResponse" => response(self.get_response()),
            _ => {
                if let Some(given) = given_response(Self::CLASS, false, arguments)? {
                    self.set_response(given);
                }
                Value::Null
            }
        })
    }
}

impl CalledByName for InteractiveLoginEvent {
    const METHODS: &'static [&'static str] = &["getRequest", "getAuthenticationToken"];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn call(&mut self, name: &str, _arguments: &[Value]) -> Result<Value, Thrown> {
        Ok(match name {
            "getRequest" => request(self.get_request()),
            _ => token_value(self.get_authentication_token()),
        })
    }
}

impl CalledByName for SwitchUserEvent {
    const METHODS: &'static [&'static str] =
        &["getRequest", "getTargetUser", "getToken", "setToken"];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        Ok(match name {
            "getRequest" => request(self.get_request()),
            "getTargetUser" => user_value(self.get_target_user()),
            "getToken" => token(self.get_token()),
            _ => {
                let method = format!("{}::setToken", Self::CLASS);
                self.set_token(given_token(&method, "token", arguments)?);
                Value::Null
            }
        })
    }
}

impl CalledByName for LoginSuccessEvent {
    const METHODS: &'static [&'static str] = &[
        "getAuthenticator",
        "getPassport",
        "getUser",
        "getAuthenticatedToken",
        "getPreviousToken",
        "getRequest",
        "getFirewallName",
        "setResponse",
        "getResponse",
    ];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn passport(&mut self) -> Option<&mut Passport> {
        Some(self.get_passport())
    }

    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        Ok(match name {
            "getAuthenticator" => AuthenticatorObject::value(&self.get_authenticator()),
            "getUser" => user_value(&self.get_user().map_err(|error| error.to_thrown())?),
            "getAuthenticatedToken" => token_value(self.get_authenticated_token()),
            "getPreviousToken" => token(self.get_previous_token()),
            "getRequest" => request(self.get_request()),
            "getFirewallName" => self.get_firewall_name().into(),
            "getResponse" => response(self.get_response()),
            _ => {
                self.set_response(given_response(Self::CLASS, true, arguments)?);
                Value::Null
            }
        })
    }
}

impl CalledByName for LoginFailureEvent {
    const METHODS: &'static [&'static str] = &[
        "getException",
        "getAuthenticator",
        "getFirewallName",
        "getRequest",
        "setResponse",
        "getResponse",
        "getPassport",
    ];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn passport(&mut self) -> Option<&mut Passport> {
        self.get_passport()
    }

    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        Ok(match name {
            "getException" => exception(Some(self.get_exception())),
            "getAuthenticator" => AuthenticatorObject::value(&self.get_authenticator()),
            "getFirewallName" => self.get_firewall_name().into(),
            "getRequest" => request(self.get_request()),
            "getResponse" => response(self.get_response()),
            _ => {
                self.set_response(given_response(Self::CLASS, true, arguments)?);
                Value::Null
            }
        })
    }
}

impl CalledByName for CheckPassportEvent {
    const METHODS: &'static [&'static str] = &["getAuthenticator", "getPassport"];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn passport(&mut self) -> Option<&mut Passport> {
        Some(self.get_passport())
    }

    fn call(&mut self, _name: &str, _arguments: &[Value]) -> Result<Value, Thrown> {
        Ok(AuthenticatorObject::value(&self.get_authenticator()))
    }
}

impl CalledByName for AuthenticationTokenCreatedEvent {
    const METHODS: &'static [&'static str] = &[
        "getAuthenticatedToken",
        "setAuthenticatedToken",
        "getPassport",
    ];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn passport(&mut self) -> Option<&mut Passport> {
        Some(self.get_passport())
    }

    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        if name == "getAuthenticatedToken" {
            return Ok(token_value(self.get_authenticated_token()));
        }
        let method = format!("{}::setAuthenticatedToken", Self::CLASS);
        self.set_authenticated_token(given_token(&method, "authenticatedToken", arguments)?);
        Ok(Value::Null)
    }
}

impl CalledByName for CheckRefreshedUserEvent {
    const METHODS: &'static [&'static str] = &[
        "getToken",
        "getOriginalUser",
        "getRefreshedUser",
        "isUserChanged",
        "setUserChanged",
        "getException",
    ];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        Ok(match name {
            "getToken" => token_value(self.get_token()),
            "getOriginalUser" => user_value(self.get_original_user()),
            "getRefreshedUser" => user_value(self.get_refreshed_user()),
            "isUserChanged" => self.is_user_changed().into(),
            "getException" => exception(self.get_exception()),
            _ => {
                let changed = arguments.first().is_some_and(Value::is_truthy);
                let given = arguments.get(1).filter(|given| !given.is_null());
                let error = given.map(|given| {
                    ExceptionObject::exception_of(given).ok_or_else(|| {
                        let method = format!("{}::setUserChanged", Self::CLASS);
                        let expected = format!("?{AUTHENTICATION_EXCEPTION}");
                        wrong_type(&method, (1, "exception", &expected), arguments)
                    })
                });
                self.set_user_changed(changed, error.transpose()?);
                Value::Null
            }
        })
    }
}

impl CalledByName for TokenDeauthenticatedEvent {
    const METHODS: &'static [&'static str] = &[
        "getOriginalToken",
        "getRequest",
        "getReason",
        "getProviderClasses",
        "getException",
    ];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn call(&mut self, name: &str, _arguments: &[Value]) -> Result<Value, Thrown> {
        Ok(match name {
            "getOriginalToken" => token_value(self.get_original_token()),
            "getRequest" => request(self.get_request()),
            "getReason" => self.get_reason().map_or(Value::Null, Value::from),
            "getProviderClasses" => {
                let classes = self.get_provider_classes().iter();
                PhpArray::list(classes.map(|class| Value::from(class.as_str()))).into()
            }
            _ => exception(self.get_exception()),
        })
    }
}

impl CalledByName for OidcAuthorizationRequestEvent {
    const METHODS: &'static [&'static str] = &[
        "getRequest",
        "getFirewallName",
        "getParams",
        "setParams",
        "setParam",
        "removeParam",
    ];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let parameter = text(arguments, 0).unwrap_or_default();
        match name {
            "getRequest" => return Ok(request(self.get_request())),
            "getFirewallName" => return Ok(self.get_firewall_name().into()),
            "getParams" => {
                let mut params = PhpArray::new();
                for (name, value) in self.get_params() {
                    params.insert(name.as_str(), value.as_str().into());
                }
                return Ok(params.into());
            }
            "setParams" => {
                let Some(given) = arguments.first().and_then(Value::as_array) else {
                    let method = format!("{}::setParams", Self::CLASS);
                    return Err(wrong_type(&method, (0, "params", "array"), arguments));
                };
                let params = given.iter().map(|(key, value)| {
                    let value = text(std::slice::from_ref(value), 0).unwrap_or_default();
                    (String::from_utf8_lossy(&key.bytes()).into_owned(), value)
                });
                self.set_params(params.collect());
            }
            "setParam" => {
                self.set_param(&parameter, text(arguments, 1).unwrap_or_default());
            }
            _ => self.remove_param(&parameter),
        }
        Ok(Value::Null)
    }
}

impl CalledByName for AuthenticationEvent {
    const METHODS: &'static [&'static str] = &["getAuthenticationToken"];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn call(&mut self, _name: &str, _arguments: &[Value]) -> Result<Value, Thrown> {
        Ok(token_value(self.get_authentication_token()))
    }
}

impl CalledByName for AuthenticationSuccessEvent {
    const METHODS: &'static [&'static str] = &["getAuthenticationToken"];
    const PARENTS: &'static [&'static str] = &[AuthenticationEvent::CLASS];

    fn stop(&mut self) {
        self.stop_propagation();
    }

    fn call(&mut self, _name: &str, _arguments: &[Value]) -> Result<Value, Thrown> {
        Ok(token_value(self.get_authentication_token()))
    }
}

/// An event, and the object that `getPassport()` gave.
struct State<T> {
    event: T,
    passport: Option<PassportObject>,
}

impl<T: CalledByName> State<T> {
    /// Gives `run` the event with the passport as the listener left it.
    fn with<R>(&mut self, run: impl FnOnce(&mut T) -> R) -> R {
        let Some(shared) = &self.passport else {
            return run(&mut self.event);
        };
        if let Some(passport) = self.event.passport() {
            passport.clone_from(&shared.passport());
        }
        let result = run(&mut self.event);
        if let Some(passport) = self.event.passport() {
            shared.passport().clone_from(passport);
        }
        result
    }

    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        match name {
            "stopPropagation" => self.event.stop(),
            "isPropagationStopped" => return Ok(self.event.is_propagation_stopped().into()),
            "getPassport" => {
                if self.passport.is_none() {
                    self.passport = self.event.passport().cloned().map(PassportObject::new);
                }
                return Ok(self.passport.clone().map_or(Value::Null, Value::new_object));
            }
            name => return self.with(|event| event.call(name, arguments)),
        }
        Ok(Value::Null)
    }
}

/// A security event as a PHP value.
struct SecurityEventObject<T> {
    class: &'static str,
    state: Mutex<State<T>>,
}

impl<T: CalledByName> SecurityEventObject<T> {
    fn new(event: &T) -> Self {
        Self {
            class: event.class(),
            state: Mutex::new(State {
                event: event.clone(),
                passport: None,
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The event as the calls left it.
    fn event(&self) -> T {
        self.state().with(|event| event.clone())
    }

    fn names() -> Vec<&'static str> {
        let common = ["isPropagationStopped", "stopPropagation"];
        T::METHODS.iter().copied().chain(common).collect()
    }
}

impl<T> fmt::Debug for SecurityEventObject<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SecurityEventObject")
            .field(&self.class)
            .finish()
    }
}

impl<T: CalledByName> PhpObject for SecurityEventObject<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        Self::names().into_iter().map(str::to_owned).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = known(&Self::names(), name)?;
        Some(self.state().call(name, arguments))
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            self.class,
            Event::CLASS,
            "Psr\\EventDispatcher\\StoppableEventInterface",
        ]
        .iter()
        .chain(T::PARENTS)
        .any(|known| class.eq_ignore_ascii_case(known))
    }
}

/// [`with_value`] for an event of the class `T`.
fn with_value_of<T: CalledByName>(
    event: &mut dyn EventObject,
    call: &mut CallWithValue<'_>,
) -> Option<Result<(), ListenerError>> {
    let event = event.downcast_mut::<T>()?;
    let value = Value::new_object(SecurityEventObject::new(event));
    let result = call(&value);
    let object = value
        .as_object()?
        .downcast_ref::<SecurityEventObject<T>>()?;
    *event = object.event();
    Some(result)
}

/// [`with_event`] for an event of the class `T`.
fn with_event_of<T: CalledByName>(
    value: &Value,
    listen: &mut ListenWithEvent<'_>,
) -> Option<Result<(), Thrown>> {
    let object = value
        .as_object()?
        .downcast_ref::<SecurityEventObject<T>>()?;
    // The lock is free during the call: the listener can use the object.
    let mut event = object.event();
    let result = listen(&mut event);
    let mut state = object.state();
    if let (Some(shared), Some(passport)) = (&state.passport, event.passport()) {
        shared.passport().clone_from(passport);
    }
    state.event = event;
    drop(state);
    Some(
        result.map_err(|error| to_thrown(&*symfony_http_kernel::exception::Throwable::from(error))),
    )
}

/// Calls `$run::<T>` with each class of the security events as `T`, and
/// stops at the first one that knows its event.
macro_rules! first_known {
    ($run:ident($event:expr, $call:expr)) => {
        None.or_else(|| $run::<AuthenticationEvent>($event, $call))
            .or_else(|| $run::<AuthenticationSuccessEvent>($event, $call))
            .or_else(|| $run::<AuthenticationTokenCreatedEvent>($event, $call))
            .or_else(|| $run::<CheckPassportEvent>($event, $call))
            .or_else(|| $run::<CheckRefreshedUserEvent>($event, $call))
            .or_else(|| $run::<InteractiveLoginEvent>($event, $call))
            .or_else(|| $run::<LoginFailureEvent>($event, $call))
            .or_else(|| $run::<LoginSuccessEvent>($event, $call))
            .or_else(|| $run::<LogoutEvent>($event, $call))
            .or_else(|| $run::<OidcAuthorizationRequestEvent>($event, $call))
            .or_else(|| $run::<SwitchUserEvent>($event, $call))
            .or_else(|| $run::<TokenDeauthenticatedEvent>($event, $call))
    };
}

/// Calls the listener with the value of a security event, and puts what it
/// changed into the event; `None` for another event.
pub fn with_value(
    event: &mut dyn EventObject,
    call: &mut CallWithValue<'_>,
) -> Option<Result<(), ListenerError>> {
    first_known!(with_value_of(event, call))
}

/// Calls a listener of the port with the security event that `value` holds,
/// and puts what it changed into the value; `None` for another value.
pub fn with_event(value: &Value, listen: &mut ListenWithEvent<'_>) -> Option<Result<(), Thrown>> {
    first_known!(with_event_of(value, listen))
}

/// Registers the values of the security events, for the listeners of an
/// application and for its code that calls a listener of the port.
pub fn register() {
    register_event_converter(with_value);
    register_event_reader(with_event);
}
