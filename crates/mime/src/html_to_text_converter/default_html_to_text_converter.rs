//! Port of Symfony\Component\Mime\HtmlToTextConverter\DefaultHtmlToTextConverter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime HtmlToTextConverter/DefaultHtmlToTextConverter.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::Pcre;

use super::HtmlToTextConverterInterface;
use crate::exception::{Class, Error, Result};
use crate::php::charset::Charset;
use crate::php::html_entity::html_entity_decode;
use crate::php::strip_tags;

/// `{<(head|style)\b.*?</\1>}is`: the `<head>` and `<style>` elements.
static HEAD_OR_STYLE: LazyLock<std::result::Result<Pcre, String>> =
    LazyLock::new(|| Pcre::new(b"{<(head|style)\\b.*?</\\1>}is").map_err(|e| e.to_string()));

/// `DefaultHtmlToTextConverter`: the HTML without its `<head>` and
/// `<style>` elements, through `strip_tags()` and `html_entity_decode()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultHtmlToTextConverter;

impl DefaultHtmlToTextConverter {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mime\\HtmlToTextConverter\\DefaultHtmlToTextConverter";

    /// `new DefaultHtmlToTextConverter()`.
    pub fn new() -> Self {
        Self
    }
}

impl HtmlToTextConverterInterface for DefaultHtmlToTextConverter {
    fn convert(&self, html: &[u8], charset: &str) -> Result<Vec<u8>> {
        let pattern = HEAD_OR_STYLE
            .as_ref()
            .map_err(|e| Error::new(Class::Runtime, e.clone()))?;
        let html = pattern
            .replace(html, b"")
            .map_err(|e| Error::new(Class::Runtime, e.to_string()))?;
        let text = strip_tags(&html);
        if charset.eq_ignore_ascii_case("utf-8") {
            return Ok(html_entity_decode(&text));
        }
        // a charset unknown to mbstring: the text as it is
        let Some(charset) = Charset::from_name(charset) else {
            return Ok(text);
        };
        Ok(charset.encode(&html_entity_decode(charset.decode(&text).as_bytes())))
    }
}
