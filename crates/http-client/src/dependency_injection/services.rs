//! The run-time services of `HttpClientBundle`'s `http_client.php` and
//! `http_client_debug.php` for a container's class registry (features
//! `dependency-injection` and `data-collector`): the clients as PHP values,
//! and the constructors of the transport (`HttpClient::create()`), the
//! mock transport, the scoped, URI template and traceable decorators and
//! the `data_collector.http_client` collector.
//!
//! A client service is an [`HttpClientObject`] over a [`SharedClient`],
//! which a decorator holds as its inner client. A client knows the client
//! it decorates ([`DynHttpClient::inner_client`]), as PHP's reflection
//! finds it in a property. `HttpClient::create()` gives a
//! `NativeHttpClient` (see [`crate::http_client`]). `setLogger()` on the
//! transport is accepted and the logger is not used: the native client
//! does not log.
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use psr_log::LoggerInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_http_kernel::debug::services::StopwatchObject;
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::services::{
    LATE_COLLECTOR, collector_value_with_methods, register_collector_class,
};

use crate::contracts::{HttpClientInterface, Response, ResponseInterface, ResponseStream};
use crate::data_collector::http_client_data_collector::{HttpClientDataCollector, TracedClient};
use crate::exception::Result as ClientResult;
use crate::http_client::HttpClient;
use crate::mock_http_client::{FactoryItem, MockHttpClient, ResponseFactory, Returned};
use crate::no_private_network_http_client::NoPrivateNetworkHttpClient;
use crate::scoping_http_client::ScopingHttpClient;
use crate::traceable_http_client::{Disabled, TraceableHttpClient};
use crate::uri_template_http_client::UriTemplateHttpClient;

/// `Symfony\Contracts\HttpClient\HttpClientInterface`.
pub const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";
/// `Symfony\Contracts\Service\ResetInterface`.
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";
/// `Symfony\Contracts\Service\ShutdownInterface`.
const SHUTDOWN_INTERFACE: &str = "Symfony\\Contracts\\Service\\ShutdownInterface";
/// The clients that implement `ShutdownInterface`.
const SHUTDOWN_CLIENTS: [&str; 4] = [
    "Symfony\\Component\\HttpClient\\CurlHttpClient",
    "Symfony\\Component\\HttpClient\\DnsResolvingHttpClient",
    NO_PRIVATE_NETWORK_HTTP_CLIENT,
    TRACEABLE_HTTP_CLIENT,
];
/// `HttpClient::class`.
pub const HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\HttpClient";
/// `NativeHttpClient::class`.
pub const NATIVE_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\NativeHttpClient";
/// `MockHttpClient::class`.
pub const MOCK_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\MockHttpClient";
/// `ScopingHttpClient::class`.
pub const SCOPING_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\ScopingHttpClient";
/// `UriTemplateHttpClient::class`.
pub const URI_TEMPLATE_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\UriTemplateHttpClient";
/// `TraceableHttpClient::class`.
pub const TRACEABLE_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\TraceableHttpClient";
/// `NoPrivateNetworkHttpClient::class`.
pub const NO_PRIVATE_NETWORK_HTTP_CLIENT: &str =
    "Symfony\\Component\\HttpClient\\NoPrivateNetworkHttpClient";
/// `HttpClientDataCollector::class`.
pub const HTTP_CLIENT_DATA_COLLECTOR: &str =
    "Symfony\\Component\\HttpClient\\DataCollector\\HttpClientDataCollector";
/// `MockResponse::class`.
pub const MOCK_RESPONSE: &str = "Symfony\\Component\\HttpClient\\Response\\MockResponse";

/// A client as a container service holds it.
pub trait DynHttpClient: Any + Send + Sync {
    /// The client's PHP class.
    fn class(&self) -> &str;

    /// `request($method, $url, $options)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> ClientResult<Response>;

    /// `stream($responses, $timeout)`.
    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream;

