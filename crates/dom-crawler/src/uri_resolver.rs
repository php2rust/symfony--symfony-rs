//! Port of Symfony\Component\DomCrawler\UriResolver.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler UriResolver.php

use crate::error::Error;

/// The scheme `parse_url()` finds, if any.
pub(crate) fn url_scheme(uri: &str) -> Option<Vec<u8>> {
    php_value::url::parse_url(uri.as_bytes()).and_then(|url| url.scheme)
}

/// `UriResolver`: resolves a URI against a base URI.
#[derive(Debug, Clone, Copy)]
pub struct UriResolver;

impl UriResolver {
    /// `resolve()`: the URI resolved against the base URI.
    ///
    /// # Errors
    ///
    /// The URI is relative and there is no base URI.
    pub fn resolve(uri: &str, base_uri: Option<&str>) -> Result<String, Error> {
        let uri = uri.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'));

        // absolute URL?
        let probe = if uri.contains(['?', '#']) {
            uri.to_owned()
        } else {
            format!("{uri}#")
        };
        // `null !== parse_url(..., PHP_URL_SCHEME)` is also true when
        // parse_url() returns false (a malformed URL).
        if php_value::url::parse_url(probe.as_bytes()).is_none_or(|url| url.scheme.is_some()) {
            return Ok(uri.to_owned());
        }

        let Some(base_uri) = base_uri else {
            return Err(Error::invalid(
                "The URI is relative, so you must define its base URI passing an absolute URL.",
            ));
        };

        // empty URI
        if uri.is_empty() || uri == "0" {
            return Ok(base_uri.to_owned());
        }

        // an anchor
        if uri.starts_with('#') {
            return Ok(format!("{}{uri}", cleanup_anchor(base_uri)));
        }

        let base_uri_cleaned = cleanup_uri(base_uri);

        if uri.starts_with('?') {
            return Ok(format!("{base_uri_cleaned}{uri}"));
        }

        // absolute URL with relative schema
        if uri.starts_with("//") {
            // preg_replace('#^([^/]*)//.*$#', '$1', ...): `.` stops at a
            // line break, so a base with one after `//` is kept whole.
            let scheme = match base_uri_cleaned.find("//") {
                Some(p)
                    if !base_uri_cleaned[..p].contains('/')
                        && !base_uri_cleaned[p..].contains('\n') =>
                {
                    &base_uri_cleaned[..p]
                }
                _ => base_uri_cleaned,
            };
            return Ok(format!("{scheme}{uri}"));
        }

        let base_uri_cleaned = authority(base_uri_cleaned);

        // absolute path
        if uri.starts_with('/') {
            return Ok(format!("{base_uri_cleaned}{uri}"));
        }

        // relative path
        let rest = base_uri.get(base_uri_cleaned.len()..).unwrap_or_default();
        let path = php_value::url::parse_url(rest.as_bytes())
            .and_then(|url| url.path)
            .map_or_default(|p| String::from_utf8_lossy(&p).into_owned());
        let dir = path.rfind('/').map_or("", |p| &path[..p]);
        let path = canonicalize_path(&format!("{dir}/{uri}"));

        Ok(format!(
            "{base_uri_cleaned}{}{path}",
            if path.is_empty() || !path.starts_with('/') {
                "/"
            } else {
                ""
            }
        ))
    }
}

/// `preg_replace('#^(.*?//[^/]*)(?:\/.*)?$#', '$1', $uri)`: the scheme
/// and authority. Without the `s` flag `.` stops at a line break, so a
/// URI that has one is kept whole.
fn authority(uri: &str) -> &str {
    let Some(p) = uri.find("//") else {
        return uri;
    };
    if uri[..p].contains('\n') {
        return uri;
    }
    let after = p + 2;
    let end = uri[after..].find('/').map_or(uri.len(), |q| after + q);
    if uri[end..].contains('\n') {
        return uri;
    }
    &uri[..end]
}

/// `canonicalizePath()`: removes the `.` and `..` segments.
pub fn canonicalize_path(path: &str) -> String {
    if path.is_empty() || path == "/" {
        return path.to_owned();
    }
    let path = if path.ends_with('.') {
        format!("{path}/")
    } else {
        path.to_owned()
    };
    let mut output: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        if segment == ".." {
            output.pop();
        } else if segment != "." {
            output.push(segment);
        }
    }
    output.join("/")
}

fn cleanup_uri(uri: &str) -> &str {
    cleanup_query(cleanup_anchor(uri))
}

fn cleanup_query(uri: &str) -> &str {
    uri.find('?').map_or(uri, |p| &uri[..p])
}

fn cleanup_anchor(uri: &str) -> &str {
    uri.find('#').map_or(uri, |p| &uri[..p])
}
