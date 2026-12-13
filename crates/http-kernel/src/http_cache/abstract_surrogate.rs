//! Port of Symfony\Component\HttpKernel\HttpCache\AbstractSurrogate.php:
//! what ESI and SSI share (capability headers, the `Surrogate-Control`
//! header, sub-requests for the included URIs, the body-eval boundary).
//!
//! The surrogates hold an [`AbstractSurrogate`] and implement
//! [`SurrogateInterface`] with its functions, given their name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpCache/AbstractSurrogate.php

use std::sync::{Arc, Mutex, PoisonError};

use php_pcre::Pcre;
use php_value::{Handle, PhpString};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use super::surrogate_interface::SurrogateCache;
use crate::controller::ResponseHandle;
use crate::exception::{PhpClass, PhpException, Throwable, instance_of};
use crate::http_kernel::HttpKernelInterface;

pub(crate) fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

pub(crate) fn runtime(message: impl Into<PhpString>) -> Throwable {
    PhpException::new(PhpClass::RuntimeException, message).throwable()
}

/// A pattern of this module; they are all valid.
pub(crate) fn pcre(pattern: &str) -> Result<Pcre, Throwable> {
    Pcre::new(pattern.as_bytes())
        .map_err(|e| PhpException::new(PhpClass::Error, e.to_string()).throwable())
}

pub(crate) fn match_error(e: php_pcre::MatchError) -> Throwable {
    PhpException::new(PhpClass::Error, e.0).throwable()
}

/// `preg_split($pattern, $subject, -1, PREG_SPLIT_DELIM_CAPTURE)` of a
/// pattern with one group, always set.
pub(crate) fn split_capture(pattern: &Pcre, subject: &[u8]) -> Result<Vec<Vec<u8>>, Throwable> {
    let mut chunks = Vec::new();
    let mut last = 0;
    let mut pos = 0;
    while pos <= subject.len() {
        let Some(groups) = pattern.captures_from(subject, pos).map_err(match_error)? else {
            break;
        };
        let Some((start, end)) = groups[0] else {
            break;
        };
        if end == start && start == last && start == pos && start != 0 {
            // An empty match where the previous one ended is skipped.
            pos += 1;
            continue;
        }
        chunks.push(subject[last..start].to_vec());
        if let Some(Some((s, e))) = groups.get(1) {
            chunks.push(subject[*s..*e].to_vec());
        }
        last = end;
        pos = if end == start { end + 1 } else { end };
    }
    chunks.push(subject[last.min(subject.len())..].to_vec());
    Ok(chunks)
}

/// A tag's options, in the order they appear.
pub(crate) type TagOptions = Vec<(Vec<u8>, Vec<u8>)>;

/// `preg_match_all('/(name1|name2)="([^"]*?)"/', $chunk, $matches,
/// PREG_SET_ORDER)` as `$options[$set[1]] = $set[2]`.
pub(crate) fn tag_options(pattern: &Pcre, chunk: &[u8]) -> Result<TagOptions, Throwable> {
    let mut options: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut pos = 0;
    while pos <= chunk.len() {
        let Some(groups) = pattern.captures_from(chunk, pos).map_err(match_error)? else {
            break;
        };
        let (Some((start, end)), Some(Some((ns, ne))), Some(Some((vs, ve)))) =
            (groups[0], groups.get(1), groups.get(2))
        else {
            break;
        };
        let name = chunk[*ns..*ne].to_vec();
        let value = chunk[*vs..*ve].to_vec();
        match options.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = value,
            None => options.push((name, value)),
        }
        pos = if end == start { end + 1 } else { end };
    }
    Ok(options)
}

/// The `static $cookie` of `generateBodyEvalBoundary()`, shared by all
/// surrogates.
static COOKIE: Mutex<Option<[u8; 16]>> = Mutex::new(None);

/// `AbstractSurrogate`'s state: the content types to parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbstractSurrogate {
    /// `$this->contentTypes`.
    pub content_types: Vec<PhpString>,
}

impl Default for AbstractSurrogate {
    fn default() -> Self {
        Self::new(
            [
                "text/html",
                "text/xml",
                "application/xhtml+xml",
                "application/xml",
            ]
            .into_iter()
            .map(PhpString::from)
            .collect(),
        )
    }
}

impl AbstractSurrogate {
    /// `__construct($contentTypes)`.
    pub const fn new(content_types: Vec<PhpString>) -> Self {
        Self { content_types }
    }

    /// `hasSurrogateCapability($request)`.
    pub fn has_surrogate_capability(name: &str, request: &RequestHandle) -> bool {
        let Some(value) = request.with(|r| r.headers().get("Surrogate-Capability", None)) else {
            return false;
        };
        let needle = format!("{}/1.0", name.to_ascii_uppercase());
        value
            .as_bytes()
            .windows(needle.len())
            .any(|w| w == needle.as_bytes())
    }

