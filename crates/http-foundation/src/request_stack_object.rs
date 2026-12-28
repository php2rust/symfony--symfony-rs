//! A `RequestStack` as a PHP object: the `request_stack` service a
//! container creates, which the services that take it share. Requests are
//! not PHP objects in this port yet, so the object has no methods; Rust
//! code gets the stack with [`RequestStackObject::stack`]. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};

use crate::request_stack::RequestStack;

/// `Symfony\Component\HttpFoundation\RequestStack`.
pub const CLASS: &str = "Symfony\\Component\\HttpFoundation\\RequestStack";

/// The `request_stack` service.
#[derive(Debug, Default)]
pub struct RequestStackObject(RequestStack);

impl RequestStackObject {
    /// The object of `stack`, as a value.
    #[must_use]
    pub fn value(stack: RequestStack) -> Value {
        Value::Object(Arc::new(Self(stack)))
    }

    /// The stack of a value that holds a `RequestStackObject`.
    #[must_use]
    pub fn stack(value: &Value) -> Option<RequestStack> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
        any.downcast::<Self>().ok().map(|object| object.0.clone())
    }
}

impl PhpObject for RequestStackObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(CLASS)
    }
}
