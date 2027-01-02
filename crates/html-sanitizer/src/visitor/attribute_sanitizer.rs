//! Port of Symfony\Component\HtmlSanitizer\Visitor\AttributeSanitizer:
//! the attribute sanitizer interface, and the URL, meta refresh and link
//! target sanitizers of the default configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Visitor/AttributeSanitizer/AttributeSanitizerInterface.php Visitor/AttributeSanitizer/UrlAttributeSanitizer.php Visitor/AttributeSanitizer/MetaRefreshAttributeSanitizer.php Visitor/AttributeSanitizer/LinkTargetAttributeSanitizer.php

use std::fmt::Debug;

use crate::html_sanitizer_config::HtmlSanitizerConfig;
use crate::text_sanitizer::string_sanitizer::html_lower;
use crate::text_sanitizer::url_sanitizer;

/// `AttributeSanitizerInterface`: attribute-specific sanitization.
pub trait AttributeSanitizer: Debug + Send + Sync {
    /// The element names supported, or `None` for all elements.
    fn supported_elements(&self) -> Option<Vec<String>>;

    /// The attribute names supported, or `None` for all attributes.
    fn supported_attributes(&self) -> Option<Vec<String>>;

    /// The sanitized value, or `None` to remove the attribute.
    fn sanitize_attribute(
        &self,
        element: &str,
        attribute: &str,
        value: &str,
        config: &HtmlSanitizerConfig,
    ) -> Option<String>;
}

/// ASCII whitespace as the HTML specification defines it.
const HTML_WHITESPACE: [char; 5] = [' ', '\t', '\n', '\x0C', '\r'];

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// The rules of the configuration for one kind of URL.
#[derive(Debug, Clone)]
struct UrlPolicy<'a> {
    config: &'a HtmlSanitizerConfig,
    schemes: Vec<String>,
    hosts: Option<&'a [String]>,
    allow_relative: bool,
}

impl<'a> UrlPolicy<'a> {
    fn link(config: &'a HtmlSanitizerConfig) -> Self {
        Self {
            config,
            schemes: config.get_allowed_link_schemes().to_vec(),
            hosts: config.get_allowed_link_hosts(),
            allow_relative: config.get_allow_relative_links(),
        }
    }

    /// The policy for media. A data URL has no host to check, and holds a
    /// document written by the author of the HTML: with a list of hosts,
    /// the elements that load a document do not allow it.
    fn media(config: &'a HtmlSanitizerConfig, element: &str) -> Self {
        let mut policy = Self {
            config,
            schemes: config.get_allowed_media_schemes().to_vec(),
            hosts: config.get_allowed_media_hosts(),
            allow_relative: config.get_allow_relative_medias(),
        };
        if policy.hosts.is_some()
            && matches!(
                element,
                "embed" | "frame" | "iframe" | "link" | "object" | "portal"
            )
        {
            policy.schemes.retain(|scheme| scheme != "data");
        }
        policy
    }

    fn sanitize(&self, url: &str) -> Option<String> {
        url_sanitizer::sanitize(
            Some(url),
            Some(&self.schemes),
            self.config.get_force_https_urls(),
            self.hosts,
            self.allow_relative,
        )
    }

    /// `sanitizeSrcset()`: the image candidates whose URL passes the
    /// policy, or `None` when none is left.
    ///
    /// See <https://html.spec.whatwg.org/multipage/images.html#parsing-a-srcset-attribute>.
    fn sanitize_srcset(&self, value: &str) -> Option<String> {
        let separators = |c: char| c == ',' || HTML_WHITESPACE.contains(&c);
        let mut candidates = Vec::new();
        let mut rest = value.trim_start_matches(separators);
        while !rest.is_empty() {
            let (url, after) = rest.split_at(rest.find(HTML_WHITESPACE).unwrap_or(rest.len()));
            // A URL may contain commas, so only trailing ones separate
            // candidates.
            let (url, descriptors, after) = if url.ends_with(',') {
                (url.trim_end_matches(','), String::new(), after)
            } else {
                let (descriptors, after) = srcset_descriptors(after);
                (url, descriptors, after)
            };
            rest = after.trim_start_matches(separators);
            // The rebuilt URL can end with a comma, as when an empty port is
            // dropped, which would turn the descriptors into another URL.
            let Some(url) = self.sanitize(url).filter(|url| !url.ends_with(',')) else {
                continue;
            };
            candidates.push(if descriptors.is_empty() {
                url
            } else {
                format!("{url} {descriptors}")
            });
        }
        (!candidates.is_empty()).then(|| candidates.join(", "))
    }
}

