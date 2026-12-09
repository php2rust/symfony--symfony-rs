//! Port of the symfony/http-client component: the request checks every
//! client shares (`HttpClientTrait`), `HttpOptions`, the chunks, the
//! transport response event loop, `MockHttpClient` with `MockResponse` and
//! `JsonMockResponse`, `NativeHttpClient` on PHP's `http://` stream
//! wrapper, and the exceptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod callback;
pub mod chunk;
pub mod contracts;
pub mod exception;
pub mod http_client_trait;
pub mod http_options;
pub mod internal;
pub mod mock_http_client;
pub mod native_http_client;
pub mod response;

pub use contracts::{
    Chunk, ChunkInterface, HttpClientInterface, Response, ResponseInterface, ResponseStream,
};
pub use exception::{Exception, Kind, Result};
pub use http_client_trait::{HttpClientTrait, UrlParts};
pub use http_options::HttpOptions;
pub use mock_http_client::{FactoryItem, MockHttpClient, ResponseFactory, Returned};
pub use native_http_client::NativeHttpClient;
pub use response::{JsonMockResponse, MockBody, MockResponse, NativeResponse};
