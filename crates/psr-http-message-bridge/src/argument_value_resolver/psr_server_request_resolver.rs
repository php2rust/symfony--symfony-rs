//! `ArgumentValueResolver\PsrServerRequestResolver`: injects the PSR-7
//! request of the current `HttpFoundation` request into a controller
//! argument typed `ServerRequestInterface`, `RequestInterface` or
//! `MessageInterface`.
//!
//! Upstream: symfony/psr-http-message-bridge ArgumentValueResolver/PsrServerRequestResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_http_message::{MESSAGE_INTERFACE, REQUEST_INTERFACE, SERVER_REQUEST_INTERFACE};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::argument_resolver::ValueResolverInterface;
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::exception::Throwable;

use crate::http_message_factory_interface::HttpMessageFactoryInterface;
use crate::message_object::{MessageClass, ServerRequestObject};

/// `PsrServerRequestResolver::class`.
pub const CLASS: &str =
    "Symfony\\Bridge\\PsrHttpMessage\\ArgumentValueResolver\\PsrServerRequestResolver";

const SUPPORTED_TYPES: [&str; 3] = [
    SERVER_REQUEST_INTERFACE,
    REQUEST_INTERFACE,
    MESSAGE_INTERFACE,
];

/// `PsrServerRequestResolver`.
#[derive(Debug, Clone)]
pub struct PsrServerRequestResolver<F> {
    http_message_factory: F,
}

impl<F> PsrServerRequestResolver<F> {
    /// `new PsrServerRequestResolver($httpMessageFactory)`.
    pub const fn new(http_message_factory: F) -> Self {
        Self {
            http_message_factory,
        }
    }
}

impl<F> ValueResolverInterface for PsrServerRequestResolver<F>
where
    F: HttpMessageFactoryInterface + Send + Sync,
    F::ServerRequest: MessageClass + Send + Sync + 'static,
{
    fn class(&self) -> &str {
        CLASS
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        if !SUPPORTED_TYPES.contains(&argument.get_type().unwrap_or("")) {
            return Ok(Vec::new());
        }

        let psr_request = request
            .with_mut(|request| self.http_message_factory.create_request(request))
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(vec![Value::Object(Arc::new(ServerRequestObject::new(
            psr_request,
        )))])
    }
}
