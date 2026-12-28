//! The handler services that the service files make lazy (`->lazy()`):
//! the custom success and failure handlers, the login link handlers and
//! the remember-me handlers. What gets such a service holds its proxy;
//! the container makes the real service when a method is first called, as
//! PHP's lazy proxy does.
//!
//! Upstream: none

use std::any::Any;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::service_object::{initialize_lazy_object, is_lazy_object};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{Throwable, to_thrown};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authorization::expression_language::{
    Evaluate, ExpressionLanguageObject,
};
use symfony_security_core::user::UserRef;
use symfony_security_http::access_token::AccessTokenHandlerInterface;
use symfony_security_http::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};
use symfony_security_http::authenticator::passport::badge::user_badge::UserBadge;
use symfony_security_http::login_link::{LoginLinkDetails, LoginLinkHandlerInterface};
use symfony_security_http::remember_me::{RememberMeDetails, RememberMeHandlerInterface};

/// The proxy of a lazy service of the kind `T`.
struct Lazy<T: ?Sized> {
    proxy: Value,
    of: fn(&Value) -> Option<Arc<T>>,
    interface: &'static str,
    service: OnceLock<Arc<T>>,
}

impl<T: ?Sized> Lazy<T> {
    /// The real service, made now if it is not yet.
    fn service(&self) -> Result<&Arc<T>, Error> {
        if let Some(service) = self.service.get() {
            return Ok(service);
        }
        let real = initialize_lazy_object(&self.proxy).map_err(|e| Error::thrown(to_thrown(&e)))?;
        let service = (self.of)(&real).ok_or_else(|| {
            Error::php(
                "TypeError",
                format!(
                    "The service must be of type {}, {} given",
                    self.interface,
                    real.debug_type()
                ),
            )
        })?;
        Ok(self.service.get_or_init(|| service))
    }
}

/// The proxy that `value` is, or what `of` reads of another value.
fn proxy_or<T: ?Sized>(
    value: &Value,
    interface: &'static str,
    of: fn(&Value) -> Option<Arc<T>>,
    make: fn(Lazy<T>) -> Arc<T>,
) -> Option<Arc<T>> {
    if !is_lazy_object(value) {
        return of(value);
    }
    Some(make(Lazy {
        proxy: value.clone(),
        of,
        interface,
        service: OnceLock::new(),
    }))
}

fn throwable(error: Error) -> Throwable {
    Arc::new(error)
}

impl AuthenticationSuccessHandlerInterface for Lazy<dyn AuthenticationSuccessHandlerInterface> {
    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.service()
            .map_err(throwable)?
            .on_authentication_success(request, token)
    }

    fn set_options(&self, options: &PhpArray) {
        if let Ok(service) = self.service() {
            service.set_options(options);
        }
    }

    fn set_firewall_name(&self, firewall_name: &str) {
        if let Ok(service) = self.service() {
            service.set_firewall_name(firewall_name);
        }
    }
}

/// The success handler that `value` is, when it is a lazy service; else
/// what `of` reads.
pub(super) fn success_handler(
    value: &Value,
    of: fn(&Value) -> Option<Arc<dyn AuthenticationSuccessHandlerInterface>>,
) -> Option<Arc<dyn AuthenticationSuccessHandlerInterface>> {
    proxy_or(
        value,
        "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface",
        of,
        |lazy| Arc::new(lazy),
    )
}

impl AuthenticationFailureHandlerInterface for Lazy<dyn AuthenticationFailureHandlerInterface> {
    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<ResponseHandle, Throwable> {
        self.service()
            .map_err(throwable)?
            .on_authentication_failure(request, exception)
    }

    fn set_options(&self, options: &PhpArray) {
        if let Ok(service) = self.service() {
            service.set_options(options);
        }
    }
}

/// [`success_handler`], for a failure handler.
pub(super) fn failure_handler(
    value: &Value,
    of: fn(&Value) -> Option<Arc<dyn AuthenticationFailureHandlerInterface>>,
) -> Option<Arc<dyn AuthenticationFailureHandlerInterface>> {
    proxy_or(
        value,
        "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationFailureHandlerInterface",
        of,
        |lazy| Arc::new(lazy),
    )
}

