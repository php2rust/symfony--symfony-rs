//! Port of Symfony\Component\HttpFoundation\Test\Constraint\ResponseCookieValueSame.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/ResponseCookieValueSame.php

use super::{Constraint, cookie_description, find_cookie, flat_cookies};
use crate::response::Response;

/// `ResponseCookieValueSame`.
#[derive(Debug, Clone)]
pub struct ResponseCookieValueSame {
    name: String,
    value: String,
    path: String,
    domain: Option<String>,
}

impl ResponseCookieValueSame {
    /// `new ResponseCookieValueSame($name, $value, $path, $domain)`.
    #[must_use]
    pub fn new(name: &str, value: &str, path: &str, domain: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            value: value.to_owned(),
            path: path.to_owned(),
            domain: domain.map(str::to_owned),
        }
    }
}

impl Constraint<Response> for ResponseCookieValueSame {
    fn to_string(&self) -> String {
        format!(
            "{} with value \"{}\"",
            cookie_description(&self.name, &self.path, self.domain.as_deref()),
            self.value
        )
    }

    fn matches(&self, response: &Response) -> crate::exception::Result<bool> {
        let cookies = flat_cookies(response);
        let Some(cookie) = find_cookie(&cookies, &self.name, &self.path, self.domain.as_deref())
        else {
            return Ok(false);
        };
        // `(string) $cookie->getValue()`: null is `''`.
        Ok(cookie.value().map_or(&b""[..], |v| v.as_bytes()) == self.value.as_bytes())
    }

    fn failure_description(&self, _response: &Response) -> String {
        format!("the Response {}", self.to_string())
    }
}
