//! The handlers and the entry point of an application that are PHP objects:
//! classes that implement `AuthenticationSuccessHandlerInterface`,
//! `AuthenticationFailureHandlerInterface`, `AccessDeniedHandlerInterface`,
//! `AuthenticationEntryPointInterface` and `AuthenticatorInterface`, whose methods the firewall calls
//! by name.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::{self, Response};
use symfony_http_foundation::response_object::ResponseObject;
use symfony_http_kernel::controller::ResponseHandle;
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
use crate::authenticator::passport::Passport;
use crate::authenticator::passport::passport_object::{PASSPORT, PassportObject};
use crate::authorization::AccessDeniedHandlerInterface;
use crate::entry_point::{
    AuthenticationEntryPointInterface, ENTRY_POINT_INTERFACE,
    FALLBACK_AUTHENTICATION_ENTRY_POINT_INTERFACE,
};

/// `AuthenticationSuccessHandlerInterface::class`.
pub const SUCCESS_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface";
/// `AuthenticationFailureHandlerInterface::class`.
pub const FAILURE_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationFailureHandlerInterface";
/// `AccessDeniedHandlerInterface::class`.
pub const ACCESS_DENIED_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authorization\\AccessDeniedHandlerInterface";

/// `InteractiveAuthenticatorInterface::class`.
pub const INTERACTIVE_AUTHENTICATOR_INTERFACE: &str =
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

    /// PHP's error for a method that gave a value of another type.
    fn wrong_return(&self, method: &str, given: &Value, expected: &str) -> Throwable {
        let message = format!(
            "{}::{method}(): Return value must be of type {expected}, {} returned",
            self.0.class(),
            given.debug_type()
        );
        Arc::new(Thrown::new("TypeError", message, 0))
    }

    /// The response that a method with the return type `expected` gave.
    fn response_of(
        &self,
        method: &str,
        given: &Value,
        expected: &str,
    ) -> Result<ResponseHandle, Throwable> {
        ResponseObject::handle(given).ok_or_else(|| self.wrong_return(method, given, expected))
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
        let arguments = [
            request_value(request),
            ExceptionObject::value(exception.clone()),
        ];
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
            ExceptionObject::value(access_denied_exception.clone()),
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
        let exception = auth_exception.cloned();
        let arguments = [
            request_value(request),
            exception.map_or(Value::Null, ExceptionObject::value),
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
        let supports = self.call("supports", &[request_value(request)])?;
        match supports {
            Value::Null => Ok(None),
            Value::Bool(supports) => Ok(Some(supports)),
            given => Err(self.wrong_return("supports", &given, "?bool")),
        }
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let given = self.call("authenticate", &[request_value(request)])?;
        let passport = given
            .as_object()
            .and_then(|object| object.downcast_ref::<PassportObject>());
        passport
            .map(|passport| passport.passport().clone())
            .ok_or_else(|| self.wrong_return("authenticate", &given, PASSPORT))
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        let shared = PassportObject::new(passport.clone());
        let arguments = [Value::new_object(shared.clone()), firewall_name.into()];
        let given = self.call("createToken", &arguments)?;
        // The user that the method loaded, and the changes that it made.
        passport.clone_from(&shared.passport());
        token_of(&given).ok_or_else(|| self.wrong_return("createToken", &given, TOKEN_INTERFACE))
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
        let arguments = [
            request_value(request),
            ExceptionObject::value(exception.clone()),
        ];
        self.nullable_response("onAuthenticationFailure", &arguments)
    }

    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        self.0.instance_of(ENTRY_POINT_INTERFACE).then_some(self)
    }

    fn is_interactive(&self) -> bool {
        self.0.instance_of(INTERACTIVE_AUTHENTICATOR_INTERFACE)
            && self
                .call("isInteractive", &[])
                .is_ok_and(|interactive| interactive.is_truthy())
    }

    fn php_object(&self) -> Option<&Object> {
        Some(&self.0)
    }
}

/// The entry point that an object of an application is.
pub(crate) fn entry_point_of(value: &Value) -> Option<Arc<dyn AuthenticationEntryPointInterface>> {
    ApplicationObject::of(value, ENTRY_POINT_INTERFACE).map(|object| object as Arc<_>)
}