    /// `addSurrogateCapability($request)`.
    pub fn add_surrogate_capability(name: &str, request: &RequestHandle) -> Result<(), Throwable> {
        request.with_mut(|r| {
            let current = r.headers().get("Surrogate-Capability", None);
            let new = format!("symfony=\"{}/1.0\"", name.to_ascii_uppercase());
            let value = match current.filter(|c| !c.is_empty() && c.as_bytes() != b"0") {
                Some(current) => format!("{}, {new}", current.to_string_lossy()),
                None => new,
            };
            r.headers_mut()
                .set(b"Surrogate-Capability", value.as_str(), true)
                .map_err(foundation)
        })
    }

    /// `needsParsing($response)`.
    pub fn needs_parsing(name: &str, response: &ResponseHandle) -> Result<bool, Throwable> {
        let control = response.with(|r| r.headers().get("Surrogate-Control", None));
        let Some(control) = control.filter(|c| !c.is_empty() && c.as_bytes() != b"0") else {
            return Ok(false);
        };
        let pattern = pcre(&format!(
            "#content=\"[^\"]*{}/1.0[^\"]*\"#",
            name.to_ascii_uppercase()
        ))?;
        pattern.is_match(control.as_bytes()).map_err(match_error)
    }

    /// `handle($cache, $uri, $alt, $ignoreErrors)`.
    pub fn handle(
        cache: &dyn SurrogateCache,
        uri: &[u8],
        alt: &[u8],
        ignore_errors: bool,
    ) -> Result<PhpString, Throwable> {
        let main = cache.get_request();
        let (cookies, server) =
            main.with(|r| (r.cookies().all().clone(), r.server().all().clone()));
        let attempt = || -> Result<PhpString, Throwable> {
            let sub_request = Request::create_with(
                uri,
                Create {
                    method: Some(PhpString::from("GET")),
                    cookies,
                    server,
                    ..Create::default()
                },
            )
            .map_err(foundation)?;
            let sub_request = Handle::new(sub_request);
            let response =
                cache.handle(&sub_request, <dyn HttpKernelInterface>::SUB_REQUEST, true)?;

            let (successful, status) = response.with(|r| (r.is_successful(), r.get_status_code()));
            if !successful && Response::HTTP_NOT_MODIFIED != status {
                let uri = sub_request.with_mut(Request::get_uri).map_err(foundation)?;
                return Err(runtime(format!(
                    "Error when rendering \"{}\" (Status code is {status}).",
                    uri.to_string_lossy()
                )));
            }

            Ok(response.with(|r| r.get_content().cloned().unwrap_or_default()))
        };

        match attempt() {
            Ok(content) => Ok(content),
            Err(e) if instance_of(e.as_ref(), "Exception") => {
                if !alt.is_empty() && alt != b"0" {
                    return Self::handle(cache, alt, b"", ignore_errors);
                }
                if !ignore_errors {
                    return Err(e);
                }
                Ok(PhpString::default())
            }
            Err(e) => Err(e),
        }
    }

    /// `removeFromControl($response)`: removes the surrogate from the
    /// Surrogate-Control header.
    pub fn remove_from_control(name: &str, response: &ResponseHandle) -> Result<(), Throwable> {
        if !response.with(|r| r.headers().has("Surrogate-Control")) {
            return Ok(());
        }

        let value = response
            .with(|r| r.headers().get("Surrogate-Control", None))
            .unwrap_or_default();
        let upper_name = name.to_ascii_uppercase();

        let set = |value: Vec<u8>| {
            response.with_mut(|r| {
                r.headers_mut()
                    .set(b"Surrogate-Control", PhpString::from(value), true)
                    .map_err(foundation)
            })
        };
        let after = pcre(&format!("#,\\s*content=\"{upper_name}/1.0\"#"))?;
        let before = pcre(&format!("#content=\"{upper_name}/1.0\",\\s*#"))?;
        if format!("content=\"{upper_name}/1.0\"").as_bytes() == value.as_bytes() {
            response.with_mut(|r| r.headers_mut().remove("Surrogate-Control"));
        } else if after.is_match(value.as_bytes()).map_err(match_error)? {
            set(after.replace(value.as_bytes(), b"").map_err(match_error)?)?;
        } else if before.is_match(value.as_bytes()).map_err(match_error)? {
            set(before.replace(value.as_bytes(), b"").map_err(match_error)?)?;
        }
        Ok(())
    }

    /// `generateBodyEvalBoundary()`: 24 characters, a new value at each
    /// call.
    ///
    /// # Errors
    ///
    /// When the system has no randomness to start from.
    pub fn generate_body_eval_boundary() -> Result<String, Throwable> {
        let mut cookie = COOKIE.lock().unwrap_or_else(PoisonError::into_inner);
        let seed = if let Some(previous) = *cookie {
            previous
        } else {
            let mut bytes = [0u8; 16];
            getrandom::fill(&mut bytes).map_err(|e| {
                PhpException::new(
                    PhpClass::Exception,
                    format!("Could not gather sufficient random data: {e}"),
                )
                .throwable()
            })?;
            bytes
        };
        let next = twox_hash::XxHash3_128::oneshot(&seed).to_be_bytes();
        *cookie = Some(next);
        Ok(php_value::base64::encode(&next))
    }
}
