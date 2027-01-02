//! Request handlers as PHP objects, and those of an application's own
//! classes.
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use super::{Arguments, Called, call_own, is_one_of, type_error};
use crate::exception::Error;
use crate::extension::http_foundation::http_foundation_request_handler::HttpFoundationRequestHandler;
use crate::form_interface::{FormRef, form_object, form_of};
use crate::request_handler_interface::{RequestHandlerInterface, RequestHandlerRef};

/// `RequestHandlerInterface::class`.
pub const INTERFACE: &str = "Symfony\\Component\\Form\\RequestHandlerInterface";
/// `HttpFoundationRequestHandler::class`.
const HTTP_FOUNDATION: &str =
    "Symfony\\Component\\Form\\Extension\\HttpFoundation\\HttpFoundationRequestHandler";
/// `NativeRequestHandler::class`.
const NATIVE: &str = "Symfony\\Component\\Form\\NativeRequestHandler";

/// A request handler of this port as a PHP object.
#[derive(Clone)]
struct HandlerObject {
    class: &'static str,
    handler: RequestHandlerRef,
}

impl fmt::Debug for HandlerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HandlerObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PhpObject for HandlerObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        ["handleRequest", "isFileUpload", "getUploadFileError"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Called {
        let arguments = Arguments(arguments);
        let first = arguments.get(0);
        let given = match name.to_ascii_lowercase().as_str() {
            "handlerequest" => {
                let Some(form) = form_of(&first) else {
                    return Some(Err(type_error(
                        &format!("{}::handleRequest", self.class),
                        (0, "form"),
                        "Symfony\\Component\\Form\\FormInterface",
                        &first,
                    )));
                };
                self.handler
                    .handle_request(&form, &arguments.get(1))
                    .map(|()| Value::Null)
            }
            "isfileupload" => self.handler.is_file_upload(&first).map(Value::from),
            "getuploadfileerror" => self
                .handler
                .get_upload_file_error(&first)
                .map(|error| error.map_or(Value::Null, Value::from)),
            _ => return None,
        };
        Some(given.map_err(|error| error.to_thrown()))
    }
}

/// `handler` as a PHP value. One of an application is the object that the
/// application made.
pub fn request_handler_value(handler: &RequestHandlerRef) -> Value {
    let any = handler.as_any();
    if let Some(own) = any.downcast_ref::<OwnRequestHandler>() {
        return Value::Object(own.0.clone());
    }
    let class = if any.is::<HttpFoundationRequestHandler>() {
        HTTP_FOUNDATION
    } else {
        NATIVE
    };
    Value::new_object(HandlerObject {
        class,
        handler: Arc::clone(handler),
    })
}

/// The request handler that a PHP value holds, or the object of an
/// application's own class.
pub fn request_handler_of(value: &Value) -> Option<RequestHandlerRef> {
    let object = value.as_object()?;
    if let Some(object) = object.downcast_ref::<HandlerObject>() {
        return Some(Arc::clone(&object.handler));
    }
    object
        .instance_of(INTERFACE)
        .then(|| Arc::new(OwnRequestHandler(object.clone())) as RequestHandlerRef)
}

/// A request handler of an application's own class.
struct OwnRequestHandler(Object);

impl OwnRequestHandler {
    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, Error> {
        call_own(&self.0, method, arguments)?.ok_or_else(|| {
            let message = format!("Call to undefined method {}::{method}()", self.0.class());
            Error::from(Thrown::new("Error", message, 0))
        })
    }
}

impl RequestHandlerInterface for OwnRequestHandler {
    fn handle_request(&self, form: &FormRef, request: &Value) -> Result<(), Error> {
        self.call("handleRequest", &[form_object(form), request.clone()])
            .map(drop)
    }

    fn is_file_upload(&self, data: &Value) -> Result<bool, Error> {
        self.call("isFileUpload", std::slice::from_ref(data))
            .map(|is_upload| is_upload.is_truthy())
    }

    fn get_upload_file_error(&self, data: &Value) -> Result<Option<i64>, Error> {
        let error = call_own(&self.0, "getUploadFileError", std::slice::from_ref(data))?;
        Ok(match error {
            Some(Value::Int(error)) => Some(error),
            _ => None,
        })
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
