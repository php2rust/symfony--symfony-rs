//! Port of Symfony\Component\HttpFoundation\RequestMatcherInterface.php:
//! what decides whether a rule applies to a request.
//!
//! `matches()` returns PHP's `bool`, or what the request's methods threw
//! (an untrusted host's `SuspiciousOperationException`, for one): request
//! getters cache what they compute, so they take the request mutably.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation RequestMatcherInterface.php

use std::fmt;

use crate::request::Request;
use crate::request_stack::RequestHandle;
use crate::streamed_response::Throwable;

/// `RequestMatcherInterface`.
pub trait RequestMatcherInterface: fmt::Debug + Send + Sync {
    /// `matches($request)`: whether the rule matches the request.
    fn matches(&self, request: &mut Request) -> Result<bool, Throwable>;

    /// `matches($request)` of a request that others share. A matcher of an
    /// application gets the object itself, so that it can also take the
    /// request from the request stack.
    ///
    /// # Errors
    ///
    /// What the matcher throws.
    fn matches_shared(&self, request: &RequestHandle) -> Result<bool, Throwable> {
        request.with_mut(|request| self.matches(request))
    }
}
