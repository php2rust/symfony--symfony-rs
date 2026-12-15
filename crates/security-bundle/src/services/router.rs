//! The router of the security services (`router.default`), which
//! `HttpUtils` and the `LogoutUrlGenerator` generate and match URLs with,
//! through the router service's own methods (`generate()`, `match()`,
//! `getContext()`), and that `LoginLinkHandler` generates links with.
//!
//! `matchRequest()` is not used: the router is read as a plain URL
//! matcher, so `HttpUtils::checkRequestPath()` matches the path info.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::value::Thrown;
use php_value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_routing::exception::{Class as RoutingClass, Error as RoutingError};
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::Error;
use symfony_security_http::http_utils::{UrlGenerator, UrlMatcher};
use symfony_security_http::login_link::login_link_handler::LoginLinkUrlGenerator;

/// A router service.
pub struct Router(pub Value);

impl Router {
    fn call(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.0.as_object()?.call_method(method, arguments)
    }

    /// `getContext()->$method(...$arguments)`.
    fn context(&self, method: &str, arguments: &[Value]) -> Option<Value> {
        let context = self.call("getContext", &[])?.ok()?;
        context.as_object()?.call_method(method, arguments)?.ok()
    }
}

/// A routing exception thrown by the router's methods.
fn routing_error(thrown: &Thrown) -> RoutingError {
    let class = thrown.class.as_str();
    let short = class.rsplit('\\').next().unwrap_or(class);
    let routing_class = match short {
        "RouteNotFoundException" => RoutingClass::RouteNotFound,
        "MissingMandatoryParametersException" => RoutingClass::MissingMandatoryParameters,
        "InvalidParameterException" => RoutingClass::InvalidParameter,
        "ResourceNotFoundException" => RoutingClass::ResourceNotFound,
        "MethodNotAllowedException" => RoutingClass::MethodNotAllowed,
        "InvalidArgumentException" => RoutingClass::InvalidArgument,
        _ => RoutingClass::Runtime,
    };
    RoutingError::new(routing_class, thrown.message.clone())
}

fn reference_type(reference_type: ReferenceType) -> i64 {
    match reference_type {
        ReferenceType::AbsoluteUrl => 0,
        ReferenceType::AbsolutePath => 1,
        ReferenceType::RelativePath => 2,
        ReferenceType::NetworkPath => 3,
    }
}

impl UrlGenerator for Router {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        let arguments = [
            Value::String(PhpString::from(name)),
            Value::Array(parameters),
            Value::Int(reference_type(reference)),
        ];
        match self.call("generate", &arguments) {
            Some(Ok(url)) => Ok(url.to_php_string().unwrap_or_default()),
            Some(Err(thrown)) => Err(routing_error(&thrown)),
            None => Err(RoutingError::new(
                RoutingClass::Runtime,
                "The router has no generate() method.",
            )),
        }
    }

    fn context_base_url(&self) -> PhpString {
        self.context("getBaseUrl", &[])
            .and_then(|url| url.to_php_string())
            .unwrap_or_default()
    }

    fn set_context_base_url(&self, base_url: &[u8]) {
        let _ = self.context("setBaseUrl", &[Value::String(PhpString::from(base_url))]);
    }
}

impl UrlMatcher for Router {
    fn context_scheme(&self) -> PhpString {
        self.context("getScheme", &[])
            .and_then(|scheme| scheme.to_php_string())
            .unwrap_or_default()
    }

    fn match_request(&self, _request: &mut Request) -> Option<Result<PhpArray, Throwable>> {
        None
    }

    fn match_path(&self, pathinfo: &[u8]) -> Result<PhpArray, Throwable> {
        match self.call("match", &[Value::String(PhpString::from(pathinfo))]) {
            Some(Ok(Value::Array(parameters))) => Ok(parameters),
            Some(Ok(other)) => Err(PhpException::new(
                PhpClass::TypeError,
                format!(
                    "match(): Return value must be of type array, {} returned",
                    other.debug_type()
                ),
            )
            .throwable()),
            Some(Err(thrown)) => Err(Arc::new(Error::thrown(thrown)) as Throwable),
            None => Err(PhpException::new(
                PhpClass::LogicException,
                "The router has no match() method.",
            )
            .throwable()),
        }
    }
}

impl LoginLinkUrlGenerator for Router {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        UrlGenerator::generate(self, name, parameters, reference)
    }

    fn get_context(&self) -> RequestContext {
        self.call("getContext", &[])
            .and_then(Result::ok)
            .and_then(|context| RequestContextObject::of(&context))
            .map_or_default(|context| context.get())
    }

    /// The router's context object takes the values of `context`: the
    /// object stays the one the router shares (`router.request_context`),
    /// as upstream's `setContext()` of the context that `getContext()`
    /// gave puts it back.
    fn set_context(&self, context: RequestContext) {
        if let Some(object) = self
            .call("getContext", &[])
            .and_then(Result::ok)
            .and_then(|object| RequestContextObject::of(&object))
        {
            object.with_mut(|current| *current = context);
        } else {
            let _ = self.call("setContext", &[RequestContextObject::value(context)]);
        }
    }
}
