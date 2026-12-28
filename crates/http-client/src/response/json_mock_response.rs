//! Port of Symfony\Component\HttpClient\Response\JsonMockResponse.php: a
//! mock response with a JSON body and an `application/json` content type
//! unless one is given.
//!
//! Upstream: symfony/http-client Response/JsonMockResponse.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{
    self, JSON_PRESERVE_ZERO_FRACTION, JSON_THROW_ON_ERROR,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::exception::{Exception, Result};
use crate::response::mock_response::MockResponse;

/// `JsonMockResponse`: its constructors give a [`MockResponse`].
pub struct JsonMockResponse;

impl JsonMockResponse {
    /// `new JsonMockResponse($body, $info)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when `body` cannot be encoded.
    #[expect(
        clippy::new_ret_no_self,
        reason = "PHP's JsonMockResponse is a MockResponse subclass with its own constructor"
    )]
    pub fn new(body: &Value, mut info: PhpArray) -> Result<Arc<MockResponse>> {
        let encoded =
            match json::encode(body, JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION, 512) {
                Ok(json::Encoded {
                    json: Some(json), ..
                }) => json,
                Ok(json::Encoded { error, .. }) => {
                    let error = error.map_or(("", 0), |e| (e.message(), e.code()));
                    return Err(failed(error.0, error.1));
                }
                Err(json::EncodeFailure::Json { error, .. }) => {
                    return Err(failed(error.message(), error.code()));
                }
                Err(json::EncodeFailure::Thrown(thrown)) => return Err(thrown.into()),
            };

        let mut headers = match info.get(&Key::from("response_headers")) {
            Some(Value::Array(headers)) => headers.clone(),
            _ => PhpArray::new(),
        };
        if headers
            .get(&Key::from("content-type"))
            .is_none_or(Value::is_null)
        {
            headers.insert("content-type", Value::from("application/json"));
        }
        info.insert("response_headers", Value::Array(headers));

        Ok(MockResponse::new(encoded, info))
    }

    /// `JsonMockResponse::fromFile($path, $info)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a missing file, PHP's
    /// `\InvalidArgumentException` for a file that is not valid JSON.
    pub fn from_file(path: &[u8], info: PhpArray) -> Result<Arc<MockResponse>> {
        let file = php2rs_compatibility_tools::value::path::to_path(path);
        let contents = file
            .filter(|f| f.is_file())
            .and_then(|f| std::fs::read(f).ok());
        let Some(contents) = contents else {
            return Err(Exception::invalid_argument(
                [b"File not found: \"", path, b"\"."].concat(),
            ));
        };
        let Ok(decoded) = json::decode_assoc(&contents, 512, false) else {
            return Err(Exception::other(
                "InvalidArgumentException",
                [b"File \"", path, b"\" does not contain valid JSON."].concat(),
            ));
        };
        Self::new(&decoded, info)
    }
}

fn failed(message: &str, code: i64) -> Exception {
    Exception::invalid_argument(format!("JSON encoding failed: {message}"))
        .with_code(code)
        .with_previous(Exception::other("JsonException", message).with_code(code))
}
