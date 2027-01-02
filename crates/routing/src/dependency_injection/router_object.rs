//! The `router.default` service as a PHP object: a [`Router`] behind a
//! lock, with the methods the run-time code calls on it (`warmUp()` from
//! `RouterCacheWarmer`, `getRouteCollection()`, `match()`, `generate()`,
//! the context and options). Not upstream's: PHP objects are their own
//! handles.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_foundation::request_object::{CLASS as REQUEST, RequestObject};

use super::router::{CLASS, Router};
use crate::object_arguments;
use crate::request_context_object::RequestContextObject;
use crate::router::RouterError;
use crate::url_generator::ReferenceType;

const INTERFACES: [&str; 8] = [
    "Symfony\\Component\\Routing\\Router",
    "Symfony\\Component\\Routing\\RouterInterface",
    "Symfony\\Component\\Routing\\Matcher\\UrlMatcherInterface",
    "Symfony\\Component\\Routing\\Matcher\\RequestMatcherInterface",
    "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface",
    "Symfony\\Component\\Routing\\RequestContextAwareInterface",
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface",
    "Symfony\\Contracts\\Service\\ServiceSubscriberInterface",
];

/// A [`Router`] as a PHP object, with its context: the
/// `RequestContext` object it shares with the container's
/// `router.request_context` service (PHP passes it by handle). The
/// router reads the shared context each time it is locked.
#[derive(Debug)]
pub struct RouterObject {
    this: Weak<Self>,
    router: Mutex<Router>,
    context: Mutex<Arc<RequestContextObject>>,
}

fn thrown(error: &RouterError) -> Thrown {
    // with the allowed methods of a `MethodNotAllowedException`
    if let RouterError::Routing(error) = error {
        return object_arguments::thrown(error);
    }
    Thrown::new(
        error.class(),
        String::from_utf8_lossy(error.message()).into_owned(),
        0,
    )
}

fn string(arguments: &[Value], i: usize) -> Vec<u8> {
    arguments
        .get(i)
        .and_then(Value::to_php_string)
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

impl RouterObject {
    /// The router as a PHP value.
    pub fn value(router: Router) -> Value {
        let context = RequestContextObject::new(router.base().context().clone());
        Self::with_context(router, context)
    }

    /// The router as a PHP value, sharing `context`.
    pub fn with_context(router: Router, context: Arc<RequestContextObject>) -> Value {
        let object: Arc<Self> = Arc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            router: Mutex::new(router),
            context: Mutex::new(context),
        });
        Value::Object(object)
    }

    /// `getContext()`: the shared context object.
    pub fn context(&self) -> Arc<RequestContextObject> {
        Arc::clone(&self.context.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// `$value instanceof Router`: the object.
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
        any.downcast::<Self>().ok()
    }

    /// The router, locked, with the shared context as it is now.
    pub fn lock(&self) -> MutexGuard<'_, Router> {
        let context = self.context().get();
        let mut router = self.router.lock().unwrap_or_else(PoisonError::into_inner);
        router.base_mut().set_context(context);
        router
    }
}

/// `matchRequest($request)`.
fn match_request(router: &mut Router, arguments: &[Value]) -> Result<Value, Thrown> {
    let Some(request) = arguments.first().and_then(RequestObject::handle) else {
        let given = arguments
            .first()
            .map_or_else(|| "null".into(), Value::debug_type);
        let message = format!(
            "{CLASS}::matchRequest(): Argument #1 ($request) must be of type {REQUEST}, {given} given"
        );
        return Err(Thrown::new("TypeError", message, 0));
    };
    request
        .with_mut(|request| router.match_request(request))
        .map(Value::Array)
        .map_err(|e| thrown(&e))
}

