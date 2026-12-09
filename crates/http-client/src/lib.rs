//! Port of the symfony/http-client component: the request checks every
//! client shares (`HttpClientTrait`), `HttpOptions`, the chunked-body
//! decoder and the exceptions that need no response.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod exception;
pub mod http_client_trait;
pub mod http_options;
pub mod internal;

pub use exception::{Exception, Result};
pub use http_client_trait::{HttpClientTrait, UrlParts};
pub use http_options::HttpOptions;
