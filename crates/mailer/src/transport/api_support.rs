//! Helpers the API transports of the mailer bridges share: PHP string
//! values for their JSON payloads, PHP truthiness, the attachment fields,
//! and the status code and JSON body of a response with the two errors
//! (`DecodingExceptionInterface`, `TransportExceptionInterface`) each
//! bridge catches.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::stream::fopen;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, json};
use symfony_http_client::Response;
use symfony_http_client::exception::Exception;
use symfony_mime::header::{HeaderBody, Headers};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

use crate::exception::{Class, Error, Result};
use crate::header::TrackingHeader;
use crate::transport::AbstractHttpTransport;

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
    php2rs_compatibility_tools::value::ops::to_string(value)
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `preg_replace('/(\.\d{6})\d+/', '$1', $timestamp)`: a provider can send
/// more than the 6 fraction digits that PHP parses.
#[must_use]
pub fn truncate_fraction(timestamp: &str) -> String {
    let mut digits = None;
    timestamp
        .chars()
        .filter(|c| {
            digits = match (c, digits) {
                ('.', _) => Some(0),
                (c, Some(digits)) if c.is_ascii_digit() => Some(digits + 1),
                _ => None,
            };
            digits.is_none_or(|digits| digits <= 6)
        })
        .collect()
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

/// `json_encode($array, \JSON_THROW_ON_ERROR)`.
///
/// # Errors
///
/// The `\JsonException`, or what a value's `jsonSerialize()` throws.
pub fn json_or_throw(array: &PhpArray) -> Result<String> {
    match json::encode(&Value::Array(array.clone()), json::JSON_THROW_ON_ERROR, 512) {
        Ok(encoded) => Ok(encoded.json.unwrap_or_default()),
        Err(json::EncodeFailure::Json { error, .. }) => Err(Error::new(
            Class::Other(
                ["JsonException", "Exception", "Throwable"]
                    .map(str::to_owned)
                    .to_vec(),
            ),
            error.message(),
        )),
        Err(json::EncodeFailure::Thrown(thrown)) => Err(Error::new(
            Class::Other(vec![thrown.class.clone()]),
            thrown.message.to_string_lossy(),
        )),
    }
}

/// `$email->getTextBody()` when it is not empty.
#[must_use]
pub fn text_body(email: &Email) -> Option<Vec<u8>> {
    email
        .get_text_body()
        .and_then(super::AbstractApiTransport::body_string)
        .filter(|body| !body.is_empty())
}

/// `$email->getHtmlBody()` when it is not empty.
#[must_use]
pub fn html_body(email: &Email) -> Option<Vec<u8>> {
    email
        .get_html_body()
        .and_then(super::AbstractApiTransport::body_string)
        .filter(|body| !body.is_empty())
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

/// `base64_encode($attachment->getBody())`.
///
/// # Errors
///
/// When the body cannot be read.
pub fn attachment_base64(attachment: &DataPart) -> Result<Value> {
    Ok(string(php2rs_compatibility_tools::value::base64::encode(
        &attachment.get_body()?,
    )))
}

/// `'inline' === $attachment->getPreparedHeaders()
/// ->getHeaderBody('Content-Disposition')`.
///
/// # Errors
///
/// When the headers cannot be prepared.
pub fn is_inline(attachment: &DataPart) -> Result<bool> {
    Ok(matches!(
        attachment
            .get_prepared_headers()?
            .get_header_body("Content-Disposition"),
        Some(HeaderBody::Text(disposition)) if disposition == b"inline"
    ))
}

/// The `contentId` of an inline attachment: the file name when the
/// attachment has no content id and the name has the form of one
/// (`/^[\w-]+([.@][\w-]+)*$/D`), else `$attachment->getContentId()`.
///
/// # Errors
///
/// When the headers cannot be prepared or no content id can be made.
pub fn inline_content_id(attachment: &DataPart) -> Result<Vec<u8>> {
    if !attachment.has_content_id()
        && let Some(filename) = attachment_filename(attachment)?
        && is_content_id(&filename)
    {
        return Ok(filename);
    }
    Ok(attachment.get_content_id()?.into_bytes())
}

/// `preg_match('/^[\w-]+([.@][\w-]+)*$/D', $filename)`.
fn is_content_id(filename: &[u8]) -> bool {
    filename
        .split(|byte| matches!(byte, b'.' | b'@'))
        .all(|word| {
            !word.is_empty()
                && word
                    .iter()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        })
}

/// A body as `getTextBody()` and `getHtmlBody()` give it to a payload: a
/// string, or a resource, which the JSON encoding of the request then
/// refuses.
#[must_use]
pub fn body_value(body: &Body) -> Value {
    match body {
        Body::String(body) => string(body.clone()),
        Body::Stream(_) | Body::File(_) => fopen(b"php://memory", b"r")
            .ok()
            .flatten()
            .map_or(Value::Null, Value::Resource),
    }
}

/// `$payload['headers'][$header->getName()] = $header->getBodyAsString()`
/// for the headers whose lower-case name is not one of `skipped`.
///
/// # Errors
///
/// When a header cannot be rendered.
pub fn add_custom_headers(
    custom: &mut PhpArray,
    headers: &Headers,
    skipped: &[&str],
) -> Result<()> {
    for (name, header) in headers.all() {
        if !skipped.contains(&name) {
            custom.insert(header.get_name(), string(header.get_body_as_string()?));
        }
    }
    Ok(())
}

/// `($this->host ?: $default).($this->port ? ':'.$this->port : '')`.
#[must_use]
pub fn endpoint(http: &AbstractHttpTransport, default: &str) -> String {
    let host = http
        .host()
        .filter(|host| truthy(host.as_bytes()))
        .unwrap_or_else(|| default.to_owned());
    match http.port() {
        Some(port) if port != 0 => format!("{host}:{port}"),
        _ => host,
    }
}

/// The status code and JSON body of the response of `$server`.
///
/// # Errors
///
/// The `HttpTransportException` "Unable to send an email: ..." for a body
/// that is not JSON, and "Could not reach the remote ... server.".
pub fn decode_response(response: Response, server: &str) -> Result<(Response, i64, PhpArray)> {
    match status_and_array(&response) {
        Ok((status_code, result)) => Ok((response, status_code, result)),
        Err(ResponseError::Decoding {
            status_code,
            content,
        }) => Err(Error::http_transport(
            format!("Unable to send an email: {content} (code {status_code})."),
            response,
        )),
        Err(ResponseError::Transport(e)) => Err(Error::http_transport(
            format!("Could not reach the remote {server} server."),
            response,
        )
        .with_previous(Arc::new(e))),
    }
}

/// `$response->getContent(false)`, as text.
///
/// # Errors
///
/// When the body cannot be read.
pub fn raw_content(response: &Response) -> Result<String> {
    response
        .get_content(false)
        .map(|content| content.to_string_lossy().into_owned())
        .map_err(|e| Error::from_throwable(Box::new(e)))
}

/// `$message ?? $response->getContent(false)`, as text.
///
/// # Errors
///
/// When the body cannot be read.
pub fn message_or_content(message: &Value, response: &Response) -> Result<String> {
    if message.is_null() {
        raw_content(response)
    } else {
        Ok(text(message))
    }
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

/// The `X-Track` header for a provider that has one combined toggle for
/// opens and clicks: an explicit `false` on either flag gives `false`, an
/// explicit `true` on either flag gives `true`.
#[must_use]
pub fn combined_tracking(headers: &Headers) -> Option<bool> {
    let tracking = TrackingHeader::from_headers(headers)?;
    let flags = [tracking.get_opens(), tracking.get_clicks()];

    [false, true]
        .into_iter()
        .find(|value| flags.contains(&Some(*value)))
}
