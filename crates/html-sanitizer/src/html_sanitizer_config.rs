//! Port of Symfony\Component\HtmlSanitizer\HtmlSanitizerConfig.php and
//! HtmlSanitizerAction.php: the immutable sanitizer configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer HtmlSanitizerConfig.php HtmlSanitizerAction.php

use std::fmt;
use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};

use crate::reference::{ATTRIBUTES, BODY_ELEMENTS, HEAD_ELEMENTS};
use crate::visitor::attribute_sanitizer::{
    AttributeSanitizer, LinkTargetAttributeSanitizer, MetaRefreshAttributeSanitizer,
    UrlAttributeSanitizer,
};

/// `HtmlSanitizerAction`: what happens to an element that is not allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HtmlSanitizerAction {
    /// Removes the element and its children.
    Drop,
    /// Removes the element but keeps its children.
    Block,
    /// Keeps the element (without attributes when it is not configured).
    Allow,
}

impl HtmlSanitizerAction {
    /// The enum's backed value.
    pub fn value(self) -> &'static str {
        match self {
            Self::Drop => "drop",
            Self::Block => "block",
            Self::Allow => "allow",
        }
    }
}

/// `\InvalidArgumentException`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidArgument(pub String);

impl fmt::Display for InvalidArgument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InvalidArgument {}

/// PHP's `array|string` argument of names: `'*'` for all, else names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Names {
    All,
    List(Vec<String>),
}

impl From<&str> for Names {
    fn from(name: &str) -> Self {
        if name == "*" {
            Self::All
        } else {
            Self::List(vec![name.to_owned()])
        }
    }
}

impl<const N: usize> From<[&str; N]> for Names {
    fn from(names: [&str; N]) -> Self {
        Self::List(names.iter().map(|&n| n.to_owned()).collect())
    }
}

impl From<&[&str]> for Names {
    fn from(names: &[&str]) -> Self {
        Self::List(names.iter().map(|&n| n.to_owned()).collect())
    }
}

impl From<Vec<String>> for Names {
    fn from(names: Vec<String>) -> Self {
        Self::List(names)
    }
}

/// `HtmlSanitizerConfig`. Every `with`-style method returns a changed
/// copy.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP properties"
)]
pub struct HtmlSanitizerConfig {
    default_action: HtmlSanitizerAction,
    dropped_elements: IndexSet<String>,
    blocked_elements: IndexSet<String>,
    allowed_elements: IndexMap<String, IndexSet<String>>,
    forced_attributes: IndexMap<String, IndexMap<String, String>>,
    allowed_link_schemes: Vec<String>,
    allowed_link_hosts: Option<Vec<String>>,
    allow_relative_links: bool,
    allowed_media_schemes: Vec<String>,
    allowed_media_hosts: Option<Vec<String>>,
    allow_relative_medias: bool,
    force_https_urls: bool,
    attribute_sanitizers: Vec<Arc<dyn AttributeSanitizer>>,
    max_input_length: i64,
}

impl Default for HtmlSanitizerConfig {
    fn default() -> Self {
        Self::new()
    }
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|&n| n.to_owned()).collect()
}

impl HtmlSanitizerConfig {
    pub fn new() -> Self {
        Self {
            default_action: HtmlSanitizerAction::Drop,
            dropped_elements: IndexSet::new(),
            blocked_elements: IndexSet::new(),
            allowed_elements: IndexMap::new(),
            forced_attributes: IndexMap::new(),
            allowed_link_schemes: strings(&["http", "https", "mailto", "tel"]),
            allowed_link_hosts: None,
            allow_relative_links: false,
            allowed_media_schemes: strings(&["http", "https", "data"]),
            allowed_media_hosts: None,
            allow_relative_medias: false,
            force_https_urls: false,
            attribute_sanitizers: vec![
                Arc::new(UrlAttributeSanitizer),
                Arc::new(MetaRefreshAttributeSanitizer),
                Arc::new(LinkTargetAttributeSanitizer),
            ],
            max_input_length: 20_000,
        }
    }

    /// `defaultAction()`: the action for elements that are not configured.
    #[must_use]
    pub fn default_action(&self, action: HtmlSanitizerAction) -> Self {
        let mut clone = self.clone();
        clone.default_action = action;
        clone
    }

