//! Port of Symfony\Component\DomCrawler\UriResolver.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler UriResolver.php

use crate::error::Error;

/// The scheme `parse_url()` finds, if any.
pub(crate) fn url_scheme(uri: &str) -> Option<Vec<u8>> {
    php2rs_compatibility_tools::value::url::parse_url(uri.as_bytes()).and_then(|url| url.scheme)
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
        if has_scheme(uri) {
            return Ok(uri.to_owned());
        }

        // keep network-path references that parse_url() rejects, like "//", as is
        if uri.starts_with("//") {
            let probe = if uri.contains(['?', '#']) {
                uri.to_owned()
            } else {
                format!("{uri}#")
            };
            if php2rs_compatibility_tools::value::url::parse_url(probe.as_bytes()).is_none() {
                return Ok(uri.to_owned());
            }
        }

        let Some(base_uri) = base_uri else {
            return Err(Error::invalid(
                "The URI is relative, so you must define its base URI passing an absolute URL.",
            ));
        };

        // empty URI
        if uri.is_empty() {
            return Ok(cleanup_anchor(base_uri).to_owned());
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
            // preg_replace('#^([^/]*)//.*$#s', '$1', ...)
            let scheme = match base_uri_cleaned.find("//") {
                Some(p) if !base_uri_cleaned[..p].contains('/') => &base_uri_cleaned[..p],
                _ => base_uri_cleaned,
            };
            return Ok(format!("{scheme}{uri}"));
        }

        let base_uri_cleaned = authority(base_uri_cleaned);

        let (uri, query_and_fragment) = uri.split_at(uri.find(['?', '#']).unwrap_or(uri.len()));

        let path = if uri.starts_with('/') {
            // absolute path
            canonicalize_path(uri)
        } else {
            // relative path
            let rest = base_uri.get(base_uri_cleaned.len()..).unwrap_or_default();
            let path = cleanup_uri(rest);
            let dir = path.rfind('/').map_or("", |p| &path[..p]);
            canonicalize_path(&format!("{dir}/{uri}"))
        };

        Ok(format!(
            "{base_uri_cleaned}{}{path}{query_and_fragment}",
            if path.is_empty() || !path.starts_with('/') {
                "/"
            } else {
                ""
            }
        ))
    }
}

/// `preg_match('/^[a-z][a-z0-9+\-.]*:/i', $uri)`.
fn has_scheme(uri: &str) -> bool {
    uri.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    })
}

/// `preg_replace('#^(.*?//[^/]*)(?:\/.*)?$#s', '$1', $uri)`: the scheme
/// and authority.
fn authority(uri: &str) -> &str {
    let Some(p) = uri.find("//") else {
        return uri;
    };
    let after = p + 2;
    let end = uri[after..].find('/').map_or(uri.len(), |q| after + q);
    &uri[..end]
}

/// `canonicalizePath()`: removes the `.` and `..` segments.
pub fn canonicalize_path(path: &str) -> String {
    if path.is_empty() || path == "/" {
        return path.to_owned();
    }
    let path = if path.ends_with("/.") || path.ends_with("/..") {
        format!("{path}/")
    } else {
        path.to_owned()
    };
    let mut output: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        if segment == ".." {
            if output.len() > 1 {
                output.pop();
            }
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