/// `consumeSrcsetDescriptors()`: the descriptors up to the next separating
/// comma, and the text after that comma.
///
/// Commas in parentheses do not separate; parentheses do not nest.
fn srcset_descriptors(value: &str) -> (String, &str) {
    let mut in_parentheses = false;
    let end = value.find(|c| {
        match c {
            '(' => in_parentheses = true,
            ')' => in_parentheses = false,
            _ => {}
        }
        c == ',' && !in_parentheses
    });
    let (consumed, rest) = end.map_or((value, ""), |end| (&value[..end], &value[end + 1..]));
    let descriptors: Vec<&str> = consumed
        .split(HTML_WHITESPACE)
        .filter(|descriptor| !descriptor.is_empty())
        .collect();
    (descriptors.join(" "), rest)
}

/// `UrlAttributeSanitizer`: URL attributes, with the link policy for
/// links, forms and citations and the media policy for the rest.
#[derive(Debug, Clone, Copy, Default)]
pub struct UrlAttributeSanitizer;

impl AttributeSanitizer for UrlAttributeSanitizer {
    fn supported_elements(&self) -> Option<Vec<String>> {
        None
    }

    fn supported_attributes(&self) -> Option<Vec<String>> {
        Some(owned(&[
            "src",
            "srcset",
            "imagesrcset",
            "href",
            "xlink:href",
            "lowsrc",
            "background",
            "ping",
            "action",
            "formaction",
            "poster",
            "cite",
            "data",
            "codebase",
            "archive",
            "longdesc",
            "attributename",
        ]))
    }

    fn sanitize_attribute(
        &self,
        element: &str,
        attribute: &str,
        value: &str,
        config: &HtmlSanitizerConfig,
    ) -> Option<String> {
        if attribute == "attributename" {
            // SVG animation elements can set the link of an element from
            // attributes that hold no URL otherwise.
            let animated = value.trim_matches(HTML_WHITESPACE);
            let is_link = ["href", "xlink:href"]
                .iter()
                .any(|link| animated.eq_ignore_ascii_case(link));
            return (!is_link).then(|| value.to_owned());
        }
        let policy = if matches!(element, "a" | "area")
            || matches!(attribute, "action" | "formaction" | "cite")
        {
            UrlPolicy::link(config)
        } else {
            UrlPolicy::media(config, element)
        };
        if matches!(attribute, "srcset" | "imagesrcset") {
            policy.sanitize_srcset(value)
        } else {
            // Browsers strip the spaces around the URL
            policy.sanitize(value.trim_matches(HTML_WHITESPACE))
        }
    }
}

/// `MetaRefreshAttributeSanitizer`: the URL in `<meta content>` of a
/// refresh (`5; url=...`).
///
/// The value is parsed as the "shared declarative refresh steps" of the
/// HTML specification do: the time can be fractional, the separator can be
/// a semicolon, a comma or whitespace, and the `url` keyword is optional.
/// The content of other meta types is kept, as long as a browser cannot
/// read it as a refresh.
#[derive(Debug, Clone, Copy, Default)]
pub struct MetaRefreshAttributeSanitizer;

