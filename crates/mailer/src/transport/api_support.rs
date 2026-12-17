//! Helpers the API transports of the mailer bridges share: PHP string
//! values for their JSON payloads, PHP truthiness, the attachment fields,
//! and the status code and JSON body of a response with the two errors
//! (`DecodingExceptionInterface`, `TransportExceptionInterface`) each
//! bridge catches.
//!
//! Upstream: none

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_http_client::Response;
use symfony_http_client::exception::Exception;
use symfony_mime::part::DataPart;
use symfony_mime::{Address, Email};

use crate::exception::Result;

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// A PHP string value.
pub fn string(bytes: impl Into<Vec<u8>>) -> Value {
    Value::String(PhpString::from(bytes.into()))
}

/// `(bool) $string`.
#[must_use]
pub fn truthy(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes != b"0"
}

/// `(string) $value`, lossy UTF-8 (`''` for a value with no string form).
#[must_use]
pub fn text(value: &Value) -> String {
    php_value::ops::to_string(value).map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `$array[$key]`, `null` when it is not set.
#[must_use]
pub fn at<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    array.get(&Key::from(key)).unwrap_or(&Value::Null)
}

/// `$value[$key]` of an array value (`null` when it is not set or the
/// value is not an array).
#[must_use]
pub fn get(value: &Value, key: impl Into<Key>) -> &Value {
    match value {
        Value::Array(array) => array.get(&key.into()).unwrap_or(&Value::Null),
        _ => &Value::Null,
    }
}

/// `$address->toString()`.
///
/// # Errors
///
/// When the name cannot be encoded.
pub fn address_string(address: &Address) -> Result<Value> {
    Ok(string(address.to_string()?))
}

/// `array_map(fn ($a) => $a->toString(), $addresses)`.
///
/// # Errors
///
/// When a name cannot be encoded.
pub fn address_strings(addresses: &[Address]) -> Result<Value> {
    let mut list = Vec::new();
    for address in addresses {
        list.push(address_string(address)?);
    }
    Ok(Value::Array(PhpArray::list(list)))
}

/// `$email->getTextBody()` when it is a truthy string.
#[must_use]
pub fn text_body(email: &Email) -> Option<Vec<u8>> {
    email
        .get_text_body()
        .and_then(super::AbstractApiTransport::body_string)
        .filter(|body| truthy(body))
}

/// `$email->getHtmlBody()` when it is a truthy string.
#[must_use]
pub fn html_body(email: &Email) -> Option<Vec<u8>> {
    email
        .get_html_body()
        .and_then(super::AbstractApiTransport::body_string)
        .filter(|body| truthy(body))
}

/// `$attachment->getPreparedHeaders()->getHeaderParameter(
/// 'Content-Disposition', 'filename')`.
///
/// # Errors
///
/// When the headers cannot be prepared.
pub fn attachment_filename(attachment: &DataPart) -> Result<Option<Vec<u8>>> {
    Ok(attachment
        .get_prepared_headers()?
        .get_header_parameter("Content-Disposition", "filename")?)
}

/// `$attachment->getPreparedHeaders()->get('Content-Type')->getBody()`:
/// the media type.
#[must_use]
pub fn attachment_content_type(attachment: &DataPart) -> String {
    attachment.get_content_type()
}

/// `str_replace("\r\n", '', $attachment->bodyToString())`: the base64
/// body on one line.
///
/// # Errors
///
/// When the body cannot be read.
pub fn attachment_body(attachment: &DataPart) -> Result<Vec<u8>> {
    let body = attachment.body_to_string()?;
    let mut out = Vec::with_capacity(body.len());
    let mut i = 0;
    while i < body.len() {
        if body[i..].starts_with(b"\r\n") {
            i += 2;
        } else {
            out.push(body[i]);
            i += 1;
        }
    }
    Ok(out)
}

/// Why a response gave no status code and JSON body.
#[derive(Debug)]
pub enum ResponseError {
    /// `DecodingExceptionInterface`: the body is not JSON.
    Decoding {
        /// `$statusCode`.
        status_code: i64,
        /// `$response->getContent(false)`.
        content: String,
    },
    /// `TransportExceptionInterface`: the server could not be reached.
    Transport(Exception),
}

/// `$statusCode = $response->getStatusCode(); $result =
/// $response->toArray(false);`.
///
/// # Errors
///
/// [`ResponseError`].
pub fn status_and_array(
    response: &Response,
) -> std::result::Result<(i64, PhpArray), ResponseError> {
    let status_code = response
        .get_status_code()
        .map_err(ResponseError::Transport)?;
    match response.to_array(false) {
        Ok(result) => Ok((status_code, result)),
        Err(e) if e.is_a(DECODING) => Err(ResponseError::Decoding {
            status_code,
            content: response
                .get_content(false)
                .map_or_default(|c| c.to_string_lossy().into_owned()),
        }),
        Err(e) => Err(ResponseError::Transport(e)),
    }
}
