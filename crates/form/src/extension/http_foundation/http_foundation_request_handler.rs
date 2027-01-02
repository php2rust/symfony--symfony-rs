//! Port of Symfony\Component\Form\Extension\HttpFoundation\HttpFoundationRequestHandler.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/HttpFoundation/HttpFoundationRequestHandler.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::uploaded_file::UploadedFile;
use symfony_http_foundation::{file, request_object};

use crate::exception::Error;
use crate::form_interface::FormRef;
use crate::request_handler_interface::RequestHandlerInterface;
use crate::request_handling;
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
        let Some(request) = RequestObject::handle(request) else {
            return Err(Error::unexpected_type(request, request_object::CLASS));
        };

        let name = form.get_name();
        let config = form.get_config();
        let method = config.get_method()?;

        let request_method = request
            .with_mut(symfony_http_foundation::request::Request::get_method)
            .map_err(|error| {
                Error::php(Thrown::new(
                    error.class().name(),
                    error.message().clone(),
                    0,
                ))
            })?;
        if request_method.as_bytes() != method.as_bytes() {
            return Ok(());
        }

        // For request methods that must not have a request body we fetch data
        // from the query string. Otherwise we look for data in the request body.
        let data = if request_handling::reads_query(&method) {
            let query = request.with(|request| request.query().all().clone());
            if name.is_empty() {
                Value::Array(query)
            } else {
                // Don't submit GET requests if the form's name does not exist
                // in the request
                match query.get(&Key::from(name.as_str())) {
                    Some(data) => data.clone(),
                    None => return Ok(()),
                }
            }
        } else {
            if request_handling::post_max_size_exceeded(form, &self.server_params)? {
                return Ok(());
            }

            let body = request.with(|request| {
                let post = request.request();
                let files = request.files();
                if name.is_empty() {
                    Some((
                        Value::Array(post.all().clone()),
                        Value::Array(files.all().clone()),
                    ))
                } else if post.has(&name) || files.has(&name) {
                    let default = if config.get_compound() {
                        Value::Array(PhpArray::new())
                    } else {
                        Value::Null
                    };
                    let params = post
                        .all()
                        .get(&Key::from(name.as_str()))
                        .filter(|value| !matches!(value, Value::Null))
                        .cloned()
                        .unwrap_or_else(|| default.clone());
                    Some((params, files.get(&name, default)))
                } else {
                    None
                }
            });

            // Don't submit the form if it is not present in the request
            let Some((params, files)) = body else {
                return Ok(());
            };
            request_handling::body_data(params, files)
        };

        // Don't auto-submit the form unless at least one field is present.
        if name.is_empty() && !request_handling::nameless_form_in_data(form, &data) {
            return Ok(());
        }

        form.submit(data, method != "PATCH")
    }

    /// `$data instanceof File`.
    fn is_file_upload(&self, data: &Value) -> Result<bool, Error> {
        Ok(data
            .as_object()
            .is_some_and(|object| object.instance_of(file::CLASS)))
    }

    fn get_upload_file_error(&self, data: &Value) -> Result<Option<i64>, Error> {
        let file = data
            .as_object()
            .and_then(|object| object.downcast_ref::<UploadedFile>());
        Ok(file
            .filter(|file| !file.is_valid())
            .map(UploadedFile::get_error))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