/// `SKIPPABLE_CHARS_PATTERN`: controls, and Unicode whitespace and
/// invisible characters.
const fn is_skippable(c: char) -> bool {
    matches!(
        c,
        '\0'..=' '
            | '\x7F'..='\u{A0}'
            | '\u{1680}'
            | '\u{180E}'
            | '\u{2000}'..='\u{200F}'
            | '\u{2028}'..='\u{202F}'
            | '\u{205F}'..='\u{206F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

/// The `url=` keyword with the whitespace around the equals sign, and the
/// text after it.
fn split_url_keyword(value: &str) -> Option<(&str, &str)> {
    let after_name = value
        .split_at_checked(3)
        .filter(|(name, _)| name.eq_ignore_ascii_case("url"))?
        .1;
    let url = after_name
        .trim_start_matches(HTML_WHITESPACE)
        .strip_prefix('=')?
        .trim_start_matches(HTML_WHITESPACE);
    Some(value.split_at(value.len() - url.len()))
}

impl AttributeSanitizer for MetaRefreshAttributeSanitizer {
    fn supported_elements(&self) -> Option<Vec<String>> {
        Some(owned(&["meta"]))
    }

    fn supported_attributes(&self) -> Option<Vec<String>> {
        Some(owned(&["content"]))
    }

    fn sanitize_attribute(
        &self,
        _element: &str,
        _attribute: &str,
        value: &str,
        config: &HtmlSanitizerConfig,
    ) -> Option<String> {
        // A leading time is the only marker of a refresh: without one, the
        // value cannot trigger a navigation. Browsers can skip more than
        // ASCII whitespace before it.
        let from_time = value.trim_start_matches(|c: char| !matches!(c, '!'..='~'));
        let leading = &value[..value.len() - from_time.len()];
        let rest = from_time.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        if rest.len() == from_time.len() || !leading.chars().all(is_skippable) {
            return Some(value.to_owned());
        }
        // Nothing follows the time: the refresh reloads the document.
        if rest.is_empty() {
            return Some(value.to_owned());
        }
        // A semicolon, a comma or whitespace follows the time. Anything
        // else is dropped, so that an unknown spelling cannot pass a URL
        // that is not sanitized.
        let after_whitespace = rest.trim_start_matches(HTML_WHITESPACE);
        let target = after_whitespace
            .strip_prefix([';', ','])
            .unwrap_or(after_whitespace)
            .trim_start_matches(HTML_WHITESPACE);
        if target.len() == rest.len() {
            return None;
        }
        // An incomplete `url=` keyword is part of the URL and disables the
        // quote handling.
        let (keyword, url, strip_quotes) = match split_url_keyword(target) {
            Some((keyword, url)) => (keyword, url, true),
            None => ("", target, !target.starts_with(['u', 'U'])),
        };
        let prefix = &value[..value.len() - target.len() + keyword.len()];
        let quote = url
            .chars()
            .next()
            .filter(|c| strip_quotes && matches!(c, '"' | '\''));
        let (url, quote, trailing) = if let Some(quote) = quote {
            // Browsers disagree on whether the first or the last quote
            // closes the URL: all after the first one is dropped.
            let url = &url[1..];
            let url = url.split_once(quote).map_or(url, |(url, _)| url);
            (url, quote.to_string(), "")
        } else {
            let trimmed = url.trim_end_matches(HTML_WHITESPACE);
            (trimmed, String::new(), &url[trimmed.len()..])
        };
        // An empty URL is the URL of the document itself: a reload.
        if url.is_empty() {
            return Some(format!("{prefix}{quote}{quote}"));
        }
        let sanitized = UrlPolicy::link(config).sanitize(url)?;
        Some(format!("{prefix}{quote}{sanitized}{quote}{trailing}"))
    }
}

/// `LinkTargetAttributeSanitizer`: prevents links and forms from giving the
/// pages they open access to the current page.
///
/// Browsers expose the current page as `window.opener` when a link or a
/// form has the `opener` link type or a named target. Named targets become
/// `_blank`, which also prevents links and forms from navigating the frames
/// of the page.
#[derive(Debug, Clone, Copy, Default)]
pub struct LinkTargetAttributeSanitizer;

impl AttributeSanitizer for LinkTargetAttributeSanitizer {
    fn supported_elements(&self) -> Option<Vec<String>> {
        Some(owned(&["a", "area", "base", "form", "button", "input"]))
    }

    fn supported_attributes(&self) -> Option<Vec<String>> {
        Some(owned(&["rel", "target", "formtarget"]))
    }

    fn sanitize_attribute(
        &self,
        _element: &str,
        attribute: &str,
        value: &str,
        _config: &HtmlSanitizerConfig,
    ) -> Option<String> {
        if matches!(attribute, "target" | "formtarget") {
            let keyword = matches!(
                html_lower(value).as_str(),
                "" | "_blank" | "_self" | "_parent" | "_top"
            );
            return Some(if keyword { value } else { "_blank" }.to_owned());
        }
        let link_types = || {
            value
                .split(HTML_WHITESPACE)
                .filter(|link_type| !link_type.is_empty())
        };
        let kept: Vec<&str> = link_types()
            .filter(|link_type| html_lower(link_type) != "opener")
            .collect();
        if kept.len() == link_types().count() {
            return Some(value.to_owned());
        }
        (!kept.is_empty()).then(|| kept.join(" "))
    }
}
