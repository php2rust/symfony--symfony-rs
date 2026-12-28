//! Port of Symfony\Component\HttpFoundation\Test\Constraint\ResponseHeaderLocationSame.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/ResponseHeaderLocationSame.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::url::parse_url;

use super::Constraint;
use crate::request::Request;
use crate::response::Response;

/// `ResponseHeaderLocationSame`. The request is behind a lock: its
/// `getScheme()` reads the trusted proxies, which needs it mutable here.
#[derive(Debug)]
pub struct ResponseHeaderLocationSame {
    request: Mutex<Request>,
    expected_value: String,
}

impl ResponseHeaderLocationSame {
    /// `new ResponseHeaderLocationSame($request, $expectedValue)`.
    #[must_use]
    pub fn new(request: Request, expected_value: &str) -> Self {
        Self {
            request: Mutex::new(request),
            expected_value: expected_value.to_owned(),
        }
    }

    /// `toFullUrl($url)`.
    fn to_full_url(&self, url: &[u8]) -> crate::exception::Result<Vec<u8>> {
        let mut url = url.to_vec();
        // `parse_url($url, PHP_URL_PATH)` is null without a path, and for
        // a URL it cannot read (false).
        if parse_url(&url).is_none_or(|parts| parts.path.is_none()) {
            url.push(b'/');
        }
        let mut request = self
            .request
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if url.starts_with(b"//") {
            let mut full = request.get_scheme()?.as_bytes().to_vec();
            full.push(b':');
            full.extend_from_slice(&url);
            return Ok(full);
        }
        if url.starts_with(b"/") {
            let mut full = request.get_scheme_and_http_host()?.as_bytes().to_vec();
            full.extend_from_slice(&url);
            return Ok(full);
        }
        Ok(url)
    }
}

impl Constraint<Response> for ResponseHeaderLocationSame {
    fn to_string(&self) -> String {
        format!(
            "has header \"Location\" matching \"{}\"",
            self.expected_value
        )
    }

    fn matches(&self, response: &Response) -> crate::exception::Result<bool> {
        let Some(location) = response.headers().get("Location", None) else {
            return Ok(false);
        };
        Ok(self.to_full_url(self.expected_value.as_bytes())?
            == self.to_full_url(location.as_bytes())?)
    }

    fn failure_description(&self, _response: &Response) -> String {
        format!("the Response {}", self.to_string())
    }
}
