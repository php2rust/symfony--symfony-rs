//! The steps of `handleRequest()` that `NativeRequestHandler` and
//! `HttpFoundationRequestHandler` share: upstream repeats them in both
//! classes.
//!
//! Upstream: none

use php_value::{Key, PhpArray, Value};
use symfony_translation_contracts::strtr;

use crate::callable::Callable;
use crate::exception::Error;
use crate::form_error::FormError;
use crate::form_interface::FormRef;
use crate::missing_data_handler::MissingDataHandler;
use crate::util::form_util::FormUtil;
use crate::util::server_params::ServerParams;

/// `'GET' === $method || 'HEAD' === $method || 'TRACE' === $method`: a
/// method whose request has no body, so the data is the query string.
pub(crate) fn reads_query(method: &str) -> bool {
    matches!(method, "GET" | "HEAD" | "TRACE")
}

/// `$query[$name] ?? $missingData`, then the missing data handler: the
/// data of a named form in a request without a body, or `None` when the
/// form's name is not in the query.
pub(crate) fn query_data(form: &FormRef, query: &PhpArray) -> Option<Value> {
    let name = form.get_name();
    if name.is_empty() {
        return Some(Value::Array(query.clone()));
    }
    // Don't submit GET requests if the form's name does not exist
    // in the request
    let query_data = query
        .get(&Key::from(name.as_str()))
        .filter(|value| !matches!(value, Value::Null))?
        .clone();
    MissingDataHandler::handle(form, Some(query_data))
}

/// The `post_max_size` check: when the uploaded size was too large, the
/// form is submitted without clearing its default values and gets an
/// error. True when that happened.
///
/// # Errors
///
/// What submitting the form throws.
pub(crate) fn post_max_size_exceeded(
    form: &FormRef,
    server_params: &ServerParams,
) -> Result<bool, Error> {
    // Mark the form with an error if the uploaded size was too large
    // This is done here and not in FormValidator because $_POST is
    // empty when that error occurs. Hence the form is never submitted.
    if !server_params.has_post_max_size_been_exceeded() {
        return Ok(false);
    }

    // Submit the form, but don't clear the default values
    form.submit(Value::Null, false)?;

    let message = form
        .get_config()
        .get_option("upload_max_size_message", Value::Null);
    let message_template = match Callable::from_value(&message) {
        Some(callable) => callable.call(&[])?,
        None => message,
    };
    let message_template = crate::php::string_cast(&message_template)?;
    let mut message_parameters = PhpArray::new();
    message_parameters.insert(
        Key::from("{{ max }}"),
        Value::String(server_params.get_normalized_ini_post_max_size()),
    );

    let message = strtr(message_template.as_bytes(), &message_parameters).map_err(Error::php)?;
    form.add_error(FormError::new(
        message.to_string_lossy().into_owned(),
        Some(&message_template.to_string_lossy()),
        message_parameters,
        None,
        Value::Null,
    ))?;
    Ok(true)
}

/// The body's parameters after the missing data handler, merged with the
/// files: `None` when the form is not in the request.
pub(crate) fn body_data(
    form: &FormRef,
    method: &str,
    params: Option<Value>,
    files: Value,
) -> Option<Value> {
    // Don't submit the form if it is not present in the request
    let params = params?;

    let params = if method == "PATCH" {
        params
    } else {
        MissingDataHandler::handle(form, Some(params.clone())).unwrap_or(params)
    };

    Some(match (&params, &files) {
        (Value::Array(params), Value::Array(files)) => {
            Value::Array(FormUtil::merge_params_and_files(params, files))
        }
        _ if params.is_truthy() => params,
        _ => files,
    })
}

/// Whether a form without a name is submitted: at least one of its
/// fields must be in the data.
pub(crate) fn nameless_form_in_data(form: &FormRef, data: &Value) -> bool {
    let Value::Array(data) = data else {
        return false;
    };
    form.all()
        .iter()
        .any(|(name, _)| data.contains_key(&Key::from(name.as_str())))
}