    /// `withOptions($options)`.
    ///
    /// # Errors
    ///
    /// What the client throws for the options.
    fn with_options(&self, options: PhpArray) -> ClientResult<SharedClient>;

    /// `reset()`.
    fn reset(&self) {}

    /// `reset(true)`.
    fn shutdown(&self) {
        self.reset();
    }

    /// The client this one decorates, as PHP's reflection finds it in a
    /// property; `None` for a transport.
    fn inner_client(&self) -> Option<SharedClient> {
        None
    }

    /// The client's own default options.
    fn default_options(&self) -> Option<&PhpArray> {
        None
    }

    /// `setLogger($logger)`; the clients other than `CachingHttpClient` do
    /// not log (module documentation) or take their logger in the
    /// constructor.
    fn set_logger(&self, _logger: Arc<dyn LoggerInterface>) {}

    /// The client, for a downcast to its type.
    fn as_any(&self) -> &dyn Any;
}

/// A client shared by the services that hold it (PHP objects are
/// handles).
#[derive(Clone)]
pub struct SharedClient(pub Arc<dyn DynHttpClient>);

impl fmt::Debug for SharedClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SharedClient")
            .field(&self.0.class())
            .finish()
    }
}

impl SharedClient {
    /// `client`, of PHP class `class`, decorating `inner`.
    pub fn new<C: HttpClientInterface + 'static>(
        class: &str,
        client: C,
        inner: Option<Self>,
    ) -> Self {
        Self::of_arc(class, Arc::new(client), inner)
    }

    /// [`Self::new`] over a client that is shared already.
    pub fn of_arc<C: HttpClientInterface + 'static>(
        class: &str,
        client: Arc<C>,
        inner: Option<Self>,
    ) -> Self {
        Self(Arc::new(Typed {
            class: class.to_owned(),
            client,
            inner,
        }))
    }

    /// The PHP class.
    pub fn class(&self) -> &str {
        self.0.class()
    }

    /// The client this one decorates.
    pub fn inner_client(&self) -> Option<Self> {
        self.0.inner_client()
    }

    /// The Rust client, if it is a `C` made by [`Self::new`].
    pub fn downcast<C: HttpClientInterface + 'static>(&self) -> Option<Arc<C>> {
        self.0
            .as_any()
            .downcast_ref::<Typed<C>>()
            .map(|typed| Arc::clone(&typed.client))
    }

    /// The client as a PHP value.
    pub fn to_value(&self) -> Value {
        Value::new_object(HttpClientObject(self.clone()))
    }
}