    /// `allowStaticElements()`: all W3C head and body elements, with all
    /// their attributes.
    #[must_use]
    pub fn allow_static_elements(&self) -> Self {
        HEAD_ELEMENTS
            .iter()
            .chain(BODY_ELEMENTS)
            .fold(self.clone(), |config, (element, _)| {
                config.allow_element(element, Names::All)
            })
    }

    /// `allowSafeElements()`: the safe W3C elements with the safe
    /// attributes.
    #[must_use]
    pub fn allow_safe_elements(&self) -> Self {
        let attributes: Vec<String> = ATTRIBUTES
            .iter()
            .filter(|(_, safe)| *safe)
            .map(|(name, _)| (*name).to_owned())
            .collect();
        HEAD_ELEMENTS
            .iter()
            .chain(BODY_ELEMENTS)
            .filter(|(_, safe)| *safe)
            .fold(self.clone(), |config, (element, _)| {
                let mut attributes = attributes.clone();
                // usemap finds an image map by its name, and browsers
                // expose no named property for map elements.
                if *element == "map" {
                    attributes.push("name".to_owned());
                }
                config.allow_element(element, attributes)
            })
            // Browsers merge the attributes of html and body into the
            // elements of the page, so only their content is kept.
            .block_element("html")
            .block_element("body")
    }

    #[must_use]
    pub fn allow_link_schemes(&self, schemes: &[&str]) -> Self {
        let mut clone = self.clone();
        clone.allowed_link_schemes = strings(schemes);
        clone
    }

    #[must_use]
    pub fn allow_link_hosts(&self, hosts: Option<&[&str]>) -> Self {
        let mut clone = self.clone();
        clone.allowed_link_hosts = hosts.map(strings);
        clone
    }

    #[must_use]
    pub fn allow_relative_links(&self, allow: bool) -> Self {
        let mut clone = self.clone();
        clone.allow_relative_links = allow;
        clone
    }

    #[must_use]
    pub fn allow_media_schemes(&self, schemes: &[&str]) -> Self {
        let mut clone = self.clone();
        clone.allowed_media_schemes = strings(schemes);
        clone
    }

    /// `allowMediaHosts()`: the hosts allowed in media URLs, `None` for
    /// all of them.
    ///
    /// When a list is given, data URLs are dropped as well from the
    /// elements that load a document or a stylesheet: `embed`, `frame`,
    /// `iframe`, `link`, `object` and `portal`.
    #[must_use]
    pub fn allow_media_hosts(&self, hosts: Option<&[&str]>) -> Self {
        let mut clone = self.clone();
        clone.allowed_media_hosts = hosts.map(strings);
        clone
    }

    #[must_use]
    pub fn allow_relative_medias(&self, allow: bool) -> Self {
        let mut clone = self.clone();
        clone.allow_relative_medias = allow;
        clone
    }

    #[must_use]
    pub fn force_https_urls(&self, force: bool) -> Self {
        let mut clone = self.clone();
        clone.force_https_urls = force;
        clone
    }

    /// `allowElement()`: allows the element with these attributes (`"*"`:
    /// all W3C attributes), and takes it off the blocked and dropped lists.
    #[must_use]
    pub fn allow_element(&self, element: &str, attributes: impl Into<Names>) -> Self {
        let mut clone = self.clone();
        clone.blocked_elements.shift_remove(element);
        clone.dropped_elements.shift_remove(element);
        let attributes: IndexSet<String> = match attributes.into() {
            Names::All => ATTRIBUTES.iter().map(|(n, _)| (*n).to_owned()).collect(),
            Names::List(list) => list.into_iter().collect(),
        };
        clone
            .allowed_elements
            .insert(element.to_owned(), attributes);
        clone
    }

    /// `blockElement()`: removes the element but keeps its children.
    #[must_use]
    pub fn block_element(&self, element: &str) -> Self {
        let mut clone = self.clone();
        clone.allowed_elements.shift_remove(element);
        clone.dropped_elements.shift_remove(element);
        clone.blocked_elements.insert(element.to_owned());
        clone
    }

    /// `dropElement()`: removes the element and its children.
    #[must_use]
    pub fn drop_element(&self, element: &str) -> Self {
        let mut clone = self.clone();
        clone.allowed_elements.shift_remove(element);
        clone.blocked_elements.shift_remove(element);
        clone.dropped_elements.insert(element.to_owned());
        clone
    }

