//! Port of the symfony/dom-crawler component. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod abstract_uri_element;
pub mod crawler;
pub mod dom;
pub mod error;
pub mod field;
pub mod form;
pub mod form_field_registry;
pub mod html5;
pub mod html_encoding;
pub mod image;
pub mod link;
mod markup_declarations;
pub mod test;
pub mod uri_resolver;

pub use abstract_uri_element::UriElement;
pub use crawler::{Crawler, CrawlerInput, Evaluation, Extracted};
pub use dom::{DomDocument, DomNode, NodeType, XPathValue};
pub use error::Error;
pub use form::Form;
pub use image::Image;
pub use link::Link;
pub use uri_resolver::UriResolver;
