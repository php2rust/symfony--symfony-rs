//! Port of Symfony\Bridge\Monolog\Handler\FingersCrossed\HttpCodeActivationStrategy.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Handler/FingersCrossed/HttpCodeActivationStrategy.php
//!
//! The exception in the context is a PHP object: an
//! `HttpExceptionInterface` is one whose `instance_of()` says so, and its
//! status code is what its `getStatusCode()` returns.

use monolog::LogRecord;
use monolog::handler::fingers_crossed::ActivationStrategyInterface;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_http_foundation::request_stack::RequestStack;

/// `Symfony\Component\HttpKernel\Exception\HttpExceptionInterface`.
const HTTP_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\HttpExceptionInterface";

/// `HttpCodeActivationStrategy`: activates on an error, but not for the
/// excluded HTTP status codes (on all URLs, or on the URLs matching a
/// pattern).
pub struct HttpCodeActivationStrategy {
    request_stack: RequestStack,
    exclusions: Vec<PhpArray>,
    inner: Box<dyn ActivationStrategyInterface>,
}

impl std::fmt::Debug for HttpCodeActivationStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpCodeActivationStrategy")
            .field("exclusions", &self.exclusions)
            .finish_non_exhaustive()
    }
}

impl HttpCodeActivationStrategy {
    /// `new HttpCodeActivationStrategy($requestStack, $exclusions,
    /// $inner)`: each exclusion is an array with a `code` and `urls`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for an exclusion without `code` or `urls`.
    pub fn new(
        request_stack: RequestStack,
        exclusions: Vec<PhpArray>,
        inner: Box<dyn ActivationStrategyInterface>,
    ) -> Result<Self, Thrown> {
        for exclusion in &exclusions {
            if !exclusion.contains_key(&Key::from("code")) {
                return Err(Thrown::new(
                    "LogicException",
                    "An exclusion must have a \"code\" key.",
                    0,
                ));
            }
            if !exclusion.contains_key(&Key::from("urls")) {
                return Err(Thrown::new(
                    "LogicException",
                    "An exclusion must have a \"urls\" key.",
                    0,
                ));
            }
        }
        Ok(Self {
            request_stack,
            exclusions,
            inner,
        })
    }

    /// The status code of the record's `exception`, when it is an
    /// `HttpExceptionInterface`.
    fn status_code(record: &LogRecord) -> Option<Value> {
        let Some(Value::Object(exception)) = record.context.get(&Key::from("exception")) else {
            return None;
        };
        if !exception.instance_of(HTTP_EXCEPTION_INTERFACE) {
            return None;
        }
        exception.call_method("getStatusCode", &[])?.ok()
    }
}

impl ActivationStrategyInterface for HttpCodeActivationStrategy {
    fn is_handler_activated(&self, record: &LogRecord) -> bool {
        let is_activated = self.inner.is_handler_activated(record);
        if !is_activated {
            return false;
        }
        let Some(status_code) = Self::status_code(record) else {
            return true;
        };
        let Some(request) = self.request_stack.get_main_request() else {
            return true;
        };

        for exclusion in &self.exclusions {
            let code = exclusion
                .get(&Key::from("code"))
                .cloned()
                .unwrap_or(Value::Null);
            if !status_code.identical(&code) {
                continue;
            }

            let urls = match exclusion.get(&Key::from("urls")) {
                Some(Value::Array(urls)) => urls.clone(),
                _ => PhpArray::new(),
            };
            if !urls.is_empty() {
                let alternatives: Vec<Vec<u8>> = urls
                    .values()
                    .map(|url| {
                        url.to_php_string()
                            .map_or_default(|s| s.as_bytes().to_vec())
                    })
                    .collect();
                let mut pattern = b"{(".to_vec();
                pattern.extend_from_slice(&alternatives.join(&b"|"[..]));
                pattern.extend_from_slice(b")}i");
                let path_info = request
                    .with_mut(symfony_http_foundation::request::Request::get_path_info)
                    .unwrap_or_default();
                // A pattern PHP cannot compile makes preg_match() return
                // false: `!false` activates.
                let matched = Pcre::new(&pattern)
                    .ok()
                    .and_then(|regex| regex.is_match(path_info.as_bytes()).ok())
                    .unwrap_or(false);
                return !matched;
            }

            return false;
        }

        is_activated
    }
}
