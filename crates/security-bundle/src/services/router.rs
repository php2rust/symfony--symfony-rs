//! The router of the security services (`router.default`), which
//! `HttpUtils` and the `LogoutUrlGenerator` generate and match URLs with,
//! through the router service's own methods (`generate()`, `match()`,
//! `getContext()`), and that `LoginLinkHandler` generates links with.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_routing::exception::{Class as RoutingClass, Error as RoutingError};
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;
use symfony_routing::route_collection::{RouteCollection, RouteCollectionObject};
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::Error;
use symfony_security_http::http_utils::{RouterInterface, UrlGenerator, UrlMatcher};
use symfony_security_http::login_link::login_link_handler::LoginLinkUrlGenerator;

use crate::data_collector::LinkMatcher;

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

impl Router {
    /// The attributes that the method `name` finds.
    fn matched(&self, name: &str, argument: Value) -> Result<PhpArray, Throwable> {
        match self.call(name, &[argument]) {
            Some(Ok(Value::Array(parameters))) => Ok(parameters),
            Some(Ok(other)) => Err(PhpException::new(
                PhpClass::TypeError,
                format!(
                    "{}::{name}(): Return value must be of type array, {} returned",
                    self.0.debug_type(),
                    other.debug_type()
                ),
            )
            .throwable()),
            Some(Err(thrown)) => Err(Arc::new(thrown)),
            None => Err(PhpException::new(
                PhpClass::Error,
                format!("Call to undefined method {}::{name}()", self.0.debug_type()),
            )
            .throwable()),
        }
    }
}

const REQUEST_MATCHER: &str = "Symfony\\Component\\Routing\\Matcher\\RequestMatcherInterface";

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

    fn as_router(&self) -> Option<&dyn RouterInterface> {
        self.0
            .as_object()
            .is_some_and(|router| {
                router.instance_of("Symfony\\Component\\Routing\\RouterInterface")
            })
            .then_some(self)
    }
}

impl RouterInterface for Router {
    fn generate_strictly(
        &self,
        name: &[u8],
        parameters: PhpArray,
    ) -> Result<PhpString, RoutingError> {
        // `$router instanceof Router ? $router->getGenerator() : $router`
        let generator = match self.call("getGenerator", &[]) {
            Some(Ok(generator)) => generator,
            Some(Err(thrown)) => return Err(routing_error(&thrown)),
            None => self.0.clone(),
        };
        let configurable = generator.as_object().filter(|generator| {
            generator.instance_of(
                "Symfony\\Component\\Routing\\Generator\\ConfigurableRequirementsInterface",
            )
        });
        let set = |strict: Value| {
            if let Some(configurable) = configurable {
                let _ = configurable.call_method("setStrictRequirements", &[strict]);
            }
        };
        let strict = configurable
            .and_then(|configurable| configurable.call_method("isStrictRequirements", &[])?.ok())
            .unwrap_or_default();

        set(Value::Bool(true));
        let url = UrlGenerator::generate(self, name, parameters, ReferenceType::AbsolutePath);
        set(strict);
        url
    }

    fn context_parameter(&self, name: &[u8]) -> Option<Value> {
        self.context("getParameter", &[Value::String(PhpString::from(name))])
    }

    fn with_route_collection(
        &self,
        read: &mut dyn FnMut(&RouteCollection),
    ) -> Result<(), Throwable> {
        let routes = match self.call("getRouteCollection", &[]) {
            Some(Ok(routes)) => RouteCollectionObject::of(&routes),
            Some(Err(thrown)) => return Err(Arc::new(Error::thrown(thrown))),
            None => None,
        };
        if let Some(routes) = routes {
            read(&routes.lock());
        }
        Ok(())
    }
}

impl UrlMatcher for Router {
    fn context_scheme(&self) -> PhpString {
        self.context("getScheme", &[])
            .and_then(|scheme| scheme.to_php_string())
            .unwrap_or_default()
    }

    /// The router gets a copy of the request, which it only reads.
    fn match_request(&self, request: &mut Request) -> Option<Result<PhpArray, Throwable>> {
        self.0
            .as_object()
            .filter(|router| router.instance_of(REQUEST_MATCHER))?;
        let request = RequestObject::value(Handle::new(request.clone()));
        Some(self.matched("matchRequest", request))
    }

    fn match_path(&self, pathinfo: &[u8]) -> Result<PhpArray, Throwable> {
        self.matched("match", Value::String(PhpString::from(pathinfo)))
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

/// The exceptions of the Routing component
/// (`Symfony\Component\Routing\Exception\ExceptionInterface`).
const ROUTING_EXCEPTIONS: &str = "Symfony\\Component\\Routing\\Exception\\";

impl LinkMatcher for Router {
    fn get_context(&self) -> RequestContext {
        LoginLinkUrlGenerator::get_context(self)
    }

    fn set_context(&self, context: RequestContext) {
        LoginLinkUrlGenerator::set_context(self, context);
    }

    fn match_path(&self, path_info: &[u8]) -> Result<bool, Throwable> {
        match self.call("match", &[Value::String(PhpString::from(path_info))]) {
            Some(Ok(_)) => Ok(true),
            Some(Err(thrown)) if thrown.class.starts_with(ROUTING_EXCEPTIONS) => Ok(false),
            Some(Err(thrown)) => Err(Arc::new(Error::thrown(thrown)) as Throwable),
            None => Ok(false),
        }
    }
}
