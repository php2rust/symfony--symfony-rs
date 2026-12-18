//! `HttpFoundationFactoryInterface`: PSR-7 objects to `HttpFoundation` ones.
//!
//! Upstream: symfony/psr-http-message-bridge HttpFoundationFactoryInterface.php

use psr_http_message::{ResponseInterface, ServerRequestInterface};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

use crate::error::Result;

/// `HttpFoundationFactoryInterface`.
pub trait HttpFoundationFactoryInterface {
    /// `createRequest($psrRequest, $streamed)`.
    ///
    /// # Errors
    ///
    /// What building the request and moving its uploaded files throw.
    fn create_request(
        &self,
        psr_request: &dyn ServerRequestInterface,
        streamed: bool,
    ) -> Result<Request>;

    /// `createResponse($psrResponse, $streamed)`.
    ///
    /// # Errors
    ///
    /// What building the response throws.
    fn create_response(
        &self,
        psr_response: &dyn ResponseInterface,
        streamed: bool,
    ) -> Result<Response>;
}
