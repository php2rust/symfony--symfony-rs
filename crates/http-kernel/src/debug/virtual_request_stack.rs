//! Port of Symfony\Component\HttpKernel\Debug\VirtualRequestStack.php: a
//! request stack that keeps virtual requests (a `_virtual_type`
//! attribute, as the console profiler's `CliRequest` has) apart from the
//! HTTP requests of the stack it decorates.
//!
//! Upstream extends `RequestStack`; here it is its own type with the same
//! methods. `.virtual_request_stack` stays the decorated stack in the
//! container (`profiler::services`), as the console profiler is not
//! ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Debug/VirtualRequestStack.php

use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};

use crate::exception::{PhpClass, PhpException};

/// `VirtualRequestStack`: the decorated stack for HTTP requests, its own
/// (the parent class's) stack for virtual requests.
#[derive(Debug, Clone)]
pub struct VirtualRequestStack {
    decorated: RequestStack,
    virtual_requests: RequestStack,
}

impl VirtualRequestStack {
    /// `new VirtualRequestStack($decorated)`.
    #[must_use]
    pub fn new(decorated: RequestStack) -> Self {
        Self {
            decorated,
            virtual_requests: RequestStack::default(),
        }
    }

    /// `push($request)`: a virtual request on this stack, an HTTP request
    /// on the decorated one.
    ///
    /// # Errors
    ///
    /// `\LogicException` for a virtual request while the decorated stack
    /// has a request.
    pub fn push(&self, request: RequestHandle) -> Result<(), PhpException> {
        if request.with(|r| r.attributes().has("_virtual_type")) {
            if self.decorated.get_current_request().is_some() {
                return Err(PhpException::new(
                    PhpClass::LogicException,
                    "Cannot mix virtual and HTTP requests.",
                ));
            }
            self.virtual_requests.push(request);
            return Ok(());
        }
        self.decorated.push(request);
        Ok(())
    }

    /// `pop()`: from the decorated stack first.
    pub fn pop(&self) -> Option<RequestHandle> {
        self.decorated.pop().or_else(|| self.virtual_requests.pop())
    }

    /// `getCurrentRequest()`.
    pub fn get_current_request(&self) -> Option<RequestHandle> {
        self.decorated
            .get_current_request()
            .or_else(|| self.virtual_requests.get_current_request())
    }

    /// `getMainRequest()`.
    pub fn get_main_request(&self) -> Option<RequestHandle> {
        self.decorated
            .get_main_request()
            .or_else(|| self.virtual_requests.get_main_request())
    }

    /// `getParentRequest()`.
    pub fn get_parent_request(&self) -> Option<RequestHandle> {
        self.decorated
            .get_parent_request()
            .or_else(|| self.virtual_requests.get_parent_request())
    }
}
