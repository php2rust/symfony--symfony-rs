//! Port of the symfony/html-sanitizer component: [`HtmlSanitizer`] and
//! its [`HtmlSanitizerConfig`], the DOM visitor that builds the sanitized
//! tree, the URL and string sanitizers, and the part of league/uri's
//! `UriString` the URL sanitizer calls ([`uri_string`]). See README.md for
//! the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod html_sanitizer;
pub mod html_sanitizer_config;
pub mod parser;
pub mod reference;
pub mod text_sanitizer;
pub mod uri_string;
pub mod visitor;

pub use html_sanitizer::HtmlSanitizer;
pub use html_sanitizer_config::{HtmlSanitizerAction, HtmlSanitizerConfig, InvalidArgument};
pub use visitor::attribute_sanitizer::AttributeSanitizer;
