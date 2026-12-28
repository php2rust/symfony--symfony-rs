//! PSR-7 messages as PHP objects: what a value resolver gives a controller
//! and what a controller returns are PHP values, and a PSR-7 message there
//! is an object of its implementation's class.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};
use psr_http_message::{
    MESSAGE_INTERFACE, REQUEST_INTERFACE, RESPONSE_INTERFACE, ResponseInterface,
    SERVER_REQUEST_INTERFACE, ServerRequestInterface,
};

/// A PSR-7 implementation's class name (`$message::class`).
pub trait MessageClass {
    /// The class.
    const CLASS: &'static str;
}

impl MessageClass for nyholm_psr7::ServerRequest {
    const CLASS: &'static str = Self::CLASS;
}

impl MessageClass for nyholm_psr7::Response {
    const CLASS: &'static str = Self::CLASS;
}

/// A PSR-7 server request as a PHP object.
#[derive(Clone)]
pub struct ServerRequestObject {
    class: &'static str,
    request: Arc<dyn ServerRequestInterface + Send + Sync>,
}

impl ServerRequestObject {
    /// The object of `request`.
    pub fn new<R>(request: R) -> Self
    where
        R: ServerRequestInterface + MessageClass + Send + Sync + 'static,
    {
        Self {
            class: R::CLASS,
            request: Arc::new(request),
        }
    }

    /// The request.
    pub fn request(&self) -> &(dyn ServerRequestInterface + Send + Sync) {
        self.request.as_ref()
    }
}

impl fmt::Debug for ServerRequestObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerRequestObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PhpObject for ServerRequestObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            self.class,
            SERVER_REQUEST_INTERFACE,
            REQUEST_INTERFACE,
            MESSAGE_INTERFACE,
        ]
        .iter()
        .any(|name| name.eq_ignore_ascii_case(class))
    }
}

/// A PSR-7 response as a PHP object.
#[derive(Clone)]
pub struct ResponseObject {
    class: &'static str,
    response: Arc<dyn ResponseInterface + Send + Sync>,
}

impl ResponseObject {
    /// The object of `response`.
    pub fn new<R>(response: R) -> Self
    where
        R: ResponseInterface + MessageClass + Send + Sync + 'static,
    {
        Self {
            class: R::CLASS,
            response: Arc::new(response),
        }
    }

    /// The response.
    pub fn response(&self) -> &(dyn ResponseInterface + Send + Sync) {
        self.response.as_ref()
    }
}

impl fmt::Debug for ResponseObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResponseObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PhpObject for ResponseObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [self.class, RESPONSE_INTERFACE, MESSAGE_INTERFACE]
            .iter()
            .any(|name| name.eq_ignore_ascii_case(class))
    }
}