impl HttpClientInterface for SharedClient {
    fn class_name(&self) -> &str {
        self.class()
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> ClientResult<Response> {
        self.0.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.0.stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> ClientResult<Self> {
        self.0.with_options(options)
    }

    fn default_options(&self) -> Option<&PhpArray> {
        self.0.default_options()
    }

    fn reset(&self) {
        self.0.reset();
    }

    fn shutdown(&self) {
        self.0.shutdown();
    }
}

/// A Rust client with its PHP class.
struct Typed<C> {
    class: String,
    client: Arc<C>,
    inner: Option<SharedClient>,
}

impl<C: HttpClientInterface + 'static> DynHttpClient for Typed<C> {
    fn class(&self) -> &str {
        &self.class
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> ClientResult<Response> {
        self.client.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.client.stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> ClientResult<SharedClient> {
        Ok(SharedClient::new(
            &self.class,
            self.client.with_options(options)?,
            self.inner.clone(),
        ))
    }

    fn reset(&self) {
        self.client.reset();
    }

    fn shutdown(&self) {
        self.client.shutdown();
    }

    fn inner_client(&self) -> Option<SharedClient> {
        self.inner.clone()
    }

    fn default_options(&self) -> Option<&PhpArray> {
        self.client.default_options()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A client service: an `HttpClientInterface` PHP object.
#[derive(Debug, Clone)]
pub struct HttpClientObject(pub SharedClient);

impl HttpClientObject {
    /// The client a PHP value holds.
    pub fn of(value: &Value) -> Option<SharedClient> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| object.0.clone())
    }
}

impl PhpObject for HttpClientObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [self.0.class(), HTTP_CLIENT_INTERFACE, RESET_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
            || (SHUTDOWN_INTERFACE.eq_ignore_ascii_case(class)
                && SHUTDOWN_CLIENTS.contains(&self.0.class()))
    }

    fn methods(&self) -> Vec<String> {
        ["reset", "setLogger", "withOptions"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "reset" => {
                if arguments.first().is_some_and(Value::is_truthy) {
                    self.0.shutdown();
                } else {
                    self.0.reset();
                }
                Ok(Value::Null)
            }
            "setlogger" => {
                if let Some(logger) = arguments.first().and_then(logger_of) {
                    self.0.0.set_logger(logger);
                }
                Ok(Value::Null)
            }
            "withoptions" => {
                let options = arguments
                    .first()
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                HttpClientInterface::with_options(&self.0, options)
                    .map(|client| client.to_value())
                    .map_err(|e| Thrown::new(e.class(), e.to_string(), 0))
            }
            _ => return None,
        })
    }
}

/// A response as a PHP object (a `MockResponse` a factory callable
/// returns, for example).
#[derive(Debug, Clone)]
pub struct ResponseObject {
    class: String,
    /// The response.
    pub response: Response,
}

impl ResponseObject {
    /// `response`, of PHP class `class`, as a PHP value.
    pub fn value(class: &str, response: Response) -> Value {
        Value::new_object(Self {
            class: class.to_owned(),
            response,
        })
    }

    /// The response a PHP value holds.
    pub fn of(value: &Value) -> Option<Response> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.response))
    }
}

impl PhpObject for ResponseObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            self.class.as_str(),
            "Symfony\\Contracts\\HttpClient\\ResponseInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// `$arguments[$i]` or `$arguments[$name]`.
fn argument(arguments: &PhpArray, i: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(i))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

fn type_error(method: &str, position: i64, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {type_name}, {} given",
            given.debug_type()
        ),
    )
}

/// A client's error as a container error.
pub(super) fn client_error(e: &crate::exception::Exception) -> Error {
    Error::new(ErrorKind::Other(e.class()), e.to_string())
}

/// The client argument `$name` at `position` (counted from 1 in messages).
fn client_argument(
    method: &str,
    arguments: &PhpArray,
    position: i64,
    name: &str,
) -> Result<SharedClient> {
    let value = argument(arguments, position, name);
    HttpClientObject::of(&value)
        .ok_or_else(|| type_error(method, position + 1, name, HTTP_CLIENT_INTERFACE, &value))
}

