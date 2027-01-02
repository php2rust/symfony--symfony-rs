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

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value};
use symfony_http_foundation::request::{Content, Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use super::surrogate_interface::SurrogateCache;
use crate::controller::ResponseHandle;
use crate::exception::{PhpClass, PhpException, Throwable, instance_of};
use crate::http_kernel::HttpKernelInterface;

pub(crate) fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

fn runtime(message: impl Into<PhpString>) -> Throwable {
    PhpException::new(PhpClass::RuntimeException, message).throwable()
}

/// A pattern of this module; they are all valid.
pub(crate) fn pcre(pattern: &str) -> Result<Pcre, Throwable> {
    Pcre::new(pattern.as_bytes())
        .map_err(|e| PhpException::new(PhpClass::Error, e.to_string()).throwable())
}

pub(crate) fn match_error(e: php2rs_compatibility_tools::regex::MatchError) -> Throwable {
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
        for group in groups.iter().skip(1) {
            chunks.push(group.map_or_else(Vec::new, |(s, e)| subject[s..e].to_vec()));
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

/// `$request->server->all()` with the request's headers:
/// `Request::create()` derives headers from the server parameters, so
/// headers set on the request must be copied there.
pub(crate) fn server_with_headers(request: &Request) -> PhpArray {
    let mut server = request.server().all().clone();
    for (name, values) in request.headers().all().iter() {
        let name = name.to_value().to_php_string().unwrap_or_default();
        let name = name.as_bytes().to_ascii_uppercase();
        let name: Vec<u8> = name
            .into_iter()
            .map(|c| if c == b'-' { b'_' } else { c })
            .collect();
        let name = match name.as_slice() {
            b"CONTENT_TYPE" | b"CONTENT_LENGTH" | b"CONTENT_MD5" => name,
            _ => [b"HTTP_", name.as_slice()].concat(),
        };
        let values: Vec<&[u8]> = values
            .iter()
            .map(|value| value.as_ref().map_or_default(PhpString::as_bytes))
            .collect();
        server.insert(
            Key::from_bytes(&name),
            Value::string(values.join(&b", "[..])),
        );
    }
    server
}

/// Masked sections, each after its placeholder.
pub(crate) type MaskedSections = Vec<(Vec<u8>, Vec<u8>)>;

/// The position of `needle` in `haystack`, from `from`.
fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + from)
}

/// `maskCdataSections($content, $maskComments)`: replaces CDATA sections,
/// and comments when `mask_comments` is true, by placeholders so that the
/// tags they contain are not processed.
///
/// As in Varnish, `<!--esi` comments are not masked, and an unclosed CDATA
/// section or comment runs until the end of the content. The placeholders
/// contain a line break so that no tag can span over them.
pub(crate) fn mask_cdata_sections(
    content: &[u8],
    mask_comments: bool,
) -> Result<(Vec<u8>, MaskedSections), Throwable> {
    const CDATA: &[u8] = b"<![CDATA[";
    const COMMENT: &[u8] = b"<!--";

    let mut sections = MaskedSections::new();
    let mut masked = Vec::new();
    let mut offset = 0;
    let prefix = AbstractSurrogate::generate_body_eval_boundary()? + "\n";
    let mut from = 0;
    while let Some(start) = find(content, b"<!", from) {
        let rest = &content[start..];
        let (open, close) = if rest.starts_with(CDATA) {
            (CDATA, &b"]]>"[..])
        } else if mask_comments && rest.starts_with(COMMENT) && !rest[4..].starts_with(b"esi") {
            (COMMENT, &b"-->"[..])
        } else {
            from = start + 1;
            continue;
        };
        let end = find(content, close, start + open.len()).map_or(content.len(), |end| end + 3);
        let placeholder = format!("{prefix}{};", sections.len()).into_bytes();
        masked.extend_from_slice(&content[offset..start]);
        masked.extend_from_slice(&placeholder);
        sections.push((placeholder, content[start..end].to_vec()));
        offset = end;
        from = end;
    }
    masked.extend_from_slice(&content[offset..]);

    Ok((masked, sections))
}

/// `strtr($content, $sections)`: the masked sections in the place of their
/// placeholders.
pub(crate) fn unmask(content: &[u8], sections: &MaskedSections) -> Vec<u8> {
    let mut out = Vec::with_capacity(content.len());
    let mut offset = 0;
    // The placeholders are in the content in their order; one that was
    // removed with the text around it is not there.
    for (placeholder, section) in sections {
        if let Some(at) = find(content, placeholder, offset) {
            out.extend_from_slice(&content[offset..at]);
            out.extend_from_slice(section);
            offset = at + placeholder.len();
        }
    }
    out.extend_from_slice(&content[offset..]);
    out
}

/// `AbstractSurrogate`'s state: the content types to parse, and how deep
/// the include that is rendered is.
#[derive(Debug)]
pub struct AbstractSurrogate {
    /// `$this->contentTypes`.
    pub content_types: Vec<PhpString>,
    /// `$this->depth`.
    depth: AtomicUsize,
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

/// Includes one level more until it is dropped (`finally`).
struct Include<'a>(&'a AtomicUsize);

impl<'a> Include<'a> {
    fn enter(depth: &'a AtomicUsize) -> Self {
        depth.fetch_add(1, Ordering::Relaxed);
        Self(depth)
    }
}

impl Drop for Include<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl AbstractSurrogate {
    /// `self::MAX_DEPTH`.
    const MAX_DEPTH: usize = 15;

    /// `__construct($contentTypes)`.
    pub const fn new(content_types: Vec<PhpString>) -> Self {
        Self {
            content_types,
            depth: AtomicUsize::new(0),
        }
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
        &self,
        cache: &dyn SurrogateCache,
        uri: &[u8],
        alt: &[u8],
        ignore_errors: bool,
    ) -> Result<PhpString, Throwable> {
        let main = cache.get_request();
        let (cookies, server) = main.with(|r| (r.cookies().all().clone(), server_with_headers(r)));
        let attempt = || -> Result<PhpString, Throwable> {
            let sub_request = Request::create_with(
                uri,
                Create {
                    method: Some(PhpString::from("GET")),
                    cookies,
                    server,
                    // an empty content keeps the sub-request from reading the body of the main request from php://input
                    content: Content::String(PhpString::default()),
                    ..Create::default()
                },
            )
            .map_err(foundation)?;
            let sub_request = Handle::new(sub_request);
            if Self::MAX_DEPTH <= self.depth.load(Ordering::Relaxed) {
                let uri = sub_request.with_mut(Request::get_uri).map_err(foundation)?;
                return Err(runtime(format!(
                    "Error when rendering \"{}\" (Maximum include depth of {} reached).",
                    uri.to_string_lossy(),
                    Self::MAX_DEPTH
                )));
            }

            let include = Include::enter(&self.depth);
            let response =
                cache.handle(&sub_request, <dyn HttpKernelInterface>::SUB_REQUEST, true)?;
            drop(include);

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
                    return self.handle(cache, alt, b"", ignore_errors);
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
    /// When the system has no randomness.
    pub fn generate_body_eval_boundary() -> Result<String, Throwable> {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|e| {
            PhpException::new(
                PhpClass::Exception,
                format!("Could not gather sufficient random data: {e}"),
            )
            .throwable()
        })?;
        Ok(php2rs_compatibility_tools::value::base64::encode(&bytes))
    }
}