impl PhpObject for RouterObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || INTERFACES.iter().any(|i| class.eq_ignore_ascii_case(i))
    }

    fn methods(&self) -> Vec<String> {
        [
            "warmUp",
            "getRouteCollection",
            "match",
            "matchRequest",
            "generate",
            "getGenerator",
            "getContext",
            "setContext",
            "getOption",
            "setOption",
            "setConfigCacheFactory",
            "addExpressionLanguageProvider",
            "getSubscribedServices",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let mut router = self.lock();
        Some(match name.to_ascii_lowercase().as_str() {
            "warmup" => {
                let cache_dir = String::from_utf8_lossy(&string(arguments, 0)).into_owned();
                let build_dir = arguments
                    .get(1)
                    .filter(|v| !v.is_null())
                    .map(|_| String::from_utf8_lossy(&string(arguments, 1)).into_owned());
                router
                    .warm_up(&cache_dir, build_dir.as_deref())
                    .map(Value::Array)
                    .map_err(|e| thrown(&e))
            }
            "getroutecollection" => router
                .get_route_collection()
                .map(|c| c.to_value())
                .map_err(|e| thrown(&e)),
            "match" => router
                .match_path(&string(arguments, 0))
                .map(Value::Array)
                .map_err(|e| thrown(&e)),
            "matchrequest" => match_request(&mut router, arguments),
            "generate" => {
                let parameters = match arguments.get(1) {
                    Some(Value::Array(parameters)) => parameters.clone(),
                    _ => PhpArray::new(),
                };
                let reference_type = match arguments
                    .get(2)
                    .map(php2rs_compatibility_tools::value::ops::to_int)
                {
                    Some(0) => ReferenceType::AbsoluteUrl,
                    Some(2) => ReferenceType::RelativePath,
                    Some(3) => ReferenceType::NetworkPath,
                    _ => ReferenceType::AbsolutePath,
                };
                router
                    .generate(&string(arguments, 0), parameters, reference_type)
                    .map(Value::String)
                    .map_err(|e| thrown(&e))
            }
            "getgenerator" => match router.base_mut().get_generator() {
                Ok(generator) => Ok(self.this.upgrade().map_or(Value::Null, |router| {
                    Value::new_object(GeneratorObject {
                        class: generator.class().to_owned(),
                        configurable: generator.as_configurable().is_some(),
                        router,
                    })
                })),
                Err(e) => Err(thrown(&e)),
            },
            "getcontext" => Ok(Value::Object(self.context())),
            "setcontext" => match arguments.first().and_then(RequestContextObject::of) {
                Some(context) => {
                    router.base_mut().set_context(context.get());
                    *self.context.lock().unwrap_or_else(PoisonError::into_inner) = context;
                    Ok(Value::Null)
                }
                None => Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{CLASS}::setContext(): Argument #1 ($context) must be of type Symfony\\Component\\Routing\\RequestContext, {} given",
                        arguments
                            .first()
                            .map_or_else(|| "null".to_owned(), Value::debug_type)
                    ),
                    0,
                )),
            },
            "getoption" => router
                .base()
                .get_option(&string(arguments, 0))
                .cloned()
                .map_err(|e| thrown(&RouterError::Routing(e))),
            "setoption" => router
                .base_mut()
                .set_option(
                    &string(arguments, 0),
                    arguments.get(1).cloned().unwrap_or_default(),
                )
                .map(|()| Value::Null)
                .map_err(|e| thrown(&RouterError::Routing(e))),
            "setconfigcachefactory" => {
                router
                    .base_mut()
                    .set_config_cache_factory(arguments.first().cloned().unwrap_or_default());
                Ok(Value::Null)
            }
            "addexpressionlanguageprovider" => {
                router.base_mut().add_expression_language_provider(
                    arguments.first().cloned().unwrap_or_default(),
                );
                Ok(Value::Null)
            }
            "getsubscribedservices" => Ok(Value::Array(Router::get_subscribed_services())),
            _ => return None,
        })
    }
}

/// `ConfigurableRequirementsInterface`.
const CONFIGURABLE: &str =
    "Symfony\\Component\\Routing\\Generator\\ConfigurableRequirementsInterface";

/// What `getGenerator()` returns: the generator inside the router.
#[derive(Debug)]
struct GeneratorObject {
    class: String,
    configurable: bool,
    router: Arc<RouterObject>,
}

impl PhpObject for GeneratorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case(
                "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface",
            )
            || (self.configurable && class.eq_ignore_ascii_case(CONFIGURABLE))
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        if name == "generate" {
            return self.router.call_method("generate", arguments);
        }

        let mut router = self.router.lock();
        let generator = match router.base_mut().get_generator() {
            Ok(generator) => generator,
            Err(e) => return Some(Err(thrown(&e))),
        };
        let configurable = generator.as_configurable()?;
        match name.as_str() {
            "isstrictrequirements" => Some(Ok(configurable
                .is_strict_requirements()
                .map_or(Value::Null, Value::Bool))),
            "setstrictrequirements" => {
                configurable.set_strict_requirements(match arguments.first() {
                    None | Some(Value::Null) => None,
                    Some(enabled) => Some(enabled.is_truthy()),
                });
                Some(Ok(Value::Null))
            }
            _ => None,
        }
    }
}
