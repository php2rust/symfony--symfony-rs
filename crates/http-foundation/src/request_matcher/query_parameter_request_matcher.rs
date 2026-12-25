//! Port of Symfony\Component\HttpFoundation\RequestMatcher\QueryParameterRequestMatcher.php:
//! `!array_diff($this->parameters, $request->query->keys())`: the query
//! has each parameter, in any order. A list given as text is split on
//! commas.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation RequestMatcher/QueryParameterRequestMatcher.php

use super::split_all;
use crate::request::Request;
use crate::request_matcher_interface::RequestMatcherInterface;
use crate::streamed_response::Throwable;

/// `new QueryParameterRequestMatcher($parameters)`; a string is a list
/// of one.
#[derive(Debug, Clone)]
pub struct QueryParameterRequestMatcher {
    parameters: Vec<Vec<u8>>,
}

impl QueryParameterRequestMatcher {
    pub fn new<T: AsRef<[u8]>>(parameters: impl IntoIterator<Item = T>) -> Self {
        Self {
            parameters: split_all(parameters, <[u8]>::to_vec),
        }
    }
}

impl RequestMatcherInterface for QueryParameterRequestMatcher {
    fn matches(&self, request: &mut Request) -> Result<bool, Throwable> {
        if self.parameters.is_empty() {
            return Ok(true);
        }
        let keys = request.query().keys();
        // (string) comparison, as array_diff() makes
        Ok(self.parameters.iter().all(|parameter| {
            keys.iter().any(|key| {
                key.to_value()
                    .to_php_string()
                    .is_some_and(|k| k.as_bytes() == parameter.as_slice())
            })
        }))
    }
}
