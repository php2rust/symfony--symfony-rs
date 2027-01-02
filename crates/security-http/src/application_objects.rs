//! The handlers, the entry point, the authenticators and the firewall
//! listeners of an application that are PHP objects: classes that implement
//! `AuthenticationSuccessHandlerInterface`,
//! `AuthenticationFailureHandlerInterface`, `AccessDeniedHandlerInterface`,
//! `AuthenticationEntryPointInterface`, `AuthenticatorInterface` and
//! `FirewallListenerInterface`,
//! whose methods the firewall calls by name.
//!
//! Upstream: none

use std::slice;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::{self, Response};
use symfony_http_foundation::response_object::ResponseObject;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::event_object::with_value;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::token_interface::{
    TOKEN_INTERFACE, token_of, token_value,
};
use symfony_security_core::exception_object::ExceptionObject;

use crate::authentication::authenticator_manager::AuthenticatorInterface;
use crate::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};
use crate::authenticator::abstract_authenticator;
use crate::authenticator::passport::Passport;
use crate::authenticator::passport::passport_object::{PASSPORT, PassportObject};
use crate::authorization::AccessDeniedHandlerInterface;
use crate::entry_point::{
    AuthenticationEntryPointInterface, ENTRY_POINT_INTERFACE,
    FALLBACK_AUTHENTICATION_ENTRY_POINT_INTERFACE,
};
use crate::firewall::FirewallListenerInterface;

/// `AuthenticationSuccessHandlerInterface::class`.
pub const SUCCESS_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface";
/// `AuthenticationFailureHandlerInterface::class`.
pub const FAILURE_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationFailureHandlerInterface";
/// `AccessDeniedHandlerInterface::class`.
pub const ACCESS_DENIED_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authorization\\AccessDeniedHandlerInterface";
/// `FirewallListenerInterface::class`.
pub const FIREWALL_LISTENER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\FirewallListenerInterface";

/// `InteractiveAuthenticatorInterface::class`.
const INTERACTIVE_AUTHENTICATOR_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\InteractiveAuthenticatorInterface";

/// An object of an application that has one of the interfaces.
#[derive(Debug)]
pub struct ApplicationObject(Object);

impl ApplicationObject {
    /// The object that `value` holds, when its class implements `interface`.
    pub fn of(value: &Value, interface: &str) -> Option<Arc<Self>> {
        let object = value.as_object()?;
        object
            .instance_of(interface)
            .then(|| Arc::new(Self(Arc::clone(object))))
    }

    /// `$object->$method(...$arguments)`.
    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, Throwable> {
        let result = self.0.call_method(method, arguments).unwrap_or_else(|| {
            let message = format!("Call to undefined method {}::{method}()", self.0.class());
            Err(Thrown::new("Error", message, 0))
        });
        result.map_err(|thrown| Arc::new(thrown) as Throwable)
    }

    /// The response that a method with the return type `expected` gave.
    fn response_of(
        &self,
        method: &str,
        given: &Value,
        expected: &str,
    ) -> Result<ResponseHandle, Throwable> {
        ResponseObject::handle(given).ok_or_else(|| self.wrong_return(method, expected, given))
    }

    /// PHP's error for a method that returned another type.
    fn wrong_return(&self, method: &str, expected: &str, given: &Value) -> Throwable {
        let message = format!(
            "{}::{method}(): Return value must be of type {expected}, {} returned",
            self.0.class(),
            given.debug_type()
        );
        Arc::new(Thrown::new("TypeError", message, 0))
    }

    /// `supports($request)` of a listener and of an authenticator.
    fn supports_request(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        let supports = self.call("supports", &[request_value(request)])?;
        Ok((!supports.is_null()).then(|| supports.is_truthy()))
    }

    /// A method that returns `Response`.
    fn response(&self, method: &str, arguments: &[Value]) -> Result<ResponseHandle, Throwable> {
        let given = self.call(method, arguments)?;
        self.response_of(method, &given, response::CLASS)
    }

    /// A method that returns `?Response`.
    fn nullable_response(
        &self,
        method: &str,
        arguments: &[Value],
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let given = self.call(method, arguments)?;
        if given.is_null() {
            return Ok(None);
        }
        let expected = format!("?{}", response::CLASS);
        self.response_of(method, &given, &expected).map(Some)
    }

    /// Calls a setter that the object can have (`method_exists()`).
    fn set(&self, method: &str, argument: Value) {
        drop(self.0.call_method(method, &[argument]));
    }
}

fn request_value(request: &RequestHandle) -> Value {
    RequestObject::value(request.clone())
}

