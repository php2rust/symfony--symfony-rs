//! Port of Symfony\Component\Form\NativeRequestHandler.php.
//!
//! PHP's superglobals (`$_GET`, `$_POST`, `$_FILES`, `$_SERVER`) are
//! symfony-http-foundation's globals.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form NativeRequestHandler.php

use std::any::Any;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::php::with_globals;

use crate::exception::Error;
use crate::form_interface::FormRef;
use crate::request_handler_interface::{RequestHandlerInterface, RequestHandlerRef};
use crate::request_handling;
use crate::util::server_params::ServerParams;

/// The allowed keys of the `$_FILES` array, sorted.
const FILE_KEYS: [&str; 6] = ["error", "full_path", "name", "size", "tmp_name", "type"];

/// `\UPLOAD_ERR_NO_FILE`.
const UPLOAD_ERR_NO_FILE: i64 = 4;

/// `NativeRequestHandler`: submits forms from PHP's superglobals.
#[derive(Debug, Default)]
pub struct NativeRequestHandler {
    server_params: ServerParams,
}

/// `self::$nativeRequestHandler` of `FormConfigBuilder`.
static SHARED: LazyLock<RequestHandlerRef> =
    LazyLock::new(|| Arc::new(NativeRequestHandler::default()));

/// `$data['error']` when `$data` is an array.
fn error_of(data: &Value) -> Option<&Value> {
    match data {
        Value::Array(array) => array.get(&Key::from_bytes(b"error")),
        _ => None,
    }
}

impl NativeRequestHandler {
    /// `new NativeRequestHandler($params)`.
    pub fn new(server_params: Option<ServerParams>) -> Self {
        Self {
            server_params: server_params.unwrap_or_default(),
        }
    }

    /// The instance that every form config without a request handler
    /// shares.
    pub fn shared() -> RequestHandlerRef {
        Arc::clone(&SHARED)
    }
}

impl RequestHandlerInterface for NativeRequestHandler {
    /// `handleRequest($form, $request)`: `$request` must be `null`.
    fn handle_request(&self, form: &FormRef, request: &Value) -> Result<(), Error> {
        if !matches!(request, Value::Null) {
            return Err(Error::unexpected_type(request, "null"));
        }

        let name = form.get_name();
        let config = form.get_config();
        let method = config.get_method()?;

        if method != request_method()? {
            return Ok(());
        }

        // For request methods that must not have a request body we fetch data
        // from the query string. Otherwise we look for data in the request body.
        let data = if request_handling::reads_query(&method) {
            let query = with_globals(|globals| globals.get.clone());
            if name.is_empty() {
                Value::Array(query)
            } else {
                // Don't submit GET requests if the form's name does not exist
                // in the request
                match query.get(&Key::from(name.as_str())) {
                    Some(Value::Null) | None => return Ok(()),
                    Some(data) => data.clone(),
                }
            }
        } else {
            if request_handling::post_max_size_exceeded(form, &self.server_params)? {
                return Ok(());
            }

            let (post, raw_files) =
                with_globals(|globals| (globals.post.clone(), globals.files.clone()));
            let mut fixed_files = PhpArray::new();
            for (file_key, file) in raw_files.iter() {
                fixed_files.insert(
                    file_key.clone(),
                    strip_empty_files(fix_php_files_array(file.clone())),
                );
            }

            let key = Key::from(name.as_str());
            let (params, files) = if name.is_empty() {
                (Value::Array(post), Value::Array(fixed_files))
            } else if post.contains_key(&key) || fixed_files.contains_key(&key) {
                let default = if config.get_compound() {
                    Value::Array(PhpArray::new())
                } else {
                    Value::Null
                };
                let params = post.get(&key).cloned().unwrap_or_else(|| default.clone());
                let files = fixed_files.get(&key).cloned().unwrap_or(default);
                (params, files)
            } else {
                // Don't submit the form if it is not present in the request
                return Ok(());
            };

            request_handling::body_data(params, files)
        };

        // Don't auto-submit the form unless at least one field is present.
        if name.is_empty() && !request_handling::nameless_form_in_data(form, &data) {
            return Ok(());
        }

        let data = match data {
            Value::Array(mut data)
                if data
                    .get(&Key::from("_method"))
                    .is_some_and(|value| matches!(value, Value::String(value) if value.as_bytes() == method.as_bytes()))
                    && !form.has("_method") =>
            {
                data.remove(&Key::from("_method"));
                Value::Array(data)
            }
            data => data,
        };

        form.submit(data, method != "PATCH")
    }

