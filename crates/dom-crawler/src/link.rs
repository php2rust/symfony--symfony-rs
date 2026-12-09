//! Port of Symfony\Component\DomCrawler\Link.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Link.php

use crate::abstract_uri_element::{UriElement, UriElementState};
use crate::dom::DomNode;
use crate::error::Error;

/// `Link`: an HTML link (an `<a>`, `<area>` or `<link>` tag).
#[derive(Debug, Clone)]
pub struct Link {
    state: UriElementState,
}

impl Link {
    /// `new Link($node, $currentUri, $method)`.
    ///
    /// # Errors
    ///
    /// The node is not a link, or its URL is relative and the current URI
    /// is not absolute.
    pub fn new(
        node: DomNode,
        current_uri: Option<&str>,
        method: Option<&str>,
    ) -> Result<Self, Error> {
        let name = node.node_name();
        if name != "a" && name != "area" && name != "link" {
            return Err(Error::logic(format!(
                "Unable to navigate from a \"{name}\" tag."
            )));
        }
        let raw = node.get_attribute("href");
        Ok(Self {
            state: UriElementState::new(node, &raw, current_uri, method)?,
        })
    }
}

impl UriElement for Link {
    fn state(&self) -> &UriElementState {
        &self.state
    }

    fn get_raw_uri(&self) -> String {
        self.state.node.get_attribute("href")
    }
}
