//! A client and a response as code outside this crate shares them: a
//! client behind `Arc<dyn HttpClientInterface>` that the decorating
//! clients can wrap, a shared client that keeps `withOptions()`
//! ([`ConfigurableClient`]), and a response as the PHP object that an exception
//! holds (`ProviderException::getResponse()` of the translation
//! providers).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Result};

/// A shared client, as a sized client the decorators take
/// (`new RetryableHttpClient($client)`).
#[derive(Clone)]
pub struct DynClient(pub Arc<dyn HttpClientInterface>);

impl HttpClientInterface for DynClient {
    fn class_name(&self) -> &str {
        self.0.class_name()
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.0.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.0.stream(responses, timeout)
    }

    /// `withOptions()` needs the client's own type, which a shared client
    /// does not keep: a `LogicException`.
    fn with_options(&self, _options: PhpArray) -> Result<Self> {
        Err(Exception::other(
            "LogicException",
            "withOptions() is not available on a shared client.",
        ))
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

/// A shared client whose `withOptions()` works: any client type, behind
/// `Arc<dyn ConfigurableClient>`, gives a shared copy with other default
/// options (`$this->client->withOptions([...])` on an injected client).
/// The copy upcasts to `Arc<dyn HttpClientInterface>`.
pub trait ConfigurableClient: HttpClientInterface {
    /// `withOptions($options)`, as a shared client.
    ///
    /// # Errors
    ///
    /// What the client's `withOptions()` raises.
    fn with_options_shared(&self, options: PhpArray) -> Result<Arc<dyn ConfigurableClient>>;
}

impl<C: HttpClientInterface + 'static> ConfigurableClient for C {
    fn with_options_shared(&self, options: PhpArray) -> Result<Arc<dyn ConfigurableClient>> {
        Ok(Arc::new(self.with_options(options)?))
    }
}

/// A response as a PHP object of class `ResponseInterface`, with the
/// methods code reads from it: `getInfo()`, `getStatusCode()`,
/// `getHeaders()` and `getContent()`.
#[derive(Debug, Clone)]
pub struct ResponseValue(pub Response);

impl ResponseValue {
    /// `response` as a PHP object.
    pub fn object(response: Response) -> php2rs_compatibility_tools::value::Object {
        Arc::new(Self(response))
    }

    /// The response a PHP object holds, if it is one of these.
    pub fn of(object: &php2rs_compatibility_tools::value::Object) -> Option<Response> {
        object
            .downcast_ref::<Self>()
            .map(|value| Arc::clone(&value.0))
    }
}

const RESPONSE_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\ResponseInterface";

impl PhpObject for ResponseValue {
    fn class(&self) -> &str {
        RESPONSE_INTERFACE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(RESPONSE_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        ["getInfo", "getStatusCode", "getHeaders", "getContent"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let throw = || arguments.first().is_none_or(Value::is_truthy);
        Some(match name.to_ascii_lowercase().as_str() {
            "getinfo" => {
                let info_type = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map(|info| String::from_utf8_lossy(info.as_bytes()).into_owned());
                Ok(self.0.get_info(info_type.as_deref()))
            }
            "getstatuscode" => self
                .0
                .get_status_code()
                .map(Value::Int)
                .map_err(|e| e.to_thrown()),
            "getheaders" => self
                .0
                .get_headers(throw())
                .map(Value::Array)
                .map_err(|e| e.to_thrown()),
            "getcontent" => self
                .0
                .get_content(throw())
                .map(Value::String)
                .map_err(|e| e.to_thrown()),
            _ => return None,
        })
    }
}
