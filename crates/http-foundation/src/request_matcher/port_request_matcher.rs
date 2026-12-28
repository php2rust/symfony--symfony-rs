//! Port of Symfony\Component\HttpFoundation\RequestMatcher\PortRequestMatcher.php:
//! the port the request was received on, `SERVER_PORT`, is the matcher's.
//! `Request::getPort()` reads the `Host` header, whose port the client
//! chooses: it is asked only without `SERVER_PORT`, or when a trusted
//! proxy sends `X-Forwarded-Port`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation RequestMatcher/PortRequestMatcher.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::ops::to_int;

use crate::request::Request;
use crate::request_matcher_interface::RequestMatcherInterface;
use crate::streamed_response::Throwable;

/// `new PortRequestMatcher($port)`.
#[derive(Debug, Clone)]
pub struct PortRequestMatcher {
    port: i64,
}

impl PortRequestMatcher {
    pub fn new(port: i64) -> Self {
        Self { port }
    }
}

impl RequestMatcherInterface for PortRequestMatcher {
    fn matches(&self, request: &mut Request) -> Result<bool, Throwable> {
        let throwable = |e| -> Throwable { Arc::new(e) };
        let mut port = request.server_mut().get("SERVER_PORT", Value::Null);
        if port.is_null()
            || request.is_from_trusted_proxy().map_err(throwable)?
                && Request::get_trusted_header_set() & Request::HEADER_X_FORWARDED_PORT != 0
                && request.headers().has("X-Forwarded-Port")
        {
            port = request.get_port().map_err(throwable)?;
        }
        Ok(to_int(&port) == self.port)
    }
}