/// An array argument; `[]` when it is missing or `null`.
fn array_argument(arguments: &PhpArray, position: i64, name: &str) -> PhpArray {
    argument(arguments, position, name)
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// `HttpClient::create($defaultOptions, $maxHostConnections,
/// $maxPendingPushes)`.
pub(super) fn http_client_create(arguments: &PhpArray) -> Result<Value> {
    let int = |position, name, default| match argument(arguments, position, name) {
        Value::Int(i) => i,
        _ => default,
    };
    let client = HttpClient::create(
        array_argument(arguments, 0, "defaultOptions"),
        int(1, "maxHostConnections", 6),
        int(2, "maxPendingPushes", 50),
    )
    .map_err(|e| client_error(&e))?;
    Ok(SharedClient::new(NATIVE_HTTP_CLIENT, client, None).to_value())
}

/// The response factory of `MockHttpClient`'s `$responseFactory`: `null`,
/// a response, a list of them, a `\Closure` or a callable object (its
/// `__invoke()`).
fn response_factory(value: Value) -> Result<ResponseFactory> {
    if value.is_null() {
        return Ok(ResponseFactory::None);
    }
    if let Some(response) = ResponseObject::of(&value) {
        return Ok(ResponseFactory::response(FactoryItem::Response(response)));
    }
    if let Value::Array(items) = &value {
        let items: Vec<FactoryItem> = items
            .values()
            .map(|item| {
                ResponseObject::of(item)
                    .map_or_else(|| FactoryItem::Value(item.clone()), FactoryItem::Response)
            })
            .collect();
        return Ok(ResponseFactory::sequence(items));
    }
    if let Some(closure) = Closure::from_value(&value) {
        let closure = closure.clone();
        return Ok(ResponseFactory::callback(move |method, url, options| {
            let returned = closure
                .invoke(&[
                    Value::from(method),
                    Value::from(php2rs_compatibility_tools::value::PhpString::from(url)),
                    Value::Array(options.clone()),
                ])
                .map_err(|e| crate::exception::Exception::transport(e.message()))?;
            Ok(ResponseObject::of(&returned).map_or(Returned::Value(returned), Returned::Response))
        }));
    }
    let callable = value.as_object().is_some_and(|object| {
        object
            .methods()
            .iter()
            .any(|m| m.eq_ignore_ascii_case("__invoke"))
    });
    if !callable {
        return Err(type_error(
            &format!("{MOCK_HTTP_CLIENT}::__construct"),
            1,
            "responseFactory",
            "callable|Symfony\\Contracts\\HttpClient\\ResponseInterface|iterable|null",
            &value,
        ));
    }
    Ok(ResponseFactory::callback(move |method, url, options| {
        let returned = value
            .as_object()
            .and_then(|object| {
                object.call_method(
                    "__invoke",
                    &[
                        Value::from(method),
                        Value::from(php2rs_compatibility_tools::value::PhpString::from(url)),
                        Value::Array(options.clone()),
                    ],
                )
            })
            .unwrap_or(Ok(Value::Null))
            .map_err(|thrown| crate::exception::Exception::transport(thrown.message.to_string()))?;
        Ok(ResponseObject::of(&returned).map_or(Returned::Value(returned), Returned::Response))
    }))
}

/// `new MockHttpClient($responseFactory, $baseUri)`.
fn new_mock_http_client(arguments: &PhpArray) -> Result<Value> {
    let factory = response_factory(argument(arguments, 0, "responseFactory"))?;
    let base_uri = match arguments
        .get(&Key::Int(1))
        .or_else(|| arguments.get(&Key::from("baseUri")))
    {
        None => Some("https://example.com".to_owned()),
        Some(Value::Null) => None,
        Some(value) => value
            .to_php_string()
            .map(|s| s.to_string_lossy().into_owned()),
    };
    let client = MockHttpClient::new(factory, base_uri.as_deref());
    Ok(SharedClient::new(MOCK_HTTP_CLIENT, client, None).to_value())
}

/// `ScopingHttpClient::forBaseUri($client, $baseUri, $defaultOptions,
/// $regexp)`.
fn scoping_for_base_uri(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{SCOPING_HTTP_CLIENT}::forBaseUri");
    let client = client_argument(&method, arguments, 0, "client")?;
    let base_uri = argument(arguments, 1, "baseUri")
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    // `null` is "no pattern", not the empty pattern, which matches each URL
    let regexp = match argument(arguments, 3, "regexp") {
        Value::Null => None,
        regexp => regexp
            .to_php_string()
            .map(|s| s.to_string_lossy().into_owned()),
    };
    let scoping = ScopingHttpClient::for_base_uri(
        client.clone(),
        &base_uri,
        array_argument(arguments, 2, "defaultOptions"),
        regexp,
    )
    .map_err(|e| client_error(&e))?;
    Ok(SharedClient::new(SCOPING_HTTP_CLIENT, scoping, Some(client)).to_value())
}

/// `new UriTemplateHttpClient($client, $expander, $defaultVars)`; an
/// expander closure is called with the URL and the variables.
fn new_uri_template_http_client(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{URI_TEMPLATE_HTTP_CLIENT}::__construct");
    let client = client_argument(&method, arguments, 0, "client")?;
    let expander_value = argument(arguments, 1, "expander");
    let expander: Option<crate::uri_template_http_client::Expander> = if expander_value.is_null() {
        None
    } else {
        if Closure::from_value(&expander_value).is_none() {
            return Err(type_error(
                &method,
                2,
                "expander",
                "?Closure",
                &expander_value,
            ));
        }
        Some(Arc::new(move |url, vars| {
            let Some(closure) = Closure::from_value(&expander_value) else {
                return Ok(url.to_vec());
            };
            let expanded = closure
                .invoke(&[
                    Value::from(php2rs_compatibility_tools::value::PhpString::from(url)),
                    Value::Array(vars.clone()),
                ])
                .map_err(|e| crate::exception::Exception::invalid_argument(e.to_string()))?;
            Ok(expanded
                .to_php_string()
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec()))
        }))
    };
    let decorator = UriTemplateHttpClient::new(
        client.clone(),
        expander,
        array_argument(arguments, 2, "defaultVars"),
    );
    Ok(SharedClient::new(URI_TEMPLATE_HTTP_CLIENT, decorator, Some(client)).to_value())
}