impl LoginLinkHandlerInterface for Lazy<dyn LoginLinkHandlerInterface> {
    fn create_login_link(
        &self,
        user: &UserRef,
        request: Option<&RequestHandle>,
        lifetime: Option<i64>,
        parameters: &PhpArray,
    ) -> Result<LoginLinkDetails, Error> {
        self.service()?
            .create_login_link(user, request, lifetime, parameters)
    }

    fn consume_login_link(&self, request: &RequestHandle) -> Result<UserRef, Error> {
        self.service()?.consume_login_link(request)
    }
}

/// [`success_handler`], for a login link handler.
pub(crate) fn login_link_handler(
    value: &Value,
    of: fn(&Value) -> Option<Arc<dyn LoginLinkHandlerInterface>>,
) -> Option<Arc<dyn LoginLinkHandlerInterface>> {
    proxy_or(
        value,
        "Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkHandlerInterface",
        of,
        |lazy| Arc::new(lazy),
    )
}

impl RememberMeHandlerInterface for Lazy<dyn RememberMeHandlerInterface> {
    fn create_remember_me_cookie(&self, user: &UserRef) -> Result<(), Error> {
        self.service()?.create_remember_me_cookie(user)
    }

    fn consume_remember_me_cookie(
        &self,
        remember_me_details: &RememberMeDetails,
    ) -> Result<UserRef, Error> {
        self.service()?
            .consume_remember_me_cookie(remember_me_details)
    }

    fn clear_remember_me_cookie(&self) -> Result<(), Error> {
        self.service()?.clear_remember_me_cookie()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        self.service().ok()?.as_any()
    }
}

/// [`success_handler`], for a remember-me handler.
pub(crate) fn remember_me_handler(
    value: &Value,
    of: fn(&Value) -> Option<Arc<dyn RememberMeHandlerInterface>>,
) -> Option<Arc<dyn RememberMeHandlerInterface>> {
    proxy_or(
        value,
        "Symfony\\Component\\Security\\Http\\RememberMe\\RememberMeHandlerInterface",
        of,
        |lazy| Arc::new(lazy),
    )
}

impl Evaluate for Lazy<dyn Evaluate> {
    fn evaluate(
        &self,
        expression: &symfony_expression_language::expression::Expression,
        values: &PhpArray,
    ) -> Result<Value, symfony_expression_language::syntax_error::Error> {
        self.language()?.evaluate(expression, values)
    }

    fn parse(
        &self,
        expression: &symfony_expression_language::expression::Expression,
        names: &PhpArray,
    ) -> Result<(), symfony_expression_language::syntax_error::Error> {
        self.language()?.parse(expression, names)
    }
}

impl Lazy<dyn Evaluate> {
    fn language(
        &self,
    ) -> Result<&Arc<dyn Evaluate>, symfony_expression_language::syntax_error::Error> {
        self.service().map_err(|e| e.to_thrown().into())
    }
}

impl AccessTokenHandlerInterface for Lazy<dyn AccessTokenHandlerInterface> {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, Error> {
        self.service()?.get_user_badge_from(access_token)
    }
}

/// [`success_handler`], for the access token handlers.
pub(super) fn access_token_handler(
    value: &Value,
    of: fn(&Value) -> Option<Arc<dyn AccessTokenHandlerInterface>>,
) -> Option<Arc<dyn AccessTokenHandlerInterface>> {
    proxy_or(value, super::access_token::HANDLER_INTERFACE, of, |lazy| {
        Arc::new(lazy)
    })
}

/// [`success_handler`], for the security `ExpressionLanguage`.
pub(super) fn expression_language(value: &Value) -> Option<Arc<dyn Evaluate>> {
    proxy_or(
        value,
        symfony_security_core::authorization::expression_language::EXPRESSION_LANGUAGE,
        ExpressionLanguageObject::of,
        |lazy| Arc::new(lazy),
    )
}
