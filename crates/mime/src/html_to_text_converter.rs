//! Port of Symfony\Component\Mime\HtmlToTextConverter\HtmlToTextConverterInterface.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime HtmlToTextConverter/HtmlToTextConverterInterface.php

mod default_html_to_text_converter;
#[cfg(feature = "html-to-markdown")]
mod league_html_to_markdown_converter;

pub use default_html_to_text_converter::DefaultHtmlToTextConverter;
#[cfg(feature = "html-to-markdown")]
pub use league_html_to_markdown_converter::LeagueHtmlToMarkdownConverter;

use crate::exception::Result;

/// `HtmlToTextConverterInterface`.
pub trait HtmlToTextConverterInterface {
    /// `convert($html, $charset)`: converts an HTML representation of a
    /// message to a text representation, in the same charset.
    fn convert(&self, html: &[u8], charset: &str) -> Result<Vec<u8>>;
}