/// The strings of an array.
fn strings(array: &PhpArray) -> Vec<String> {
    array
        .values()
        .filter_map(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
        .collect()
}

/// `new NoPrivateNetworkHttpClient($client, $subnets, $allowList)`.
fn new_no_private_network_http_client(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{NO_PRIVATE_NETWORK_HTTP_CLIENT}::__construct");
    let client = client_argument(&method, arguments, 0, "client")?;
    let subnets = match argument(arguments, 1, "subnets") {
        Value::Null => None,
        Value::Array(subnets) => Some(strings(&subnets)),
        subnet @ Value::String(_) => Some(strings(&PhpArray::list([subnet]))),
        other => {
            return Err(type_error(
                &method,
                2,
                "subnets",
                "array|string|null",
                &other,
            ));
        }
    };
    let allow_list = strings(&array_argument(arguments, 2, "allowList"));
    let subnets: Option<Vec<&str>> = subnets
        .as_ref()
        .map(|subnets| subnets.iter().map(String::as_str).collect());
    let allow_list: Vec<&str> = allow_list.iter().map(String::as_str).collect();
    let decorator =
        NoPrivateNetworkHttpClient::new(client.clone(), subnets.as_deref(), &allow_list);
    Ok(SharedClient::new(NO_PRIVATE_NETWORK_HTTP_CLIENT, decorator, Some(client)).to_value())
}

/// `new TraceableHttpClient($client, $stopwatch, $disabled)`.
fn new_traceable_http_client(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{TRACEABLE_HTTP_CLIENT}::__construct");
    let client = client_argument(&method, arguments, 0, "client")?;
    let stopwatch_value = argument(arguments, 1, "stopwatch");
    let stopwatch = if stopwatch_value.is_null() {
        None
    } else {
        Some(StopwatchObject::of(&stopwatch_value).ok_or_else(|| {
            type_error(
                &method,
                2,
                "stopwatch",
                "?Symfony\\Component\\Stopwatch\\Stopwatch",
                &stopwatch_value,
            )
        })?)
    };
    let disabled_value = argument(arguments, 2, "disabled");
    let disabled: Option<Disabled> = if disabled_value.is_null() {
        None
    } else {
        if Closure::from_value(&disabled_value).is_none() {
            return Err(type_error(
                &method,
                3,
                "disabled",
                "?Closure",
                &disabled_value,
            ));
        }
        Some(Arc::new(move || {
            Closure::from_value(&disabled_value)
                .and_then(|c| c.invoke(&[]).ok())
                .is_some_and(|v| v.is_truthy())
        }))
    };
    let traceable = TraceableHttpClient::new(client.clone(), stopwatch, disabled);
    Ok(SharedClient::new(TRACEABLE_HTTP_CLIENT, traceable, Some(client)).to_value())
}

/// The traced client a `TraceableHttpClient` service is.
fn traced_client_of(value: &Value) -> Option<Arc<dyn TracedClient>> {
    let client = HttpClientObject::of(value)?;
    client
        .downcast::<TraceableHttpClient<SharedClient>>()
        .map(|traceable| traceable as Arc<dyn TracedClient>)
}

/// `new HttpClientDataCollector()`: the service, with
/// `registerClient()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a constructor implementation returns a Result"
)]
fn new_http_client_data_collector(_arguments: &PhpArray) -> Result<Value> {
    Ok(collector_value_with_methods(
        HTTP_CLIENT_DATA_COLLECTOR,
        collector(Box::new(HttpClientDataCollector::new())),
        LATE_COLLECTOR,
        &["registerClient"],
        Arc::new(|name, arguments, collector| {
            if !name.eq_ignore_ascii_case("registerClient") {
                return None;
            }
            let client_name = arguments
                .first()
                .and_then(Value::to_php_string)
                .map_or_default(|s| s.to_string_lossy().into_owned());
            let given = arguments.get(1).cloned().unwrap_or_default();
            let Some(client) = traced_client_of(&given) else {
                return Some(Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{HTTP_CLIENT_DATA_COLLECTOR}::registerClient(): Argument #2 ($client) must be of type {TRACEABLE_HTTP_CLIENT}, {} given",
                        given.debug_type()
                    ),
                    0,
                )));
            };
            if let Some(http_client) = collector
                .as_any_mut()
                .downcast_mut::<HttpClientDataCollector>()
            {
                http_client.register_client(&client_name, client);
            }
            Some(Ok(Value::Null))
        }),
    ))
}

