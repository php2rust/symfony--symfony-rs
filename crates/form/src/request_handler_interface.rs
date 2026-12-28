//! Port of Symfony\Component\Form\RequestHandlerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form RequestHandlerInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::exception::Error;
use crate::form_interface::FormRef;

/// A shared request handler.
pub type RequestHandlerRef = Arc<dyn RequestHandlerInterface>;

/// `RequestHandlerInterface`: submits forms from requests.
pub trait RequestHandlerInterface: Any + Send + Sync {
    /// `handleRequest($form, $request)`.
    ///
    /// # Errors
    ///
    /// What submitting the form throws.
    fn handle_request(&self, form: &FormRef, request: &Value) -> Result<(), Error>;

    /// `isFileUpload($data)`.
    fn is_file_upload(&self, data: &Value) -> bool;

    /// `getUploadFileError($data)`: the upload error code of a file
    /// upload, or `None` when there is no error. A handler without the
    /// method (`method_exists()` is false) gives `None`.
    fn get_upload_file_error(&self, data: &Value) -> Option<i64> {
        let _ = data;
        None
    }

    /// The handler as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}
