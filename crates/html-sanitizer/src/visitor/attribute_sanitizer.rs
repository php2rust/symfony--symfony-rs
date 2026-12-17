//! Port of Symfony\Component\HtmlSanitizer\Visitor\AttributeSanitizer:
//! the attribute sanitizer interface, and the URL and meta refresh
//! sanitizers of the default configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Visitor/AttributeSanitizer/AttributeSanitizerInterface.php Visitor/AttributeSanitizer/UrlAttributeSanitizer.php Visitor/AttributeSanitizer/MetaRefreshAttributeSanitizer.php

use std::fmt::Debug;
use std::sync::LazyLock;

use regex::bytes::Regex;

use crate::html_sanitizer_config::HtmlSanitizerConfig;
use crate::text_sanitizer::{built_in, url_sanitizer};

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

/// `UrlAttributeSanitizer`: URL attributes, with the link policy for
/// links, forms and citations and the media policy for the rest.
#[derive(Debug, Clone, Copy, Default)]
pub struct UrlAttributeSanitizer;

impl AttributeSanitizer for UrlAttributeSanitizer {
    fn supported_elements(&self) -> Option<Vec<String>> {
        None
    }

    fn supported_attributes(&self) -> Option<Vec<String>> {
        Some(
            [
                "src",
                "href",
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
            ]
            .map(str::to_owned)
            .to_vec(),
        )
    }

    fn sanitize_attribute(
        &self,
        element: &str,
        attribute: &str,
        value: &str,
        config: &HtmlSanitizerConfig,
    ) -> Option<String> {
        if matches!(element, "a" | "area") || matches!(attribute, "action" | "formaction" | "cite")
        {
            return link_url(value, config);
        }
        url_sanitizer::sanitize(
            Some(value),
            Some(config.get_allowed_media_schemes()),
            config.get_force_https_urls(),
            config.get_allowed_media_hosts(),
            config.get_allow_relative_medias(),
        )
    }
}

fn link_url(value: &str, config: &HtmlSanitizerConfig) -> Option<String> {
    url_sanitizer::sanitize(
        Some(value),
        Some(config.get_allowed_link_schemes()),
        config.get_force_https_urls(),
        config.get_allowed_link_hosts(),
        config.get_allow_relative_links(),
    )
}

/// The prefix of `/^(\s*\d+\s*[;,]\s*url\s*=\s*)(["\']?)(.+?)\2(\s*)$/i`.
const REFRESH_PREFIX: &str = r"(?i-u)^((?:[ \t\n\x0B\x0C\r])*[0-9]+(?:[ \t\n\x0B\x0C\r])*[;,](?:[ \t\n\x0B\x0C\r])*url(?:[ \t\n\x0B\x0C\r])*=(?:[ \t\n\x0B\x0C\r])*)";

/// The pattern with `\2` as `"`, as `'` and as empty, in the order PCRE
/// tries them (`["\']?` is greedy).
static REFRESH: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    let rest =
        |quote: &str| format!(r"{REFRESH_PREFIX}({quote})(.+?){quote}((?:[ \t\n\x0B\x0C\r])*)\n?$");
    [rest("\""), rest("'"), rest("")].map(|p| built_in(&p))
});

/// `MetaRefreshAttributeSanitizer`: the URL in `<meta content>` of a
/// refresh (`5; url=...`); other content is kept.
#[derive(Debug, Clone, Copy, Default)]
pub struct MetaRefreshAttributeSanitizer;

impl AttributeSanitizer for MetaRefreshAttributeSanitizer {
    fn supported_elements(&self) -> Option<Vec<String>> {
        Some(vec!["meta".to_owned()])
    }

    fn supported_attributes(&self) -> Option<Vec<String>> {
        Some(vec!["content".to_owned()])
    }

    fn sanitize_attribute(
        &self,
        _element: &str,
        _attribute: &str,
        value: &str,
        config: &HtmlSanitizerConfig,
    ) -> Option<String> {
        let Some(m) = REFRESH.iter().find_map(|r| r.captures(value.as_bytes())) else {
            return Some(value.to_owned());
        };
        let group = |i: usize| String::from_utf8_lossy(&m[i]).into_owned();
        let sanitized = link_url(&group(3), config)?;
        Some(format!(
            "{}{}{sanitized}{}{}",
            group(1),
            group(2),
            group(2),
            group(4)
        ))
    }
}
