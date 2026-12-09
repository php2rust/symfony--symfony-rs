//! Port of Symfony\Component\DomCrawler\Image.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Image.php

use crate::abstract_uri_element::{UriElement, UriElementState};
use crate::dom::DomNode;
use crate::error::Error;

/// `Image`: an HTML image (an `<img>` tag).
#[derive(Debug, Clone)]
pub struct Image {
    state: UriElementState,
}

impl Image {
    /// `new Image($node, $currentUri)`.
    ///
    /// # Errors
    ///
    /// The node is not an image, or its URL is relative and the current
    /// URI is not absolute.
    pub fn new(node: DomNode, current_uri: Option<&str>) -> Result<Self, Error> {
        let name = node.node_name();
        if name != "img" {
            return Err(Error::logic(format!(
                "Unable to visualize a \"{name}\" tag."
            )));
        }
        let raw = node.get_attribute("src");
        Ok(Self {
            state: UriElementState::new(node, &raw, current_uri, Some("GET"))?,
        })
    }
}

impl UriElement for Image {
    fn state(&self) -> &UriElementState {
        &self.state
    }

    fn get_raw_uri(&self) -> String {
        self.state.node.get_attribute("src")
    }
}
