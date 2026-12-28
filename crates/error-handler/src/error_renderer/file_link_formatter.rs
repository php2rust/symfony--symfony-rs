//! Port of Symfony\Component\ErrorHandler\ErrorRenderer\FileLinkFormatter.php.
//!
//! A link format is the IDE's URL with `%f` (the file) and `%l` (the
//! line), then any `&guest>host` path mappings. Without one, the format
//! comes from `$_ENV['SYMFONY_IDE']` or `$_SERVER['SYMFONY_IDE']` (Console's
//! view of them, [`symfony_console::env`]), else `file://%f#L%l`: there is no
//! `xdebug.file_link_format` ini setting.
//!
//! Not ported: `__serialize()` (PHP serialization of the object) and the
//! internal `generateUrlFormat()` (it takes a router).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler ErrorRenderer/FileLinkFormatter.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;

use super::IDE_LINK_FORMATS;

/// The `$urlFormat` argument: a format, or a closure that gives it the
/// first time a link is made.
#[derive(Clone)]
pub enum UrlFormat {
    String(PhpString),
    Closure(Arc<dyn Fn() -> Option<PhpString> + Send + Sync>),
}

impl fmt::Debug for UrlFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String(format) => f.debug_tuple("String").field(format).finish(),
            Self::Closure(_) => f.write_str("Closure"),
        }
    }
}

/// `Symfony\Component\ErrorHandler\ErrorRenderer\FileLinkFormatter`.
#[derive(Debug, Clone, Default)]
pub struct FileLinkFormatter {
    /// The format, then guest and host path pairs; empty is PHP's `false`.
    file_link_format: Vec<PhpString>,
    request_stack: Option<RequestStack>,
    base_dir: Option<PhpString>,
    url_format: Option<UrlFormat>,
}

impl FileLinkFormatter {
    /// `new FileLinkFormatter($fileLinkFormat)` with a string or `null`.
    pub fn new(file_link_format: Option<&[u8]>) -> Self {
        let format = match file_link_format {
            Some(format) => format.to_vec(),
            None => symfony_console::env::env("SYMFONY_IDE")
                .or_else(|| symfony_console::env::server("SYMFONY_IDE"))
                .unwrap_or_default()
                .into_bytes(),
        };
        Self::from_parts(parse(&format))
    }

    /// `new FileLinkFormatter($array)`: the format and its path pairs as
    /// they are (`[]` is no format).
    pub fn from_parts(file_link_format: Vec<PhpString>) -> Self {
        Self {
            file_link_format,
            ..Self::default()
        }
    }

    /// The `$requestStack`, `$baseDir` and `$urlFormat` arguments: a link
    /// to `$urlFormat` on the main request's host, for a file in
    /// `$baseDir`, when there is no format.
    #[must_use]
    pub fn with_request(
        mut self,
        request_stack: Option<RequestStack>,
        base_dir: Option<PhpString>,
        url_format: Option<UrlFormat>,
    ) -> Self {
        self.request_stack = request_stack;
        self.base_dir = base_dir;
        self.url_format = url_format;
        self
    }

    /// `format($file, $line)`: `None` is PHP's `false`.
    pub fn format(&mut self, file: &[u8], line: i64) -> Option<PhpString> {
        let format = self.get_file_link_format();
        let template = format.first()?;
        let mut file = file.to_vec();
        let mut i = 1;
        while let Some(guest) = format.get(i) {
            if file.starts_with(guest.as_bytes()) {
                let host = format.get(i + 1).map_or(&[][..], PhpString::as_bytes);
                let mut replaced = host.to_vec();
                replaced.extend_from_slice(&file[guest.as_bytes().len()..]);
                file = replaced;
                break;
            }
            i += 2;
        }
        let line = line.to_string();
        let mut out = Vec::new();
        let bytes = template.as_bytes();
        let mut k = 0;
        while k < bytes.len() {
            match bytes.get(k..k + 2) {
                Some(b"%f") => {
                    out.extend_from_slice(&file);
                    k += 2;
                }
                Some(b"%l") => {
                    out.extend_from_slice(line.as_bytes());
                    k += 2;
                }
                _ => {
                    out.push(bytes[k]);
                    k += 1;
                }
            }
        }
        Some(PhpString::from(out.as_slice()))
    }

    fn get_file_link_format(&mut self) -> Vec<PhpString> {
        if !self.file_link_format.is_empty() {
            return self.file_link_format.clone();
        }
        let (Some(request_stack), Some(base_dir), Some(url_format)) =
            (&self.request_stack, &self.base_dir, &self.url_format)
        else {
            return Vec::new();
        };
        if base_dir.as_bytes().is_empty() {
            return Vec::new();
        }
        let Some(request) = request_stack.get_main_request() else {
            return Vec::new();
        };
        let url = match url_format {
            UrlFormat::String(format) => format.clone(),
            UrlFormat::Closure(closure) => {
                let format = closure().unwrap_or_default();
                self.url_format = Some(UrlFormat::String(format.clone()));
                format
            }
        };
        if url.as_bytes().is_empty() {
            return Vec::new();
        }
        let Ok(host) = request.with_mut(Request::get_scheme_and_http_host) else {
            return Vec::new();
        };
        let mut first = host.as_bytes().to_vec();
        first.extend_from_slice(url.as_bytes());
        let mut dir = base_dir.as_bytes().to_vec();
        dir.push(b'/');
        vec![
            PhpString::from(first.as_slice()),
            PhpString::from(dir.as_slice()),
            PhpString::default(),
        ]
    }
}

/// The constructor's parsing of a string format: a known IDE's format,
/// the default, then the `&guest>host` mappings after the last `%f` or
/// `%l`.
fn parse(format: &[u8]) -> Vec<PhpString> {
    let known = IDE_LINK_FORMATS
        .iter()
        .find(|(ide, _)| ide.as_bytes() == format)
        .map(|(_, f)| f.as_bytes());
    let mut f = known.unwrap_or(format);
    if f.is_empty() {
        f = b"file://%f#L%l";
    }
    let last = |needle: &[u8]| f.windows(2).rposition(|w| w == needle);
    let from = last(b"%f").max(last(b"%l")).unwrap_or(0);
    let i = f[from..]
        .iter()
        .position(|&b| b == b'&')
        .map(|p| p + from)
        .filter(|&p| p > 0)
        .unwrap_or(f.len());
    let mut parts = vec![PhpString::from(&f[..i])];
    // preg_split('/&([^>]++)>/', ..., PREG_SPLIT_DELIM_CAPTURE) without
    // its first piece (the array union keeps key 0 from the left).
    let rest = &f[i..];
    let mut pieces = Vec::new();
    let mut last_end = 0;
    let mut k = 0;
    while k < rest.len() {
        if rest[k] == b'&'
            && let Some(gt) = rest[k + 1..].iter().position(|&b| b == b'>')
            && gt > 0
        {
            pieces.push(&rest[last_end..k]);
            pieces.push(&rest[k + 1..k + 1 + gt]);
            k += gt + 2;
            last_end = k;
            continue;
        }
        k += 1;
    }
    pieces.push(&rest[last_end..]);
    parts.extend(pieces.into_iter().skip(1).map(PhpString::from));
    parts
}
