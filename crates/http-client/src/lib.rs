//! Port of the symfony/http-client component: the request checks every
//! client shares (`HttpClientTrait`), `HttpOptions`, the chunks, the
//! transport response event loop, `MockHttpClient` with `MockResponse` and
//! `JsonMockResponse`, `CachingHttpClient`, `NativeHttpClient` on PHP's `http://` stream
//! wrapper, `ScopingHttpClient`, the `HttpClient` factory, and the
//! exceptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod async_decorator_trait;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod cache_policy;
pub mod caching;
pub mod caching_http_client;
pub mod callback;
pub mod chunk;
pub mod contracts;
pub mod curl_handle;
pub mod curl_http_client;
#[cfg(feature = "data-collector")]
pub mod data_collector;
pub mod decorator_trait;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod dns_resolving_http_client;
pub mod event_source_http_client;
pub mod exception;
pub mod guzzle_http_handler;
pub mod har;
pub mod http_client;
#[cfg(feature = "http-kernel")]
pub mod http_client_kernel;
pub mod http_client_trait;
pub mod http_options;
pub mod httplug_client;
pub mod internal;
pub mod messenger;
pub mod mock_http_client;
pub mod native_http_client;
pub mod no_private_network_http_client;
pub mod psr18_client;
pub mod recorder;
pub mod recorder_http_client;
pub mod response;
pub mod retry;
pub mod retryable_http_client;
pub mod scoping_http_client;
pub mod shared;
pub mod test;
pub mod throttling_http_client;
pub mod traceable_http_client;
pub mod uri_template_http_client;

pub use cache_policy::CachePolicy;
pub use caching_http_client::CachingHttpClient;
pub use contracts::{
    Chunk, ChunkInterface, HttpClientInterface, Response, ResponseInterface, ResponseStream,
};
pub use curl_http_client::CurlHttpClient;
pub use dns_resolving_http_client::{DnsResolver, DnsResolvingHttpClient};
pub use event_source_http_client::EventSourceHttpClient;
pub use exception::{Exception, Kind, Result};
pub use guzzle_http_handler::GuzzleHttpHandler;
pub use har::HarFile;
pub use http_client::HttpClient;
pub use http_client_trait::{HttpClientTrait, UrlParts};
pub use http_options::HttpOptions;
pub use httplug_client::{HttplugClient, HttplugException};
pub use mock_http_client::{FactoryItem, MockHttpClient, ResponseFactory, Returned};
pub use native_http_client::NativeHttpClient;
pub use no_private_network_http_client::NoPrivateNetworkHttpClient;
pub use psr18_client::{Psr18Client, Psr18Exception, Psr18NetworkException, Psr18RequestException};
pub use recorder_http_client::RecorderHttpClient;
pub use response::{CurlResponse, JsonMockResponse, MockBody, MockResponse, NativeResponse};
pub use retryable_http_client::RetryableHttpClient;
pub use scoping_http_client::ScopingHttpClient;
pub use traceable_http_client::TraceableHttpClient;
pub use uri_template_http_client::UriTemplateHttpClient;
