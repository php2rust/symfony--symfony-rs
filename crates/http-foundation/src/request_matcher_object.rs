//! A request matcher of an application that is a PHP object: a class that
//! implements `RequestMatcherInterface`, whose `matches()` the components
//! call by name.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Object, Thrown, Value};

use crate::request::Request;
use crate::request_matcher_interface::RequestMatcherInterface;
use crate::request_object::RequestObject;
use crate::request_stack::RequestHandle;
use crate::streamed_response::Throwable;

/// `RequestMatcherInterface::class`.
pub const REQUEST_MATCHER_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcherInterface";

/// An object that implements `RequestMatcherInterface`, as a request
/// matcher.
#[derive(Debug)]
pub struct RequestMatcherObject(Object);

impl RequestMatcherObject {
    /// The matcher that `value` holds, when its class implements
    /// `RequestMatcherInterface`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        object
            .instance_of(REQUEST_MATCHER_INTERFACE)
            .then(|| Self(Arc::clone(object)))
    }
}

impl RequestMatcherInterface for RequestMatcherObject {
    /// The object gets the request itself, in a handle of its own for the
    /// time of the call: what it changes stays.
    fn matches(&self, request: &mut Request) -> Result<bool, Throwable> {
        let handle = Handle::new(std::mem::take(request));
        let matches = self.matches_shared(&handle);
        *request = handle.replace(Request::default());
        matches
    }

    fn matches_shared(&self, request: &RequestHandle) -> Result<bool, Throwable> {
        let arguments = [RequestObject::value(request.clone())];
        let matches = self
            .0
            .call_method("matches", &arguments)
            .unwrap_or_else(|| {
                let message = format!("Call to undefined method {}::matches()", self.0.class());
                Err(Thrown::new("Error", message, 0))
            });
        matches
            .map(|matches| matches.is_truthy())
            .map_err(|thrown| Arc::new(thrown) as Throwable)
    }
}
