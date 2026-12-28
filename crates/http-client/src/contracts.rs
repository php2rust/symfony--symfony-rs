//! Port of the interfaces of symfony/http-client-contracts:
//! `HttpClientInterface`, `ResponseInterface`, `ChunkInterface` and
//! `ResponseStreamInterface`.
//!
//! They live in this crate rather than in symfony-http-client-contracts
//! because their methods return this crate's [`Exception`]. A response and
//! a chunk are shared handles (`Arc`), as PHP objects are; a stream is an
//! iterator of `(response, chunk)` pairs, which ends after the first
//! error, as PHP's generator does after a throw.
//!
//! Upstream: symfony/http-client-contracts HttpClientInterface.php ResponseInterface.php ChunkInterface.php ResponseStreamInterface.php
//! Upstream: symfony/http-client Response/StreamableInterface.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::exception::Result;
use crate::response::stream_wrapper::ResponseResource;

/// `ResponseInterface`.
pub trait ResponseInterface: Any + Send + Sync + fmt::Debug {
    /// `getStatusCode()`: waits for the response headers.
    fn get_status_code(&self) -> Result<i64>;

    /// `getHeaders($throw)`: header values by lower-case name; with
    /// `throw`, an HTTP exception for a 3xx, 4xx or 5xx status.
    fn get_headers(&self, throw: bool) -> Result<PhpArray>;

    /// `getContent($throw)`: the whole body.
    fn get_content(&self, throw: bool) -> Result<PhpString>;

    /// `toArray($throw)`: the body decoded from JSON.
    fn to_array(&self, throw: bool) -> Result<PhpArray>;

    /// `cancel()`.
    fn cancel(&self);

    /// `getInfo($type)`: one info item, or all of them as an array.
    fn get_info(&self, info_type: Option<&str>) -> Value;

    /// The response as `Any`, to reach its class's own methods.
    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync>;

    /// `$response->__destruct()` called explicitly, as `TraceableResponse`
    /// does when the class has a destructor: what it throws.
    ///
    /// # Errors
    ///
    /// What the destructor throws.
    fn destruct(self: Arc<Self>) -> Result<()> {
        Ok(())
    }

    /// `toStream($throw)` of `StreamableInterface`: `None` when the class
    /// does not implement it.
    fn to_stream(self: Arc<Self>, _throw: bool) -> Option<Result<ResponseResource>> {
        None
    }
}

/// A response handle.
pub type Response = Arc<dyn ResponseInterface>;

/// `ChunkInterface`: a piece of a response as a stream gives it.
pub trait ChunkInterface: Any + Send + Sync + fmt::Debug {
    /// `isTimeout()`.
    fn is_timeout(&self) -> Result<bool>;

    /// `isFirst()`: the headers arrived.
    fn is_first(&self) -> Result<bool>;

    /// `isLast()`: the body is complete.
    fn is_last(&self) -> Result<bool>;

    /// `getInformationalStatus()`: a 1xx status code and its headers.
    fn get_informational_status(&self) -> Result<Option<(i64, PhpArray)>>;

    /// `getContent()`.
    fn get_content(&self) -> Result<PhpString>;

    /// `getOffset()`.
    fn get_offset(&self) -> i64;

    /// `getError()`.
    fn get_error(&self) -> Option<PhpString>;

    /// The chunk as `Any`, to tell its class.
    fn as_any(&self) -> &dyn Any;
}

/// A chunk handle.
pub type Chunk = Arc<dyn ChunkInterface>;

/// `ResponseStreamInterface`: `(response, chunk)` pairs; an error ends it.
pub type ResponseStream = Box<dyn Iterator<Item = Result<(Response, Chunk)>> + Send>;

/// `HttpClientInterface`.
pub trait HttpClientInterface: Send + Sync {
    /// `request($method, $url, $options)`: the response, sent lazily.
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response>;

    /// `stream($responses, $timeout)`.
    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream;

    /// `withOptions($options)`: a copy with other default options.
    fn with_options(&self, options: PhpArray) -> Result<Self>
    where
        Self: Sized;

    /// `get_debug_type($client)`: the name of an anonymous class for a
    /// client that has none.
    #[expect(
        clippy::unnecessary_literal_bound,
        reason = "an implementation can give a name that it holds"
    )]
    fn class_name(&self) -> &str {
        "Symfony\\Contracts\\HttpClient\\HttpClientInterface@anonymous"
    }

    /// The default options (PHP's private `$defaultOptions`), of a client
    /// that has its own, or of the one that a retrying client decorates;
    /// `None` for a client that does not tell them.
    fn default_options(&self) -> Option<&PhpArray> {
        None
    }

    /// `reset()` of `ResetInterface`; nothing for a client that does not
    /// implement it.
    fn reset(&self) {}

    /// `reset(true)` of `ShutdownInterface`: the client won't be used
    /// again; `reset()` for a client that does not implement it.
    fn shutdown(&self) {
        self.reset();
    }
}
