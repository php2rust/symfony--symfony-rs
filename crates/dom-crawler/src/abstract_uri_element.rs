//! Port of Symfony\Component\DomCrawler\AbstractUriElement.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler AbstractUriElement.php
//!
//! The abstract class is the [`UriElement`] trait; the state it holds is
//! [`UriElementState`], which [`Link`](crate::Link), [`Image`](crate::Image)
//! and [`Form`](crate::Form) keep.

use crate::dom::DomNode;
use crate::error::Error;
pub use crate::uri_resolver::canonicalize_path;
use crate::uri_resolver::{UriResolver, url_scheme};

/// What an `AbstractUriElement` holds.
#[derive(Debug, Clone)]
pub struct UriElementState {
    pub(crate) node: DomNode,
    pub(crate) method: Option<String>,
    pub(crate) current_uri: Option<String>,
}

impl UriElementState {
    /// The constructor, after `setNode()`: the method upper-cased, and
    /// the check that a relative element URL has an absolute base.
    pub(crate) fn new(
        node: DomNode,
        raw_uri: &str,
        current_uri: Option<&str>,
        method: Option<&str>,
    ) -> Result<Self, Error> {
        let method = method
            .filter(|m| !m.is_empty() && *m != "0")
            .map(str::to_ascii_uppercase);
        let element_uri_is_relative = url_scheme(
            raw_uri.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B')),
        )
        .is_none_or(|s| s.is_empty() || s == b"0");
        let base_uri_is_absolute = current_uri.is_some_and(|uri| {
            let head: String = uri.chars().take(4).collect::<String>().to_lowercase();
            head == "http" || head == "file"
        });
        if element_uri_is_relative && !base_uri_is_absolute {
            return Err(Error::invalid(format!(
                "The URL of the element is relative, so you must define its base URI passing an absolute URL to the constructor of the \"Symfony\\Component\\DomCrawler\\AbstractUriElement\" class (\"{}\" was passed).",
                current_uri.unwrap_or_default()
            )));
        }
        Ok(Self {
            node,
            method,
            current_uri: current_uri.map(str::to_owned),
        })
    }
}

/// `AbstractUriElement`: an element with a URI.
pub trait UriElement {
    /// The state the element holds.
    fn state(&self) -> &UriElementState;

    /// `getRawUri()`: the URI as the element writes it.
    fn get_raw_uri(&self) -> String;

    /// `getNode()`.
    fn get_node(&self) -> &DomNode {
        &self.state().node
    }

    /// `getMethod()`.
    fn get_method(&self) -> String {
        self.state()
            .method
            .clone()
            .unwrap_or_else(|| "GET".to_owned())
    }

    /// `getUri()`: the absolute URI.
    ///
    /// # Errors
    ///
    /// The URI is relative and there is no base URI.
    fn get_uri(&self) -> Result<String, Error> {
        UriResolver::resolve(&self.get_raw_uri(), self.state().current_uri.as_deref())
    }
}