/// The exception as the object that PHP-style code threw, or as one of this
/// port.
fn exception_value(exception: &Error) -> Value {
    match exception.to_thrown().object {
        Some(object) => Value::Object(object),
        None => ExceptionObject::value(exception.clone()),
    }
}

impl AuthenticationSuccessHandlerInterface for ApplicationObject {
    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let arguments = [request_value(request), token_value(token)];
        self.nullable_response("onAuthenticationSuccess", &arguments)
    }

    fn set_options(&self, options: &PhpArray) {
        self.set("setOptions", options.clone().into());
    }

    fn set_firewall_name(&self, firewall_name: &str) {
        self.set("setFirewallName", firewall_name.into());
    }
}

impl AuthenticationFailureHandlerInterface for ApplicationObject {
    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<ResponseHandle, Throwable> {
        let arguments = [request_value(request), exception_value(exception)];
        self.response("onAuthenticationFailure", &arguments)
    }

    fn set_options(&self, options: &PhpArray) {
        self.set("setOptions", options.clone().into());
    }
}

impl AccessDeniedHandlerInterface for ApplicationObject {
    fn handle(
        &self,
        request: &RequestHandle,
        access_denied_exception: &Error,
    ) -> Result<Option<Response>, Throwable> {
        let arguments = [
            request_value(request),
            exception_value(access_denied_exception),
        ];
        let response = self.nullable_response("handle", &arguments)?;
        Ok(response.map(|response| response.with(Clone::clone)))
    }
}

impl AuthenticationEntryPointInterface for ApplicationObject {
    fn start(
        &self,
        request: &RequestHandle,
        auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable> {
        let arguments = [
            request_value(request),
            auth_exception.map_or(Value::Null, exception_value),
        ];
        let response = self.response("start", &arguments)?;
        Ok(response.with(Clone::clone))
    }

    fn is_fallback(&self) -> bool {
        self.0
            .instance_of(FALLBACK_AUTHENTICATION_ENTRY_POINT_INTERFACE)
    }
}

impl AuthenticatorInterface for ApplicationObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        self.supports_request(request)
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let given = self.call("authenticate", &[request_value(request)])?;
        let passport = given
            .as_object()
            .and_then(|object| object.downcast_ref::<PassportObject>())
            .map(|object| object.passport().clone());
        passport.ok_or_else(|| self.wrong_return("authenticate", PASSPORT, &given))
    }

    /// `createToken()`, which an authenticator that extends
    /// `AbstractAuthenticator` may leave to its parent.
    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        let object = PassportObject::new(passport.clone());
        let arguments = [Value::new_object(object.clone()), firewall_name.into()];
        let Some(given) = self.0.call_method("createToken", &arguments) else {
            return abstract_authenticator::create_token(passport, firewall_name);
        };
        *passport = object.passport().clone();
        let given = given.map_err(|thrown| Arc::new(thrown) as Throwable)?;
        token_of(&given).ok_or_else(|| self.wrong_return("createToken", TOKEN_INTERFACE, &given))
    }

    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
        firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let arguments = [
            request_value(request),
            token_value(token),
            firewall_name.into(),
        ];
        self.nullable_response("onAuthenticationSuccess", &arguments)
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let arguments = [request_value(request), exception_value(exception)];
        self.nullable_response("onAuthenticationFailure", &arguments)
    }

    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        let is_entry_point = self.0.instance_of(ENTRY_POINT_INTERFACE);
        is_entry_point.then_some(self as &dyn AuthenticationEntryPointInterface)
    }

    fn is_interactive(&self) -> bool {
        self.0.instance_of(INTERACTIVE_AUTHENTICATOR_INTERFACE)
            && matches!(
                self.0.call_method("isInteractive", &[]),
                Some(Ok(interactive)) if interactive.is_truthy()
            )
    }

    fn object(&self) -> Option<Object> {
        Some(Arc::clone(&self.0))
    }
}

impl FirewallListenerInterface for ApplicationObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        self.supports_request(request)
    }

    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        let mut result = Ok(());
        let mut authenticate = |event: &Value| {
            result = self.call("authenticate", slice::from_ref(event)).map(drop);
            Ok(())
        };
        let given = with_value(event, &mut authenticate);
        debug_assert!(given.is_some(), "a request event has a value");
        result
    }

    fn get_priority(&self) -> i64 {
        let priority = self.0.call_method("getPriority", &[]);
        match priority {
            Some(Ok(Value::Int(priority))) => priority,
            _ => 0,
        }
    }
}

/// The entry point that an object of an application is.
pub(crate) fn entry_point_of(value: &Value) -> Option<Arc<dyn AuthenticationEntryPointInterface>> {
    ApplicationObject::of(value, ENTRY_POINT_INTERFACE).map(|object| object as Arc<_>)
}
