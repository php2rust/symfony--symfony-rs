//! Port of Symfony\Component\HttpFoundation\Test\Constraint\ResponseHasCookie.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/ResponseHasCookie.php

use super::{Constraint, cookie_description, find_cookie, flat_cookies};
use crate::response::Response;

/// `ResponseHasCookie`.
#[derive(Debug, Clone)]
pub struct ResponseHasCookie {
    name: String,
    path: String,
    domain: Option<String>,
}

impl ResponseHasCookie {
    /// `new ResponseHasCookie($name, $path, $domain)`.
    #[must_use]
    pub fn new(name: &str, path: &str, domain: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            path: path.to_owned(),
            domain: domain.map(str::to_owned),
        }
    }
}

impl Constraint<Response> for ResponseHasCookie {
    fn to_string(&self) -> String {
        cookie_description(&self.name, &self.path, self.domain.as_deref())
    }

    fn matches(&self, response: &Response) -> crate::exception::Result<bool> {
        let cookies = flat_cookies(response);
        Ok(find_cookie(&cookies, &self.name, &self.path, self.domain.as_deref()).is_some())
    }

    fn failure_description(&self, _response: &Response) -> String {
        format!("the Response {}", self.to_string())
    }
}
