//! The run-time constructors of the decorators and helpers that
//! `HttpClientBundle` configures: `ScopingHttpClient`,
//! `ThrottlingHttpClient`, `RetryableHttpClient` with its strategy,
//! `RecorderHttpClient` with its configuration and redactor, the PSR-18
//! and `HTTPlug` clients and the webhook message handler (features
//! `dependency-injection` and `data-collector`).
//!
//! An application's own strategy, redactor or recorder configuration is
//! made a service with [`retry_strategy_value`], [`redactor_value`] or
//! [`recorder_configuration_value`]. The PSR-18 and `HTTPlug` clients make
//! their messages with Nyholm's factory. The factory services that the
//! recipes of nyholm/psr7 and php-http/discovery add are this factory too;
//! another PSR-17 factory service is refused.
//!
//! Upstream: none

use std::any::Any;
use std::sync::Arc;

use nyholm_psr7::Psr17Factory;
use php2rs_compatibility_tools::value::ops::{to_float, to_int};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, string_argument, type_error,
};
use symfony_dependency_injection::class_metadata::{
    ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::exception::{Error, Result};
use symfony_dependency_injection::logger_object::{LOGGER_INTERFACE, logger_of};
use symfony_rate_limiter::service_object::{LIMITER_INTERFACE, LimiterObject};

use super::services::{
    HTTP_CLIENT_INTERFACE, HttpClientObject, ResponseObject, SCOPING_HTTP_CLIENT, SharedClient,
    add_static, client_error, http_client_create,
};
use crate::contracts::Response;
use crate::httplug_client::HttplugClient;
use crate::messenger::{PingWebhookMessage, PingWebhookMessageHandler};
use crate::psr18_client::Psr18Client;
use crate::recorder::redactor::{DefaultRedactor, RedactorInterface};
use crate::recorder::{RecorderConfiguration, RecorderConfigurationInterface};
use crate::recorder_http_client::RecorderHttpClient;
use crate::response::async_response::AsyncResponse;
use crate::response::{CurlResponse, MockResponse};
use crate::retry::generic_retry_strategy::default_retry_status_codes;
use crate::retry::{GenericRetryStrategy, RetryStrategyInterface};
use crate::retryable_http_client::RetryableHttpClient;
use crate::scoping_http_client::ScopingHttpClient;
use crate::throttling_http_client::ThrottlingHttpClient;

/// `ThrottlingHttpClient::class`.
pub const THROTTLING_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\ThrottlingHttpClient";
/// `RetryableHttpClient::class`.
pub const RETRYABLE_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\RetryableHttpClient";
/// `GenericRetryStrategy::class`.
pub const GENERIC_RETRY_STRATEGY: &str =
    "Symfony\\Component\\HttpClient\\Retry\\GenericRetryStrategy";
/// `RetryStrategyInterface::class`.
pub const RETRY_STRATEGY_INTERFACE: &str =
    "Symfony\\Component\\HttpClient\\Retry\\RetryStrategyInterface";
/// `RecorderConfiguration::class`.
pub const RECORDER_CONFIGURATION: &str =
    "Symfony\\Component\\HttpClient\\Recorder\\RecorderConfiguration";
/// `RecorderConfigurationInterface::class`.
pub const RECORDER_CONFIGURATION_INTERFACE: &str =
    "Symfony\\Component\\HttpClient\\Recorder\\RecorderConfigurationInterface";
/// `DefaultRedactor::class`.
pub const DEFAULT_REDACTOR: &str =
    "Symfony\\Component\\HttpClient\\Recorder\\Redactor\\DefaultRedactor";
/// `RedactorInterface::class`.
pub const REDACTOR_INTERFACE: &str =
    "Symfony\\Component\\HttpClient\\Recorder\\Redactor\\RedactorInterface";
/// `Psr18Client::class`.
pub const PSR18_CLIENT: &str = "Symfony\\Component\\HttpClient\\Psr18Client";
/// `HttplugClient::class`.
pub const HTTPLUG_CLIENT: &str = "Symfony\\Component\\HttpClient\\HttplugClient";
/// `Psr\Http\Client\ClientInterface`.
const PSR_CLIENT_INTERFACE: &str = "Psr\\Http\\Client\\ClientInterface";
/// The PSR-17 factory of nyholm/psr7, and that of php-http/discovery, which
/// finds the factory that is installed: Nyholm's.
const PSR17_FACTORIES: [&str; 2] = [
    "Nyholm\\Psr7\\Factory\\Psr17Factory",
    "Http\\Discovery\\Psr17Factory",
];
/// The interfaces of [`PSR17_FACTORIES`].
const PSR17_INTERFACES: [&str; 6] = [
    "Psr\\Http\\Message\\RequestFactoryInterface",
    "Psr\\Http\\Message\\ResponseFactoryInterface",
    "Psr\\Http\\Message\\ServerRequestFactoryInterface",
    "Psr\\Http\\Message\\StreamFactoryInterface",
    "Psr\\Http\\Message\\UploadedFileFactoryInterface",
    "Psr\\Http\\Message\\UriFactoryInterface",
];
/// `Http\Client\HttpAsyncClient`.
const HTTP_ASYNC_CLIENT: &str = "Http\\Client\\HttpAsyncClient";
/// The interfaces of `Psr18Client`.
const PSR18_CLIENT_INTERFACES: [&str; 5] = [
    PSR_CLIENT_INTERFACE,
    "Psr\\Http\\Message\\RequestFactoryInterface",
    "Psr\\Http\\Message\\StreamFactoryInterface",
    "Psr\\Http\\Message\\UriFactoryInterface",
    "Symfony\\Contracts\\Service\\ShutdownInterface",
];
/// The interfaces of `HttplugClient`.
const HTTPLUG_CLIENT_INTERFACES: [&str; 6] = [
    PSR_CLIENT_INTERFACE,
    HTTP_ASYNC_CLIENT,
    "Psr\\Http\\Message\\RequestFactoryInterface",
    "Psr\\Http\\Message\\StreamFactoryInterface",
    "Psr\\Http\\Message\\UriFactoryInterface",
    "Symfony\\Contracts\\Service\\ShutdownInterface",
];
/// `PingWebhookMessageHandler::class`.
pub const PING_WEBHOOK_MESSAGE_HANDLER: &str =
    "Symfony\\Component\\HttpClient\\Messenger\\PingWebhookMessageHandler";
/// `PingWebhookMessage::class`.
pub const PING_WEBHOOK_MESSAGE: &str =
    "Symfony\\Component\\HttpClient\\Messenger\\PingWebhookMessage";

/// The client argument `$name` of the constructor of `class`.
pub(super) fn client_argument(
    class: &str,
    arguments: &PhpArray,
    name: &str,
) -> Result<SharedClient> {
    let value = argument(arguments, 0, name);
    HttpClientObject::of(&value)
        .ok_or_else(|| type_error(class, 0, name, HTTP_CLIENT_INTERFACE, &value))
}

/// An array argument; `[]` when it is missing or `null`.
pub(super) fn array_argument(arguments: &PhpArray, position: i64, name: &str) -> PhpArray {
    argument(arguments, position, name)
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The strings of an array argument.
fn string_list(arguments: &PhpArray, position: i64, name: &str) -> Vec<String> {
    array_argument(arguments, position, name)
        .values()
        .filter_map(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
        .collect()
}

/// `$strings` as the slices a Rust constructor takes.
fn slices(strings: &[String]) -> Vec<&str> {
    strings.iter().map(String::as_str).collect()
}

/// `new ScopingHttpClient($client, $defaultOptionsByRegexp,
/// $defaultRegexp)`.
fn new_scoping_http_client(arguments: &PhpArray) -> Result<Value> {
    let client = client_argument(SCOPING_HTTP_CLIENT, arguments, "client")?;
    let options = array_argument(arguments, 1, "defaultOptionsByRegexp")
        .iter()
        .map(|(regexp, options)| {
            (
                String::from_utf8_lossy(&regexp.bytes()).into_owned(),
                options.as_array().cloned().unwrap_or_default(),
            )
        })
        .collect();
    let scoping = ScopingHttpClient::new(
        client.clone(),
        options,
        string_argument(arguments, 2, "defaultRegexp"),
    )
    .map_err(|e| client_error(&e))?;
    Ok(SharedClient::new(SCOPING_HTTP_CLIENT, scoping, Some(client)).to_value())
}

/// `ScopingHttpClient::forBaseUris($client, $baseUris, $defaultOptions,
/// $regexp)`.
fn scoping_for_base_uris(arguments: &PhpArray) -> Result<Value> {
    let client = client_argument(SCOPING_HTTP_CLIENT, arguments, "client")?;
    let scoping = ScopingHttpClient::for_base_uris(
        client.clone(),
        &slices(&string_list(arguments, 1, "baseUris")),
        array_argument(arguments, 2, "defaultOptions"),
        string_argument(arguments, 3, "regexp"),
    )
    .map_err(|e| client_error(&e))?;
    Ok(SharedClient::new(SCOPING_HTTP_CLIENT, scoping, Some(client)).to_value())
}

/// `new ThrottlingHttpClient($client, $rateLimiter)`.
fn new_throttling_http_client(arguments: &PhpArray) -> Result<Value> {
    let client = client_argument(THROTTLING_HTTP_CLIENT, arguments, "client")?;
    let limiter = argument(arguments, 1, "rateLimiter");
    let limiter = LimiterObject::of(&limiter).ok_or_else(|| {
        type_error(
            THROTTLING_HTTP_CLIENT,
            1,
            "rateLimiter",
            LIMITER_INTERFACE,
            &limiter,
        )
    })?;
    let throttling = ThrottlingHttpClient::new(client.clone(), limiter);
    Ok(SharedClient::new(THROTTLING_HTTP_CLIENT, throttling, Some(client)).to_value())
}

/// A retry strategy as a service of class `class`.
pub fn retry_strategy_value(class: &str, strategy: Arc<dyn RetryStrategyInterface>) -> Value {
    Service::new(class, strategy)
        .implementing(&[RETRY_STRATEGY_INTERFACE])
        .into_value()
}

/// `new GenericRetryStrategy($statusCodes, $delayMs, $multiplier,
/// $maxDelayMs, $jitter)`.
fn new_generic_retry_strategy(arguments: &PhpArray) -> Result<Value> {
    let given = |position, name| match argument(arguments, position, name) {
        Value::Null => None,
        value => Some(value),
    };
    let strategy = match given(0, "statusCodes") {
        None if arguments.is_empty() => GenericRetryStrategy::default(),
        codes => GenericRetryStrategy::new(
            codes
                .and_then(|codes| codes.as_array().cloned())
                .unwrap_or_else(default_retry_status_codes),
            given(1, "delayMs").map_or(1000, |v| to_int(&v)),
            given(2, "multiplier").map_or(2.0, |v| to_float(&v)),
            given(3, "maxDelayMs").map_or(0, |v| to_int(&v)),
            given(4, "jitter").map_or(0.1, |v| to_float(&v)),
        )
        .map_err(|e| client_error(&e))?,
    };
    Ok(retry_strategy_value(
        GENERIC_RETRY_STRATEGY,
        Arc::new(strategy),
    ))
}

/// `new RetryableHttpClient($client, $strategy, $maxRetries, $logger)`.
fn new_retryable_http_client(arguments: &PhpArray) -> Result<Value> {
    let client = client_argument(RETRYABLE_HTTP_CLIENT, arguments, "client")?;
    let strategy = match argument(arguments, 1, "strategy") {
        Value::Null => None,
        value => Some(
            Service::<Arc<dyn RetryStrategyInterface>>::of(&value)
                .cloned()
                .ok_or_else(|| {
                    type_error(
                        RETRYABLE_HTTP_CLIENT,
                        1,
                        "strategy",
                        RETRY_STRATEGY_INTERFACE,
                        &value,
                    )
                })?,
        ),
    };
    let max_retries = match argument(arguments, 2, "maxRetries") {
        Value::Null => 3,
        value => to_int(&value),
    };
    let logger = match argument(arguments, 3, "logger") {
        Value::Null => None,
        value => Some(logger_of(&value).ok_or_else(|| {
            type_error(
                RETRYABLE_HTTP_CLIENT,
                3,
                "logger",
                &format!("?{LOGGER_INTERFACE}"),
                &value,
            )
        })?),
    };
    let retryable = RetryableHttpClient::new(client.clone(), strategy, max_retries, logger);
    Ok(SharedClient::new(RETRYABLE_HTTP_CLIENT, retryable, Some(client)).to_value())
}

/// A recorder configuration as a service of class `class`.
pub fn recorder_configuration_value(
    class: &str,
    configuration: Arc<dyn RecorderConfigurationInterface>,
) -> Value {
    Service::new(class, configuration)
        .implementing(&[RECORDER_CONFIGURATION_INTERFACE])
        .into_value()
}

/// A redactor as a service of class `class`.
pub fn redactor_value(class: &str, redactor: Arc<dyn RedactorInterface>) -> Value {
    Service::new(class, redactor)
        .implementing(&[REDACTOR_INTERFACE])
        .into_value()
}

/// `new RecorderHttpClient($inner, $configuration, $redactor,
/// $defaultOptions)`.
fn new_recorder_http_client(arguments: &PhpArray) -> Result<Value> {
    const CLASS: &str = RecorderHttpClient::<SharedClient>::CLASS;
    let client = client_argument(CLASS, arguments, "inner")?;
    let configuration = match argument(arguments, 1, "configuration") {
        Value::Null => None,
        value => Some(
            Service::<Arc<dyn RecorderConfigurationInterface>>::of(&value)
                .cloned()
                .ok_or_else(|| {
                    type_error(
                        CLASS,
                        1,
                        "configuration",
                        RECORDER_CONFIGURATION_INTERFACE,
                        &value,
                    )
                })?,
        ),
    };
    let redactor = match argument(arguments, 2, "redactor") {
        Value::Null => None,
        value => Some(
            Service::<Arc<dyn RedactorInterface>>::of(&value)
                .cloned()
                .ok_or_else(|| type_error(CLASS, 2, "redactor", REDACTOR_INTERFACE, &value))?,
        ),
    };
    let recorder = RecorderHttpClient::new(
        client.clone(),
        configuration,
        redactor,
        array_argument(arguments, 3, "defaultOptions"),
    )
    .map_err(|e| client_error(&e))?;
    Ok(SharedClient::new(CLASS, recorder, Some(client)).to_value())
}

/// The arguments of `Psr18Client` and `HttplugClient`: the client, by default
/// that of `HttpClient::create()`, and no
/// PSR-17 factory of another class.
fn psr_arguments(class: &str, arguments: &PhpArray) -> Result<SharedClient> {
    for (position, name) in [(1, "responseFactory"), (2, "streamFactory")] {
        let factory = argument(arguments, position, name);
        if !factory.is_null() && Service::<Psr17Factory>::of(&factory).is_none() {
            return Err(Error::logic(format!(
                "A factory of type \"{}\" is not ported: {class} makes its messages with Nyholm's PSR-17 factory.",
                factory.debug_type()
            )));
        }
    }
    if argument(arguments, 0, "client").is_null() {
        let client = http_client_create(&PhpArray::new())?;
        return client_argument(class, &php_array![client], "client");
    }
    client_argument(class, arguments, "client")
}

/// Nyholm's PSR-17 factory as a service of class `class`.
fn psr17_factory(class: &str) -> Value {
    Service::new(class, Psr17Factory)
        .implementing(&PSR17_INTERFACES)
        .into_value()
}

/// The PSR-18 client a container value is.
pub fn psr18_client_of(value: &Value) -> Option<Arc<Psr18Client<SharedClient>>> {
    Service::of(value).cloned()
}

/// The `HTTPlug` client a container value is.
pub fn httplug_client_of(value: &Value) -> Option<Arc<HttplugClient<SharedClient>>> {
    Service::of(value).cloned()
}

/// `$response::class`, of a response that a transport gives.
fn response_class(response: &Response) -> &'static str {
    let response: &dyn Any = response.as_ref();
    if response.is::<MockResponse>() {
        "Symfony\\Component\\HttpClient\\Response\\MockResponse"
    } else if response.is::<CurlResponse>() {
        "Symfony\\Component\\HttpClient\\Response\\CurlResponse"
    } else if response.is::<AsyncResponse>() {
        "Symfony\\Component\\HttpClient\\Response\\AsyncResponse"
    } else {
        "Symfony\\Component\\HttpClient\\Response\\NativeResponse"
    }
}

/// `$handler($message)`.
fn ping_webhook(
    handler: &PingWebhookMessageHandler<SharedClient>,
    arguments: &[Value],
) -> std::result::Result<Value, Thrown> {
    let given = arguments.first().cloned().unwrap_or_default();
    let Some(message) = given
        .as_object()
        .and_then(|object| object.downcast_ref::<PingWebhookMessage>())
    else {
        return Err(Thrown::new(
            "TypeError",
            format!(
                "{PING_WEBHOOK_MESSAGE_HANDLER}::__invoke(): Argument #1 ($message) must be of type {PING_WEBHOOK_MESSAGE}, {} given",
                given.debug_type()
            ),
            0,
        ));
    };
    handler
        .invoke(message)
        .map(|response| ResponseObject::value(response_class(&response), response))
        .map_err(|e| Thrown::new(e.class(), e.to_string(), 0))
}

/// Declares the PSR-18 and `HTTPlug` clients and the PSR-17 factories.
fn register_psr_classes(registry: &mut ClassRegistry) {
    add_class(registry, PSR17_FACTORIES[0], &PSR17_INTERFACES, |_| {
        Ok(psr17_factory(PSR17_FACTORIES[0]))
    });
    add_class(registry, PSR17_FACTORIES[1], &PSR17_INTERFACES, |_| {
        Ok(psr17_factory(PSR17_FACTORIES[1]))
    });
    add_class(registry, PSR18_CLIENT, &[], |arguments| {
        let client = psr_arguments(PSR18_CLIENT, arguments)?;
        Ok(
            Service::new(PSR18_CLIENT, Arc::new(Psr18Client::new(client)))
                .implementing(&PSR18_CLIENT_INTERFACES)
                .into_value(),
        )
    });
    add_class(registry, HTTPLUG_CLIENT, &[], |arguments| {
        let client = psr_arguments(HTTPLUG_CLIENT, arguments)?;
        Ok(
            Service::new(HTTPLUG_CLIENT, Arc::new(HttplugClient::new(client)))
                .implementing(&HTTPLUG_CLIENT_INTERFACES)
                .into_value(),
        )
    });
}

/// Declares the constructors to `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    let client = &[HTTP_CLIENT_INTERFACE][..];
    add_class(
        registry,
        SCOPING_HTTP_CLIENT,
        client,
        new_scoping_http_client,
    );
    add_static(
        registry,
        SCOPING_HTTP_CLIENT,
        "forBaseUris",
        scoping_for_base_uris,
    );
    add_class(
        registry,
        THROTTLING_HTTP_CLIENT,
        client,
        new_throttling_http_client,
    );
    add_class(
        registry,
        RETRYABLE_HTTP_CLIENT,
        client,
        new_retryable_http_client,
    );
    add_class(
        registry,
        GENERIC_RETRY_STRATEGY,
        &[RETRY_STRATEGY_INTERFACE],
        new_generic_retry_strategy,
    );
    add_class(
        registry,
        RECORDER_CONFIGURATION,
        &[RECORDER_CONFIGURATION_INTERFACE],
        |_| {
            Ok(recorder_configuration_value(
                RECORDER_CONFIGURATION,
                Arc::new(RecorderConfiguration::default()),
            ))
        },
    );
    add_class(
        registry,
        DEFAULT_REDACTOR,
        &[REDACTOR_INTERFACE],
        |arguments| {
            let names = string_list(arguments, 0, "names");
            let except = string_list(arguments, 1, "except");
            Ok(redactor_value(
                DEFAULT_REDACTOR,
                Arc::new(DefaultRedactor::new(&slices(&names), &slices(&except))),
            ))
        },
    );
    add_class(
        registry,
        RecorderHttpClient::<SharedClient>::CLASS,
        client,
        new_recorder_http_client,
    );
    register_psr_classes(registry);
    add_class(registry, PING_WEBHOOK_MESSAGE_HANDLER, &[], |arguments| {
        let client = client_argument(PING_WEBHOOK_MESSAGE_HANDLER, arguments, "httpClient")?;
        Ok(Service::new(
            PING_WEBHOOK_MESSAGE_HANDLER,
            PingWebhookMessageHandler::new(client),
        )
        .with_methods(&["__invoke"], |handler, _, arguments| {
            Some(ping_webhook(handler, arguments))
        })
        .into_value())
    });
    if let Some(handler) = registry.class(PING_WEBHOOK_MESSAGE_HANDLER) {
        registry.add_class((*handler).clone().with_method(
            MethodMetadata::public("__invoke").with_parameters(vec![ParameterMetadata::new(
                "message",
                Some(PING_WEBHOOK_MESSAGE),
            )]),
        ));
    }
}
