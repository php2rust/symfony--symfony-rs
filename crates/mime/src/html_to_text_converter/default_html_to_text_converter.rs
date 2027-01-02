//! Port of Symfony\Component\Mime\HtmlToTextConverter\DefaultHtmlToTextConverter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime HtmlToTextConverter/DefaultHtmlToTextConverter.php

use super::HtmlToTextConverterInterface;
use crate::exception::Result;
use crate::php::charset::Charset;
use crate::php::html_entity::html_entity_decode;
use crate::php::strip_tags;

/// `\w`.
fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// `preg_match('{<(head|style)\b}i')` from `offset`, with the names of
/// `tags`: the position of the `<`, and the index of the name.
fn find_tag(html: &[u8], offset: usize, tags: &[&[u8]]) -> Option<(usize, usize)> {
    (offset..html.len())
        .filter(|&at| html[at] == b'<')
        .find_map(|at| {
            let name = &html[at + 1..];
            let tag = tags.iter().position(|tag| {
                name.get(..tag.len())
                    .is_some_and(|found| found.eq_ignore_ascii_case(tag))
                    && !name.get(tag.len()).is_some_and(|&b| is_word(b))
            })?;
            Some((at, tag))
        })
}

/// `stripos($html, '</'.$tag.'>', $offset)`.
fn find_end(html: &[u8], offset: usize, tag: &[u8]) -> Option<usize> {
    let end = [b"</", tag, b">"].concat();
    html[offset..]
        .windows(end.len())
        .position(|found| found.eq_ignore_ascii_case(&end))
        .map(|at| offset + at)
}

/// The HTML without its `<head>` and `<style>` elements.
fn without_head_and_style(html: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(html.len());
    let mut offset = 0;
    let mut tags: Vec<&[u8]> = vec![b"head", b"style"];
    while let Some((start, index)) = find_tag(html, offset, &tags) {
        let tag = tags[index];
        // when a tag isn't closed, the next ones with the same name aren't either
        let Some(end) = find_end(html, start + 1 + tag.len(), tag) else {
            tags.remove(index);
            continue;
        };
        text.extend_from_slice(&html[offset..start]);
        offset = end + tag.len() + 3;
    }
    text.extend_from_slice(&html[offset..]);
    text
}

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
        let text = strip_tags(&without_head_and_style(html));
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
