//! Port of Symfony\Component\Form\NativeRequestHandler.php, in part:
//! `isFileUpload()` and `getUploadFileError()`. `handleRequest()`, which
//! reads PHP's superglobals, is not ported yet and fails.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form NativeRequestHandler.php

use std::any::Any;
use std::sync::{Arc, LazyLock};

use php_value::{Key, Value};

use crate::exception::{Class, Error};
use crate::form_interface::FormRef;
use crate::request_handler_interface::{RequestHandlerInterface, RequestHandlerRef};

/// `NativeRequestHandler`: submits forms from PHP's superglobals.
#[derive(Debug, Default)]
pub struct NativeRequestHandler;

/// `self::$nativeRequestHandler` of `FormConfigBuilder`.
static SHARED: LazyLock<RequestHandlerRef> = LazyLock::new(|| Arc::new(NativeRequestHandler));

/// `$data['error']` when `$data` is an array.
fn error_of(data: &Value) -> Option<&Value> {
    match data {
        Value::Array(array) => array.get(&Key::from_bytes(b"error")),
        _ => None,
    }
}

impl NativeRequestHandler {
    /// The instance that every form config without a request handler
    /// shares.
    pub fn shared() -> RequestHandlerRef {
        Arc::clone(&SHARED)
    }

    /// `getUploadFileError($data)`.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub fn get_upload_file_error(&self, data: &Value) -> Option<i64> {
        match error_of(data) {
            Some(Value::Int(0) | Value::Null) | None => None,
            Some(Value::Int(error)) => Some(*error),
            Some(_) => None,
        }
    }
}

impl RequestHandlerInterface for NativeRequestHandler {
    fn handle_request(&self, form: &FormRef, request: &Value) -> Result<(), Error> {
        if !matches!(request, Value::Null) {
            return Err(Error::unexpected_type(request, "null"));
        }
        let _ = form;
        Err(Error::new(
            Class::Runtime,
            "NativeRequestHandler::handleRequest() is not ported yet.",
        ))
    }

    /// `\is_array($data) && isset($data['error']) && \is_int($data['error'])`.
    fn is_file_upload(&self, data: &Value) -> bool {
        matches!(error_of(data), Some(Value::Int(_)))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
