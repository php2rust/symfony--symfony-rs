//! Port of Symfony\Component\HttpFoundation\UrlHelper.php: absolute URLs
//! and relative paths, from the main request or, without one, from
//! Routing's request context.
//!
//! The context is Routing's `RequestContext` (or a
//! `RequestContextAwareInterface`'s), and Routing depends on this crate,
//! so the helper takes it as a [`UrlContextProvider`]: what it reads of
//! the context, which `symfony-routing` implements for `RequestContext`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation UrlHelper.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::PhpString;

use crate::exception::Result;
use crate::request_stack::RequestStack;

/// What `getAbsoluteUrlFromContext()` reads of a `RequestContext`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UrlContext {
    /// `getBaseUrl()`.
    pub base_url: PhpString,
    /// `getPathInfo()`.
    pub path_info: PhpString,
    /// `getHost()`.
    pub host: PhpString,
    /// `getScheme()`.
    pub scheme: PhpString,
    /// `getHttpPort()`.
    pub http_port: i64,
    /// `getHttpsPort()`.
    pub https_port: i64,
    /// `getQueryString()`.
    pub query_string: PhpString,
}

/// A `RequestContext`, or a `RequestContextAwareInterface` (its
/// `getContext()`), read when a URL is made.
pub trait UrlContextProvider: fmt::Debug + Send + Sync {
    /// The context as it is now.
    fn url_context(&self) -> UrlContext;
}

/// A context its owner changes after giving it to the helper, as a PHP
/// object passed to several services is.
impl<T: UrlContextProvider> UrlContextProvider for Mutex<T> {
    fn url_context(&self) -> UrlContext {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .url_context()
    }
}

/// `Symfony\Component\HttpFoundation\UrlHelper`.
#[derive(Debug, Clone)]
pub struct UrlHelper {
    request_stack: RequestStack,
    request_context: Option<Arc<dyn UrlContextProvider>>,
}

/// `str_contains($path, '://') || str_starts_with($path, '//')`.
fn is_network_or_absolute(path: &[u8]) -> bool {
    path.windows(3).any(|w| w == b"://") || path.starts_with(b"//")
}

/// `preg_match('/^[a-z][a-z0-9+.-]*:/i', $path)`.
fn has_scheme(path: &[u8]) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    for &byte in rest {
        match byte {
            b':' => return true,
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'+' | b'.' | b'-' => {}
            _ => return false,
        }
    }
    false
}

fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

impl UrlHelper {
    /// `new UrlHelper($requestStack, $requestContext)`.
    #[must_use]
    pub fn new(
        request_stack: RequestStack,
        request_context: Option<Arc<dyn UrlContextProvider>>,
    ) -> Self {
        Self {
            request_stack,
            request_context,
        }
    }

    /// `getAbsoluteUrl($path)`.
    pub fn get_absolute_url(&self, path: &[u8]) -> Result<PhpString> {
        if is_network_or_absolute(path) || has_scheme(path) {
            return Ok(PhpString::from(path));
        }

        let Some(request) = self.request_stack.get_main_request() else {
            return Ok(self.get_absolute_url_from_context(path));
        };

        request.with_mut(|request| {
            let mut path = path.to_vec();
            if matches!(path.first(), None | Some(b'#' | b'?')) {
                let request_uri = request.get_request_uri()?;
                let (request_path, query_string) =
                    match request_uri.as_bytes().iter().position(|&b| b == b'?') {
                        Some(i) => (
                            &request_uri.as_bytes()[..i],
                            Some(&request_uri.as_bytes()[i + 1..]),
                        ),
                        None => (request_uri.as_bytes(), None),
                    };
                let path_info = request.get_path_info()?;
                let mut path_info = path_info.as_bytes();

                // the path info of "/index.php" is "/", but the URL has no slash after the base URL
                if !request_path.ends_with(path_info) {
                    path_info = path_info.get(1..).unwrap_or_default();
                }

                if let Some(query_string) = query_string
                    && !path.starts_with(b"?")
                {
                    path = concat(&[b"?", query_string, &path]);
                }

                let base_url = request.get_base_url()?;
                path = concat(&[base_url.as_bytes(), path_info, &path]);
            }

            // `!$path` is also true of "0", which does not start with a slash either.
            if path.first() != Some(&b'/') {
                let prefix = request.get_path_info()?;
                let prefix = prefix.as_bytes();
                let last = prefix.len().checked_sub(1);
                let prefix = match prefix.iter().rposition(|&b| b == b'/') {
                    Some(pos) if Some(pos) == last => prefix.to_vec(),
                    Some(pos) => concat(&[&prefix[..pos], b"/"]),
                    None => b"/".to_vec(),
                };

                return request.get_uri_for_path(&concat(&[&prefix, &path]));
            }

            let scheme_and_host = request.get_scheme_and_http_host()?;
            Ok(PhpString::from(concat(&[
                scheme_and_host.as_bytes(),
                &path,
            ])))
        })
    }

    /// `getRelativePath($path)`.
    pub fn get_relative_path(&self, path: &[u8]) -> Result<PhpString> {
        if is_network_or_absolute(path) {
            return Ok(PhpString::from(path));
        }

        let Some(request) = self.request_stack.get_main_request() else {
            return Ok(PhpString::from(path));
        };

        request.with_mut(|request| request.get_relative_uri_for_path(path))
    }

    /// `getAbsoluteUrlFromContext($path)`.
    fn get_absolute_url_from_context(&self, path: &[u8]) -> PhpString {
        let Some(context) = &self.request_context else {
            return PhpString::from(path);
        };
        let context = context.url_context();

        if context.host.as_bytes().is_empty() {
            return PhpString::from(path);
        }

        let scheme = context.scheme.as_bytes();
        let port = if scheme == b"http" && context.http_port != 80 {
            format!(":{}", context.http_port)
        } else if scheme == b"https" && context.https_port != 443 {
            format!(":{}", context.https_port)
        } else {
            String::new()
        };

        let is_current_path_reference = matches!(path.first(), None | Some(b'#' | b'?'));

        let mut path = path.to_vec();
        match path.first() {
            None | Some(b'#') => {
                // `$queryString ? '?'.$queryString : ''`: "0" is falsy.
                let query_string = context.query_string.as_bytes();
                let query: &[u8] = if query_string.is_empty() || query_string == b"0" {
                    b""
                } else {
                    &concat(&[b"?", query_string])
                };
                path = concat(&[context.path_info.as_bytes(), query, &path]);
            }
            Some(b'?') => path = concat(&[context.path_info.as_bytes(), &path]),
            Some(_) => {}
        }

        if path.first() != Some(&b'/') {
            let base_url = context.base_url.as_bytes();
            let end = base_url
                .iter()
                .rposition(|&b| b != b'/')
                .map_or(0, |i| i + 1);
            path = concat(&[&base_url[..end], b"/", &path]);
        } else if is_current_path_reference {
            path = concat(&[context.base_url.as_bytes(), &path]);
        }

        PhpString::from(concat(&[
            scheme,
            b"://",
            context.host.as_bytes(),
            port.as_bytes(),
            &path,
        ]))
    }
}
