//! A `RequestContext` as a PHP object: the `router.request_context`
//! service a container creates, and the context a router and its
//! resetter share. PHP passes objects by handle, so the context is
//! shared and changed in place, behind a lock; a setter returns the same
//! object, as PHP's `$this`. Not upstream's.
//!
//! Upstream: none

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::url_helper::{UrlContext, UrlContextProvider};

use crate::object_arguments::{Parameter, thrown};
use crate::request_context::RequestContext;

/// `Symfony\Component\Routing\RequestContext`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\RequestContext";

/// A shared `RequestContext`.
#[derive(Debug)]
pub struct RequestContextObject {
    context: Handle<RequestContext>,
    this: Weak<Self>,
}

fn bytes(arguments: &[Value], i: usize) -> PhpString {
    arguments
        .get(i)
        .and_then(Value::to_php_string)
        .unwrap_or_default()
}

fn int(arguments: &[Value], i: usize) -> i64 {
    arguments
        .get(i)
        .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
}

impl RequestContextObject {
    /// The context as a shared object.
    pub fn new(context: RequestContext) -> Arc<Self> {
        Self::from_handle(Handle::new(context))
    }

    /// The shared context as an object: changes through either are seen
    /// by both.
    pub fn from_handle(context: Handle<RequestContext>) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            context,
            this: this.clone(),
        })
    }

    /// The shared context.
    pub fn handle(&self) -> Handle<RequestContext> {
        self.context.clone()
    }

    /// The context as a PHP value.
    pub fn value(context: RequestContext) -> Value {
        Value::Object(Self::new(context))
    }

    /// `$value instanceof RequestContext`: the object.
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
        any.downcast::<Self>().ok()
    }

    /// A copy of the context as it is now.
    pub fn get(&self) -> RequestContext {
        self.context.with(Clone::clone)
    }

    /// Runs `f` on the context.
    pub fn with<R>(&self, f: impl FnOnce(&RequestContext) -> R) -> R {
        self.context.with(f)
    }

    /// Runs `f` on the context, to change it.
    pub fn with_mut<R>(&self, f: impl FnOnce(&mut RequestContext) -> R) -> R {
        self.context.with_mut(f)
    }

    /// `$this`.
    fn this(&self) -> Value {
        self.this
            .upgrade()
            .map_or(Value::Null, |this| Value::Object(this))
    }
}

const METHODS: [&str; 22] = [
    "fromRequest",
    "getBaseUrl",
    "setBaseUrl",
    "getPathInfo",
    "setPathInfo",
    "getMethod",
    "setMethod",
    "getHost",
    "setHost",
    "getScheme",
    "setScheme",
    "getHttpPort",
    "setHttpPort",
    "getHttpsPort",
    "setHttpsPort",
    "getQueryString",
    "setQueryString",
    "getParameters",
    "setParameters",
    "getParameter",
    "hasParameter",
    "setParameter",
];

impl PhpObject for RequestContextObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(CLASS)
    }

    fn methods(&self) -> Vec<String> {
        METHODS
            .iter()
            .chain(&["isSecure"])
            .map(|m| (*m).to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        // `Ok(None)`: a setter, which returns `$this`.
        let result = self
            .context
            .with_mut(|context| Self::call(context, name, arguments))?;
        Some(result.map(|value| value.unwrap_or_else(|| self.this())))
    }
}

impl RequestContextObject {
    fn call(
        context: &mut RequestContext,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Option<Value>, Thrown>> {
        let got = |s: &PhpString| Value::String(s.clone());
        let value = match name.to_ascii_lowercase().as_str() {
            "getbaseurl" => got(context.base_url()),
            "getpathinfo" => got(context.path_info()),
            "getmethod" => got(context.method()),
            "gethost" => got(context.host()),
            "getscheme" => got(context.scheme()),
            "gethttpport" => Value::Int(context.http_port()),
            "gethttpsport" => Value::Int(context.https_port()),
            "getquerystring" => got(context.query_string()),
            "getparameters" => Value::Array(context.parameters().clone()),
            "getparameter" => context
                .parameter(bytes(arguments, 0).as_bytes())
                .cloned()
                .unwrap_or_default(),
            "hasparameter" => Value::Bool(context.has_parameter(bytes(arguments, 0).as_bytes())),
            "issecure" => Value::Bool(context.is_secure()),
            setter => {
                match setter {
                    "fromrequest" => {
                        let given = arguments.first().cloned().unwrap_or_default();
                        let Some(request) = RequestObject::handle(&given) else {
                            let parameter = Parameter {
                                class: CLASS,
                                method: "fromRequest",
                                position: 0,
                                name: "request",
                            };
                            let wanted = "Symfony\\Component\\HttpFoundation\\Request";
                            return Some(Err(parameter.wrong_type(wanted, &given)));
                        };
                        let read = request.with_mut(|request| {
                            context
                                .from_request(request)
                                .map(|_| ())
                                .map_err(|error| thrown(&error))
                        });
                        if let Err(thrown) = read {
                            return Some(Err(thrown));
                        }
                    }
                    "setbaseurl" => {
                        context.set_base_url(bytes(arguments, 0));
                    }
                    "setpathinfo" => {
                        context.set_path_info(bytes(arguments, 0));
                    }
                    "setmethod" => {
                        context.set_method(bytes(arguments, 0));
                    }
                    "sethost" => {
                        context.set_host(bytes(arguments, 0));
                    }
                    "setscheme" => {
                        context.set_scheme(bytes(arguments, 0));
                    }
                    "sethttpport" => {
                        context.set_http_port(int(arguments, 0));
                    }
                    "sethttpsport" => {
                        context.set_https_port(int(arguments, 0));
                    }
                    "setquerystring" => {
                        let query = arguments
                            .first()
                            .filter(|v| !v.is_null())
                            .and_then(Value::to_php_string);
                        context.set_query_string(query);
                    }
                    "setparameters" => {
                        let parameters = match arguments.first() {
                            Some(Value::Array(parameters)) => parameters.clone(),
                            other => {
                                return Some(Err(Thrown::new(
                                    "TypeError",
                                    format!(
                                        "{CLASS}::setParameters(): Argument #1 ($parameters) must be of type array, {} given",
                                        other.map_or_else(|| "null".to_owned(), Value::debug_type)
                                    ),
                                    0,
                                )));
                            }
                        };
                        context.set_parameters(parameters);
                    }
                    "setparameter" => {
                        context.set_parameter(
                            bytes(arguments, 0).as_bytes(),
                            arguments.get(1).cloned().unwrap_or_default(),
                        );
                    }
                    _ => return None,
                }
                return Some(Ok(None));
            }
        };
        Some(Ok(Some(value)))
    }
}

impl UrlContextProvider for RequestContextObject {
    /// What `UrlHelper` reads of the context, as it is now (the
    /// `router.request_context` service the router changes).
    fn url_context(&self) -> UrlContext {
        self.with(RequestContext::url_context)
    }
}
