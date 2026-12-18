//! `HttpMessageFactoryInterface`: `HttpFoundation` objects to PSR-7 ones.
//!
//! Upstream: symfony/psr-http-message-bridge HttpMessageFactoryInterface.php

use psr_http_message::{ResponseInterface, ServerRequestInterface};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

use crate::error::Result;

/// `HttpMessageFactoryInterface`.
pub trait HttpMessageFactoryInterface {
    /// The PSR-7 server request type.
    type ServerRequest: ServerRequestInterface;
    /// The PSR-7 response type.
    type Response: ResponseInterface;

    /// `createRequest($symfonyRequest)`.
    ///
    /// # Errors
    ///
    /// What reading the request and building the PSR-7 one throw.
    fn create_request(&self, symfony_request: &mut Request) -> Result<Self::ServerRequest>;

    /// `createResponse($symfonyResponse)`.
    ///
    /// # Errors
    ///
    /// What sending a streamed response and building the PSR-7 one throw.
    fn create_response(&self, symfony_response: &mut Response) -> Result<Self::Response>;
}