    /// `allowAttribute()`: allows the attribute on these allowed elements
    /// (`"*"`: all) and removes it from the other allowed elements.
    #[must_use]
    pub fn allow_attribute(&self, attribute: &str, elements: impl Into<Names>) -> Self {
        let mut clone = self.clone();
        let elements = elements.into();
        for (element, attributes) in &mut clone.allowed_elements {
            let allowed = match &elements {
                Names::All => true,
                Names::List(list) => list.contains(element),
            };
            if allowed {
                attributes.insert(attribute.to_owned());
            } else {
                attributes.shift_remove(attribute);
            }
        }
        clone
    }

    /// `dropAttribute()`: removes the attribute from these allowed
    /// elements (`"*"`: all).
    #[must_use]
    pub fn drop_attribute(&self, attribute: &str, elements: impl Into<Names>) -> Self {
        let mut clone = self.clone();
        let elements = elements.into();
        for (element, attributes) in &mut clone.allowed_elements {
            let dropped = match &elements {
                Names::All => true,
                Names::List(list) => list.contains(element),
            };
            if dropped {
                attributes.shift_remove(attribute);
            }
        }
        clone
    }

    /// `forceAttribute()`: sets the attribute on every kept element of
    /// this name, over the input's value.
    #[must_use]
    pub fn force_attribute(&self, element: &str, attribute: &str, value: &str) -> Self {
        let mut clone = self.clone();
        clone
            .forced_attributes
            .entry(element.to_owned())
            .or_default()
            .insert(attribute.to_owned(), value.to_owned());
        clone
    }

    #[must_use]
    pub fn with_attribute_sanitizer(&self, sanitizer: Arc<dyn AttributeSanitizer>) -> Self {
        let mut clone = self.clone();
        clone.attribute_sanitizers.push(sanitizer);
        clone
    }

    /// `withoutAttributeSanitizer()`: removes this instance.
    #[must_use]
    pub fn without_attribute_sanitizer(&self, sanitizer: &Arc<dyn AttributeSanitizer>) -> Self {
        let mut clone = self.clone();
        clone
            .attribute_sanitizers
            .retain(|current| !Arc::ptr_eq(current, sanitizer));
        clone
    }

    /// `withMaxInputLength()`: inputs longer than this many bytes are cut;
    /// -1 for no limit.
    ///
    /// # Errors
    ///
    /// [`InvalidArgument`] for a value below -1.
    pub fn with_max_input_length(&self, max_input_length: i64) -> Result<Self, InvalidArgument> {
        if max_input_length < -1 {
            return Err(InvalidArgument(format!(
                "The maximum input length must be greater than -1, \"{max_input_length}\" given."
            )));
        }
        let mut clone = self.clone();
        clone.max_input_length = max_input_length;
        Ok(clone)
    }

    pub fn get_max_input_length(&self) -> i64 {
        self.max_input_length
    }

    pub fn get_default_action(&self) -> HtmlSanitizerAction {
        self.default_action
    }

    pub fn get_allowed_elements(&self) -> &IndexMap<String, IndexSet<String>> {
        &self.allowed_elements
    }

    pub fn get_blocked_elements(&self) -> &IndexSet<String> {
        &self.blocked_elements
    }

    pub fn get_dropped_elements(&self) -> &IndexSet<String> {
        &self.dropped_elements
    }

    pub fn get_forced_attributes(&self) -> &IndexMap<String, IndexMap<String, String>> {
        &self.forced_attributes
    }

    pub fn get_allowed_link_schemes(&self) -> &[String] {
        &self.allowed_link_schemes
    }

    pub fn get_allowed_link_hosts(&self) -> Option<&[String]> {
        self.allowed_link_hosts.as_deref()
    }

    pub fn get_allow_relative_links(&self) -> bool {
        self.allow_relative_links
    }

    pub fn get_allowed_media_schemes(&self) -> &[String] {
        &self.allowed_media_schemes
    }

    pub fn get_allowed_media_hosts(&self) -> Option<&[String]> {
        self.allowed_media_hosts.as_deref()
    }

    pub fn get_allow_relative_medias(&self) -> bool {
        self.allow_relative_medias
    }

    pub fn get_force_https_urls(&self) -> bool {
        self.force_https_urls
    }

    pub fn get_attribute_sanitizers(&self) -> &[Arc<dyn AttributeSanitizer>] {
        &self.attribute_sanitizers
    }
}
