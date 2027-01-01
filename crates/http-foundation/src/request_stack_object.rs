//! A `RequestStack` as a PHP object: the `request_stack` service a
//! container creates, which the services that take it share. Code in PHP
//! style calls its methods; Rust code gets the stack with
//! [`RequestStackObject::stack`]. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::request_object::{self, RequestObject, thrown, wrong_type};
use crate::request_stack::{RequestHandle, RequestStack};
use crate::session_object::SessionObject;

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

    fn methods(&self) -> Vec<String> {
        [
            "push",
            "pop",
            "getCurrentRequest",
            "getMainRequest",
            "getParentRequest",
            "getSession",
            "resetRequestFormats",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let request =
            |request: Option<RequestHandle>| Ok(request.map_or(Value::Null, RequestObject::value));
        Some(match name.to_ascii_lowercase().as_str() {
            "push" => {
                let argument = arguments.first().unwrap_or(&Value::Null);
                match RequestObject::handle(argument) {
                    Some(request) => {
                        self.0.push(request);
                        Ok(Value::Null)
                    }
                    None => Err(wrong_type(
                        CLASS,
                        "push",
                        ("request", request_object::CLASS),
                        argument,
                    )),
                }
            }
            "pop" => request(self.0.pop()),
            "getcurrentrequest" => request(self.0.get_current_request()),
            "getmainrequest" => request(self.0.get_main_request()),
            "getparentrequest" => request(self.0.get_parent_request()),
            "getsession" => {
                let session = self.0.get_session().map(SessionObject::value);
                session.map_err(|error| thrown(&error))
            }
            "resetrequestformats" => {
                self.0.reset_request_formats();
                Ok(Value::Null)
            }
            _ => return None,
        })
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(CLASS)
    }
}
