//! `AbstractRequestParser`: a trait; a type that implements it is a
//! [`RequestParserInterface`].
//!
//! Upstream: symfony/webhook Client/AbstractRequestParser.php

use std::sync::Arc;

use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::response::Response;

use super::request_parser_interface::{Parsed, RequestParserInterface};
use crate::exception::{Error, Exception, Result};

/// `Symfony\Component\HttpFoundation\Exception\RequestExceptionInterface`.
const REQUEST_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Exception\\RequestExceptionInterface";

/// `abstract class AbstractRequestParser`.
pub trait AbstractRequestParser: Send + Sync {
    /// `getRequestMatcher()`.
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface>;

    /// `doParse($request, $secret)`.
    ///
    /// # Errors
    ///
    /// A `RejectWebhookException`, or what reading the request throws.
    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>>;

    /// `validate($request)`.
    ///
    /// # Errors
    ///
    /// A `RejectWebhookException` when the request does not match.
    fn validate(&self, request: &mut Request) -> Result<()> {
        if !self
            .get_request_matcher()
            .matches(request)
            .map_err(Error::Matcher)?
        {
            return Err(Exception::reject(406, "Request does not match.").into());
        }
        Ok(())
    }

    /// `createSuccessfulResponse($request)`.
    ///
    /// # Errors
    ///
    /// What a new `Response` throws.
    fn create_successful_response(&self, _request: Option<&Request>) -> Result<Response> {
        Ok(Response::new(Some(""), 202, ResponseHeaderBag::empty())?)
    }

    /// `createRejectedResponse($reason, $request)`.
    ///
    /// # Errors
    ///
    /// What a new `Response` throws.
    fn create_rejected_response(
        &self,
        reason: &str,
        _request: Option<&Request>,
    ) -> Result<Response> {
        Ok(Response::new(
            Some(reason),
            406,
            ResponseHeaderBag::empty(),
        )?)
    }
}

impl<T: AbstractRequestParser> RequestParserInterface for T {
    fn parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        self.validate(request)?;

        self.do_parse(request, secret).map_err(|error| match error {
            Error::HttpFoundation(e) if e.is_a(REQUEST_EXCEPTION_INTERFACE) => {
                Exception::reject(406, "Request body is malformed.")
                    .with_previous(Arc::new(e))
                    .into()
            }
            error => error,
        })
    }

    fn create_successful_response(&self, request: Option<&Request>) -> Result<Response> {
        AbstractRequestParser::create_successful_response(self, request)
    }

    fn create_rejected_response(
        &self,
        reason: &str,
        request: Option<&Request>,
    ) -> Result<Response> {
        AbstractRequestParser::create_rejected_response(self, reason, request)
    }
}