/// Adds `class` to `registry` with `constructor`, keeping what the
/// registry knows of it.
fn add(registry: &mut ClassRegistry, class: &str, constructor: fn(&PhpArray) -> Result<Value>) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Adds the static method `name` of `class` to `registry`, run by
/// `implementation`.
pub(super) fn add_static(
    registry: &mut ClassRegistry,
    class: &str,
    name: &str,
    implementation: fn(&PhpArray) -> Result<Value>,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_method(
            MethodMetadata::public(name)
                .with_static(true)
                .with_implementation(implementation),
        );
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of the clients and of the
/// collector, and the collector class to the profiler storages.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_collector_class(
        HTTP_CLIENT_DATA_COLLECTOR,
        Arc::new(|data| Box::new(HttpClientDataCollector::from_serialized(data))),
    );
    add_static(registry, HTTP_CLIENT, "create", http_client_create);
    add(registry, MOCK_HTTP_CLIENT, new_mock_http_client);
    add_static(
        registry,
        SCOPING_HTTP_CLIENT,
        "forBaseUri",
        scoping_for_base_uri,
    );
    add(
        registry,
        URI_TEMPLATE_HTTP_CLIENT,
        new_uri_template_http_client,
    );
    add(
        registry,
        NO_PRIVATE_NETWORK_HTTP_CLIENT,
        new_no_private_network_http_client,
    );
    add(registry, TRACEABLE_HTTP_CLIENT, new_traceable_http_client);
    add(
        registry,
        HTTP_CLIENT_DATA_COLLECTOR,
        new_http_client_data_collector,
    );
    super::client_services::register_classes(registry);
    #[cfg(feature = "cache")]
    super::caching_services::register_classes(registry);
}

/// A response for tests and fixtures: `new MockResponse($body)` as a PHP
/// value.
pub fn mock_response_value(body: &str) -> Value {
    let response: Arc<dyn ResponseInterface> =
        crate::response::mock_response::MockResponse::new(body, PhpArray::new());
    ResponseObject::value(MOCK_RESPONSE, response)
}
