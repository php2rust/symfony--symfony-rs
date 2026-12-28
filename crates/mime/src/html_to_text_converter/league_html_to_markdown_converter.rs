//! Port of Symfony\Component\Mime\HtmlToTextConverter\LeagueHtmlToMarkdownConverter,
//! on php2rust's port of league/html-to-markdown (feature
//! `html-to-markdown`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime HtmlToTextConverter/LeagueHtmlToMarkdownConverter.php

use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rust_html_to_markdown::HtmlConverter;

use super::HtmlToTextConverterInterface;
use crate::exception::{Class, Error, Result};

/// `LeagueHtmlToMarkdownConverter`: Markdown from league's
/// `HtmlConverter` (by default with `hard_break`, `strip_tags` and
/// `remove_nodes` `head style`).
#[derive(Debug)]
pub struct LeagueHtmlToMarkdownConverter {
    /// The converter keeps state while it converts (`&mut self`).
    converter: Mutex<HtmlConverter>,
}

impl Default for LeagueHtmlToMarkdownConverter {
    fn default() -> Self {
        Self::new()
    }
}

impl LeagueHtmlToMarkdownConverter {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mime\\HtmlToTextConverter\\LeagueHtmlToMarkdownConverter";

    /// `new LeagueHtmlToMarkdownConverter()`: upstream's default
    /// `HtmlConverter`.
    pub fn new() -> Self {
        let mut options = PhpArray::new();
        options.insert("hard_break", Value::Bool(true));
        options.insert("strip_tags", Value::Bool(true));
        options.insert("remove_nodes", Value::from("head style"));
        Self::with_converter(HtmlConverter::new(&options))
    }

    /// `new LeagueHtmlToMarkdownConverter($converter)`.
    pub fn with_converter(converter: HtmlConverter) -> Self {
        Self {
            converter: Mutex::new(converter),
        }
    }
}

impl HtmlToTextConverterInterface for LeagueHtmlToMarkdownConverter {
    fn convert(&self, html: &[u8], _charset: &str) -> Result<Vec<u8>> {
        let mut converter = self
            .converter
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        converter.convert(html).map_err(|thrown| {
            let class = if thrown.class.ends_with("InvalidArgumentException") {
                Class::InvalidArgument
            } else {
                Class::Runtime
            };
            Error::new(class, thrown.message.to_string_lossy().into_owned())
        })
    }
}