    /// `\is_array($data) && isset($data['error']) && \is_int($data['error'])`.
    fn is_file_upload(&self, data: &Value) -> bool {
        matches!(error_of(data), Some(Value::Int(_)))
    }

    /// `getUploadFileError($data)`.
    fn get_upload_file_error(&self, data: &Value) -> Option<i64> {
        match error_of(data) {
            Some(Value::Int(0) | Value::Null) | None => None,
            Some(Value::Int(error)) => Some(*error),
            Some(_) => None,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `getRequestMethod()`: `$_SERVER['REQUEST_METHOD']`, or the
/// `X-HTTP-Method-Override` header of a `POST` request, upper case.
///
/// # Errors
///
/// When a method is not a string.
fn request_method() -> Result<String, Error> {
    with_globals(|globals| {
        let server_string = |name: &str| match globals.server.get(&Key::from(name)) {
            Some(Value::Null) | None => Ok(None),
            Some(value) => crate::php::string_cast(value)
                .map(|method| Some(method.to_string_lossy().to_ascii_uppercase())),
        };
        let method = server_string("REQUEST_METHOD")?.unwrap_or_else(|| "GET".to_owned());
        if method == "POST"
            && let Some(method) = server_string("HTTP_X_HTTP_METHOD_OVERRIDE")?
        {
            return Ok(method);
        }
        Ok(method)
    })
}

/// The sorted keys of `$data + ['full_path' => null]`, when they are all
/// strings.
fn is_file_keys(data: &PhpArray) -> bool {
    let mut keys: Vec<&[u8]> = Vec::with_capacity(data.len() + 1);
    for key in data.keys() {
        match key {
            Key::Str(key) => keys.push(key.as_bytes()),
            Key::Int(_) => return false,
        }
    }
    if !data.contains_key(&Key::from("full_path")) {
        keys.push(b"full_path");
    }
    keys.sort_unstable();
    keys.len() == FILE_KEYS.len()
        && keys
            .iter()
            .zip(FILE_KEYS)
            .all(|(key, file_key)| *key == file_key.as_bytes())
}

/// `$array[$key]`, or `null`.
fn element(array: &Value, key: &Key) -> Value {
    match array {
        Value::Array(array) => array.get(key).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// `fixPhpFilesArray($data)`: turns the `$_FILES` array of a field with
/// an array-like name ("parent[child]") into the array of a normal field.
fn fix_php_files_array(data: Value) -> Value {
    let Value::Array(array) = &data else {
        return data;
    };

    if !is_file_keys(array) {
        return data;
    }
    let Some(Value::Array(names)) = array.get(&Key::from("name")) else {
        return data;
    };

    let mut files = array.clone();
    for file_key in FILE_KEYS {
        files.remove(&Key::from(file_key));
    }

    let field = |name: &str| array.get(&Key::from(name)).cloned().unwrap_or(Value::Null);
    let (error, kind, tmp_name, size, full_path) = (
        field("error"),
        field("type"),
        field("tmp_name"),
        field("size"),
        field("full_path"),
    );
    for (key, name) in names.iter() {
        let mut file = PhpArray::new();
        file.insert(Key::from("error"), element(&error, key));
        file.insert(Key::from("name"), name.clone());
        file.insert(Key::from("type"), element(&kind, key));
        file.insert(Key::from("tmp_name"), element(&tmp_name, key));
        file.insert(Key::from("size"), element(&size, key));
        let path = element(&full_path, key);
        if !matches!(path, Value::Null) {
            file.insert(Key::from("full_path"), path);
        }
        files.insert(key.clone(), fix_php_files_array(Value::Array(file)));
    }

    Value::Array(files)
}

/// `stripEmptyFiles($data)`: replaces the files that were not uploaded
/// (`UPLOAD_ERR_NO_FILE`) with `null`.
fn strip_empty_files(data: Value) -> Value {
    let Value::Array(array) = data else {
        return data;
    };

    if is_file_keys(&array) {
        if matches!(
            array.get(&Key::from("error")),
            Some(Value::Int(UPLOAD_ERR_NO_FILE))
        ) {
            return Value::Null;
        }
        return Value::Array(array);
    }

    let mut stripped = PhpArray::new();
    for (key, value) in array.iter() {
        stripped.insert(key.clone(), strip_empty_files(value.clone()));
    }
    Value::Array(stripped)
}
