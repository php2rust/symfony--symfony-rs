//! Port of Symfony\Component\Form\Extension\HttpFoundation\HttpFoundationRequestHandler.php,
//! in part: `isFileUpload()` and `getUploadFileError()`.
//! `handleRequest()` is not ported yet and fails.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/HttpFoundation/HttpFoundationRequestHandler.php

use std::any::Any;

use php_value::Value;
use symfony_http_foundation::uploaded_file::UploadedFile;
use symfony_http_foundation::{file, request_object};

use crate::exception::{Class, Error};
use crate::form_interface::FormRef;
use crate::request_handler_interface::RequestHandlerInterface;
use crate::util::server_params::ServerParams;

/// `HttpFoundationRequestHandler`: submits forms from a `Request`.
#[derive(Debug)]
pub struct HttpFoundationRequestHandler {
    server_params: ServerParams,
}

impl Default for HttpFoundationRequestHandler {
    fn default() -> Self {
        Self::new(None)
    }
}

impl HttpFoundationRequestHandler {
    /// `new HttpFoundationRequestHandler($serverParams)`.
    pub fn new(server_params: Option<ServerParams>) -> Self {
        Self {
            server_params: server_params.unwrap_or_else(|| ServerParams::new(None)),
        }
    }

    /// The server parameters.
    pub const fn server_params(&self) -> &ServerParams {
        &self.server_params
    }
}

impl RequestHandlerInterface for HttpFoundationRequestHandler {
    fn handle_request(&self, form: &FormRef, request: &Value) -> Result<(), Error> {
        let is_request = request
            .as_object()
            .is_some_and(|object| object.instance_of(request_object::CLASS));
        if !is_request {
            return Err(Error::unexpected_type(request, request_object::CLASS));
        }
        let _ = form;
        Err(Error::new(
            Class::Runtime,
            "HttpFoundationRequestHandler::handleRequest() is not ported yet.",
        ))
    }

    /// `$data instanceof File`.
    fn is_file_upload(&self, data: &Value) -> bool {
        data.as_object()
            .is_some_and(|object| object.instance_of(file::CLASS))
    }

    fn get_upload_file_error(&self, data: &Value) -> Option<i64> {
        let file = data.as_object()?.downcast_ref::<UploadedFile>()?;
        if file.is_valid() {
            return None;
        }
        Some(file.get_error())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
