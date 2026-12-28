//! Port of Tests/HtmlSanitizerConfigTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Tests/HtmlSanitizerConfigTest.php

use std::sync::Arc;

use php2rs_rustfony_html_sanitizer::reference::{ATTRIBUTES, BODY_ELEMENTS, HEAD_ELEMENTS};
use php2rs_rustfony_html_sanitizer::{AttributeSanitizer, HtmlSanitizerConfig};

/// `getAllowedElements()` as `[element => [attribute, ...]]`.
fn allowed(config: &HtmlSanitizerConfig) -> Vec<(String, Vec<String>)> {
    config
        .get_allowed_elements()
        .iter()
        .map(|(element, attributes)| (element.clone(), attributes.iter().cloned().collect()))
        .collect()
}

/// The expected `getAllowedElements()`.
fn elements(list: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    list.iter()
        .map(|(element, attributes)| {
            (
                (*element).to_owned(),
                attributes.iter().map(|&a| a.to_owned()).collect(),
            )
        })
        .collect()
}

/// `getBlockedElements()`.
fn blocked(config: &HtmlSanitizerConfig) -> Vec<String> {
    config.get_blocked_elements().iter().cloned().collect()
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|&s| s.to_owned()).collect()
}

#[test]
fn testCreateEmpty() {
    let config = HtmlSanitizerConfig::new();
    assert_eq!(elements(&[]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
    assert_eq!(
        strings(&["http", "https", "mailto", "tel"]),
        config.get_allowed_link_schemes()
    );
    assert_eq!(None, config.get_allowed_link_hosts());
    assert_eq!(
        strings(&["http", "https", "data"]),
        config.get_allowed_media_schemes()
    );
    assert_eq!(None, config.get_allowed_media_hosts());
    assert!(!config.get_force_https_urls());
}

#[test]
fn testSimpleOptions() {
    let config = HtmlSanitizerConfig::new();
    assert_eq!(
        strings(&["http", "https", "mailto", "tel"]),
        config.get_allowed_link_schemes()
    );
    assert_eq!(None, config.get_allowed_link_hosts());
    assert_eq!(
        strings(&["http", "https", "data"]),
        config.get_allowed_media_schemes()
    );
    assert_eq!(None, config.get_allowed_media_hosts());
    assert!(!config.get_force_https_urls());

    let config = config.allow_link_schemes(&["http", "ftp"]);
    assert_eq!(strings(&["http", "ftp"]), config.get_allowed_link_schemes());

    let config = config.allow_link_hosts(Some(&["symfony.com", "example.com"]));
    assert_eq!(
        Some(strings(&["symfony.com", "example.com"]).as_slice()),
        config.get_allowed_link_hosts()
    );

    let config = config.allow_relative_links(true);
    assert!(config.get_allow_relative_links());

    let config = config.allow_media_schemes(&["https"]);
    assert_eq!(strings(&["https"]), config.get_allowed_media_schemes());

    let config = config.allow_media_hosts(Some(&["symfony.com"]));
    assert_eq!(
        Some(strings(&["symfony.com"]).as_slice()),
        config.get_allowed_media_hosts()
    );

    let config = config.allow_relative_medias(true);
    assert!(config.get_allow_relative_medias());

    let config = config.force_https_urls(true);
    assert!(config.get_force_https_urls());
}

#[test]
fn testAllowElement() {
    let config = HtmlSanitizerConfig::new().allow_element("div", ["style"]);
    assert_eq!(elements(&[("div", &["style"])]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowElementTwiceOverridesIt() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", ["style"])
        .allow_element("div", ["width"]);
    assert_eq!(elements(&[("div", &["width"])]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));

    // Allowing a blocked element should remove it from blocked
    let config = config.block_element("div");
    assert_eq!(strings(&["div"]), blocked(&config));

    let config = config.allow_element("div", ["width"]);
    assert_eq!(elements(&[("div", &["width"])]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowBlockedElementUnblocksIt() {
    let config = HtmlSanitizerConfig::new().block_element("div");
    assert_eq!(strings(&["div"]), blocked(&config));

    let config = config.allow_element("div", ["width"]);
    assert_eq!(elements(&[("div", &["width"])]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowSafeElements() {
    let config = HtmlSanitizerConfig::new()
        .block_element("span")
        .allow_safe_elements();

    let safe = |names: &[(&str, bool)]| -> Vec<String> {
        names
            .iter()
            .filter(|(_, safe)| *safe)
            .map(|(name, _)| (*name).to_owned())
            .collect()
    };
    let attributes = safe(ATTRIBUTES);
    let expected: Vec<(String, Vec<String>)> = safe(HEAD_ELEMENTS)
        .into_iter()
        .chain(safe(BODY_ELEMENTS))
        .filter(|element| !["html", "body"].contains(&element.as_str()))
        .map(|element| {
            let mut attributes = attributes.clone();
            if element == "map" {
                attributes.push("name".to_owned());
            }
            (element, attributes)
        })
        .collect();

    assert_eq!(expected, allowed(&config));
    assert_eq!(strings(&["html", "body"]), blocked(&config));
}

#[test]
fn testAllowStaticElements() {
    let config = HtmlSanitizerConfig::new()
        .block_element("span")
        .allow_static_elements();

    let all = |names: &[(&str, bool)]| -> Vec<String> {
        names.iter().map(|(name, _)| (*name).to_owned()).collect()
    };
    let attributes = all(ATTRIBUTES);
    let expected: Vec<(String, Vec<String>)> = all(HEAD_ELEMENTS)
        .into_iter()
        .chain(all(BODY_ELEMENTS))
        .map(|element| (element, attributes.clone()))
        .collect();

    assert_eq!(expected, allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowElementNoAttributes() {
    let config = HtmlSanitizerConfig::new().allow_element("div", []);
    assert_eq!(elements(&[("div", &[])]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowElementStandardAttributes() {
    let config = HtmlSanitizerConfig::new().allow_element("div", "*");
    let allowed = allowed(&config);
    assert_eq!(
        vec!["div"],
        allowed.iter().map(|(e, _)| e.as_str()).collect::<Vec<_>>()
    );
    assert_eq!(210, allowed[0].1.len());
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowElementStringAttribute() {
    let config = HtmlSanitizerConfig::new().allow_element("div", "width");
    assert_eq!(elements(&[("div", &["width"])]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testBlockElement() {
    let config = HtmlSanitizerConfig::new().block_element("div");
    assert_eq!(strings(&["div"]), blocked(&config));
}

#[test]
fn testBlockElementDisallowsIt() {
    let config = HtmlSanitizerConfig::new().allow_element("div", "width");
    assert_eq!(elements(&[("div", &["width"])]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));

    let config = config.block_element("div");
    assert_eq!(elements(&[]), allowed(&config));
    assert_eq!(strings(&["div"]), blocked(&config));
}

#[test]
fn testDropAllowedElement() {
    let config = HtmlSanitizerConfig::new().allow_element("div", "width");
    assert_eq!(elements(&[("div", &["width"])]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));

    let config = config.drop_element("div");
    assert_eq!(elements(&[]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testDropBlockedElement() {
    let config = HtmlSanitizerConfig::new().block_element("div");
    assert_eq!(elements(&[]), allowed(&config));
    assert_eq!(strings(&["div"]), blocked(&config));

    let config = config.drop_element("div");
    assert_eq!(elements(&[]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowAttributeNoElement() {
    let config = HtmlSanitizerConfig::new().allow_attribute("width", "div");
    assert_eq!(elements(&[]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowAttributeAllowedElement() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", [])
        .allow_attribute("width", "div");
    assert_eq!(elements(&[("div", &["width"])]), allowed(&config));
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowAttributeAllElements() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", [])
        .allow_element("section", [])
        .allow_attribute("width", "*");
    assert_eq!(
        elements(&[("div", &["width"]), ("section", &["width"])]),
        allowed(&config)
    );
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowAttributeElementsArray() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", [])
        .allow_element("section", [])
        .allow_attribute("width", ["section"]);
    assert_eq!(
        elements(&[("div", &[]), ("section", &["width"])]),
        allowed(&config)
    );
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowAttributeElementsString() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", [])
        .allow_element("section", [])
        .allow_attribute("width", "section");
    assert_eq!(
        elements(&[("div", &[]), ("section", &["width"])]),
        allowed(&config)
    );
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testAllowAttributeOverridesIt() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", [])
        .allow_element("section", []);

    let config = config.allow_attribute("width", "div");
    assert_eq!(
        elements(&[("div", &["width"]), ("section", &[])]),
        allowed(&config)
    );
    assert_eq!(Vec::<String>::new(), blocked(&config));

    let config = config.allow_attribute("width", "section");
    assert_eq!(
        elements(&[("div", &[]), ("section", &["width"])]),
        allowed(&config)
    );
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

/// `allowElement('div', 'width')->allowElement('section', 'width')`.
fn div_and_section_with_width() -> HtmlSanitizerConfig {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", "width")
        .allow_element("section", "width");
    assert_eq!(
        elements(&[("div", &["width"]), ("section", &["width"])]),
        allowed(&config)
    );
    assert_eq!(Vec::<String>::new(), blocked(&config));
    config
}

#[test]
fn testDropAllowedAttributeAllowedElementsArray() {
    let config = div_and_section_with_width().drop_attribute("width", ["div"]);
    assert_eq!(
        elements(&[("div", &[]), ("section", &["width"])]),
        allowed(&config)
    );
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testDropAllowedAttributeAllowedElementString() {
    let config = div_and_section_with_width().drop_attribute("width", "section");
    assert_eq!(
        elements(&[("div", &["width"]), ("section", &[])]),
        allowed(&config)
    );
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

#[test]
fn testDropAllowedAttributeAllElements() {
    let config = div_and_section_with_width().drop_attribute("width", "*");
    assert_eq!(
        elements(&[("div", &[]), ("section", &[])]),
        allowed(&config)
    );
    assert_eq!(Vec::<String>::new(), blocked(&config));
}

/// The anonymous sanitizer of `testWithWithoutAttributeSanitizer`.
#[derive(Debug)]
struct EmptySanitizer;

impl AttributeSanitizer for EmptySanitizer {
    fn supported_elements(&self) -> Option<Vec<String>> {
        None
    }

    fn supported_attributes(&self) -> Option<Vec<String>> {
        None
    }

    fn sanitize_attribute(
        &self,
        _: &str,
        _: &str,
        _: &str,
        _: &HtmlSanitizerConfig,
    ) -> Option<String> {
        Some(String::new())
    }
}

#[test]
fn testWithWithoutAttributeSanitizer() {
    let sanitizer: Arc<dyn AttributeSanitizer> = Arc::new(EmptySanitizer);
    let contains = |config: &HtmlSanitizerConfig| {
        config
            .get_attribute_sanitizers()
            .iter()
            .any(|s| Arc::ptr_eq(s, &sanitizer))
    };

    let config = HtmlSanitizerConfig::new().with_attribute_sanitizer(Arc::clone(&sanitizer));
    assert!(contains(&config));

    let config = config.without_attribute_sanitizer(&sanitizer);
    assert!(!contains(&config));
}
