//! Port of Symfony\Component\WebLink\Link.php: a PSR-13 link (an
//! `EvolvableLinkInterface`): a target, its relations and its attributes.
//! Each `with*()` method returns a changed copy, as PHP's `clone` does.
//!
//! The relations are kept as PHP keeps them, as the keys of an array:
//! adding a relation again keeps its place. An attribute value is any PHP
//! value of the types `withAttribute()` takes (string, `Stringable`,
//! int, float, bool, array).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link Link.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};

/// `Symfony\Component\WebLink\Link`.
pub const CLASS: &str = "Symfony\\Component\\WebLink\\Link";

/// `Psr\Link\LinkInterface`.
pub const LINK_INTERFACE: &str = "Psr\\Link\\LinkInterface";

/// `Psr\Link\EvolvableLinkInterface`.
pub const EVOLVABLE_LINK_INTERFACE: &str = "Psr\\Link\\EvolvableLinkInterface";

/// `Link`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Link {
    rel: Vec<String>,
    attributes: PhpArray,
    href: String,
}

impl Link {
    /// A link with its relations (each once) and attributes, made at once
    /// (upstream's closure bound to `Link`).
    pub(crate) fn from_parts(href: String, rels: Vec<String>, attributes: PhpArray) -> Self {
        Self {
            rel: rels,
            attributes,
            href,
        }
    }

    pub const REL_ABOUT: &str = "about";
    pub const REL_ACL: &str = "acl";
    pub const REL_ALTERNATE: &str = "alternate";
    pub const REL_AMPHTML: &str = "amphtml";
    pub const REL_APPENDIX: &str = "appendix";
    pub const REL_APPLE_TOUCH_ICON: &str = "apple-touch-icon";
    pub const REL_APPLE_TOUCH_STARTUP_IMAGE: &str = "apple-touch-startup-image";
    pub const REL_ARCHIVES: &str = "archives";
    pub const REL_AUTHOR: &str = "author";
    pub const REL_BLOCKED_BY: &str = "blocked-by";
    pub const REL_BOOKMARK: &str = "bookmark";
    pub const REL_CANONICAL: &str = "canonical";
    pub const REL_CHAPTER: &str = "chapter";
    pub const REL_CITE_AS: &str = "cite-as";
    pub const REL_COLLECTION: &str = "collection";
    pub const REL_CONTENTS: &str = "contents";
    pub const REL_CONVERTEDFROM: &str = "convertedfrom";
    pub const REL_COPYRIGHT: &str = "copyright";
    pub const REL_CREATE_FORM: &str = "create-form";
    pub const REL_CURRENT: &str = "current";
    pub const REL_DESCRIBEDBY: &str = "describedby";
    pub const REL_DESCRIBES: &str = "describes";
    pub const REL_DISCLOSURE: &str = "disclosure";
    pub const REL_DNS_PREFETCH: &str = "dns-prefetch";
    pub const REL_DUPLICATE: &str = "duplicate";
    pub const REL_EDIT: &str = "edit";
    pub const REL_EDIT_FORM: &str = "edit-form";
    pub const REL_EDIT_MEDIA: &str = "edit-media";
    pub const REL_ENCLOSURE: &str = "enclosure";
    pub const REL_EXTERNAL: &str = "external";
    pub const REL_FIRST: &str = "first";
    pub const REL_GLOSSARY: &str = "glossary";
    pub const REL_HELP: &str = "help";
    pub const REL_HOSTS: &str = "hosts";
    pub const REL_HUB: &str = "hub";
    pub const REL_ICON: &str = "icon";
    pub const REL_INDEX: &str = "index";
    pub const REL_INTERVALAFTER: &str = "intervalafter";
    pub const REL_INTERVALBEFORE: &str = "intervalbefore";
    pub const REL_INTERVALCONTAINS: &str = "intervalcontains";
    pub const REL_INTERVALDISJOINT: &str = "intervaldisjoint";
    pub const REL_INTERVALDURING: &str = "intervalduring";
    pub const REL_INTERVALEQUALS: &str = "intervalequals";
    pub const REL_INTERVALFINISHEDBY: &str = "intervalfinishedby";
    pub const REL_INTERVALFINISHES: &str = "intervalfinishes";
    pub const REL_INTERVALIN: &str = "intervalin";
    pub const REL_INTERVALMEETS: &str = "intervalmeets";
    pub const REL_INTERVALMETBY: &str = "intervalmetby";
    pub const REL_INTERVALOVERLAPPEDBY: &str = "intervaloverlappedby";
    pub const REL_INTERVALOVERLAPS: &str = "intervaloverlaps";
    pub const REL_INTERVALSTARTEDBY: &str = "intervalstartedby";
    pub const REL_INTERVALSTARTS: &str = "intervalstarts";
    pub const REL_ITEM: &str = "item";
    pub const REL_LAST: &str = "last";
    pub const REL_LATEST_VERSION: &str = "latest-version";
    pub const REL_LICENSE: &str = "license";
    pub const REL_LINKSET: &str = "linkset";
    pub const REL_LRDD: &str = "lrdd";
    pub const REL_MANIFEST: &str = "manifest";
    pub const REL_MASK_ICON: &str = "mask-icon";
    pub const REL_MEDIA_FEED: &str = "media-feed";
    pub const REL_MEMENTO: &str = "memento";
    pub const REL_MICROPUB: &str = "micropub";
    pub const REL_MODULEPRELOAD: &str = "modulepreload";
    pub const REL_MONITOR: &str = "monitor";
    pub const REL_MONITOR_GROUP: &str = "monitor-group";
    pub const REL_NEXT: &str = "next";
    pub const REL_NEXT_ARCHIVE: &str = "next-archive";
    pub const REL_NOFOLLOW: &str = "nofollow";
    pub const REL_NOOPENER: &str = "noopener";
    pub const REL_NOREFERRER: &str = "noreferrer";
    pub const REL_OPENER: &str = "opener";
    pub const REL_OPENID_2_LOCAL_ID: &str = "openid2.local_id";
    pub const REL_OPENID_2_PROVIDER: &str = "openid2.provider";
    pub const REL_ORIGINAL: &str = "original";
    pub const REL_P_3_PV_1: &str = "p3pv1";
    pub const REL_PAYMENT: &str = "payment";
    pub const REL_PINGBACK: &str = "pingback";
    pub const REL_PRECONNECT: &str = "preconnect";
    pub const REL_PREDECESSOR_VERSION: &str = "predecessor-version";
    pub const REL_PREFETCH: &str = "prefetch";
    pub const REL_PRELOAD: &str = "preload";
    pub const REL_PRERENDER: &str = "prerender";
    pub const REL_PREV: &str = "prev";
    pub const REL_PREVIEW: &str = "preview";
    pub const REL_PREVIOUS: &str = "previous";
    pub const REL_PREV_ARCHIVE: &str = "prev-archive";
    pub const REL_PRIVACY_POLICY: &str = "privacy-policy";
    pub const REL_PROFILE: &str = "profile";
    pub const REL_PUBLICATION: &str = "publication";
    pub const REL_RELATED: &str = "related";
    pub const REL_RESTCONF: &str = "restconf";
    pub const REL_REPLIES: &str = "replies";
    pub const REL_RULEINPUT: &str = "ruleinput";
    pub const REL_SEARCH: &str = "search";
    pub const REL_SECTION: &str = "section";
    pub const REL_SELF: &str = "self";
    pub const REL_SERVICE: &str = "service";
    pub const REL_SERVICE_DESC: &str = "service-desc";
    pub const REL_SERVICE_DOC: &str = "service-doc";
    pub const REL_SERVICE_META: &str = "service-meta";
    pub const REL_SIPTRUNKINGCAPABILITY: &str = "siptrunkingcapability";
    pub const REL_SPONSORED: &str = "sponsored";
    pub const REL_START: &str = "start";
    pub const REL_STATUS: &str = "status";
    pub const REL_STYLESHEET: &str = "stylesheet";
    pub const REL_SUBSECTION: &str = "subsection";
    pub const REL_SUCCESSOR_VERSION: &str = "successor-version";
    pub const REL_SUNSET: &str = "sunset";
    pub const REL_TAG: &str = "tag";
    pub const REL_TERMS_OF_SERVICE: &str = "terms-of-service";
    pub const REL_TIMEGATE: &str = "timegate";
    pub const REL_TIMEMAP: &str = "timemap";
    pub const REL_TYPE: &str = "type";
    pub const REL_UGC: &str = "ugc";
    pub const REL_UP: &str = "up";
    pub const REL_VERSION_HISTORY: &str = "version-history";
    pub const REL_VIA: &str = "via";
    pub const REL_WEBMENTION: &str = "webmention";
    pub const REL_WORKING_COPY: &str = "working-copy";
    pub const REL_WORKING_COPY_OF: &str = "working-copy-of";
    pub const REL_MERCURE: &str = "mercure";
    pub const AS_FETCH: &str = "fetch";
    pub const AS_FONT: &str = "font";
    pub const AS_IMAGE: &str = "image";
    pub const AS_TRACK: &str = "track";
    pub const AS_SCRIPT: &str = "script";
    pub const AS_STYLE: &str = "style";
    pub const AS_AUDIOWORKLET: &str = "audioworklet";
    pub const AS_JSON: &str = "json";
    pub const AS_PAINTWORKLET: &str = "paintworklet";
    pub const AS_SERVICEWORKER: &str = "serviceworker";
    pub const AS_SHAREDWORKER: &str = "sharedworker";
    pub const AS_TEXT: &str = "text";
    pub const AS_WORKER: &str = "worker";

    /// `new Link($rel, $href)`.
    #[must_use]
    pub fn new(rel: Option<&str>, href: &str) -> Self {
        let mut link = Self {
            href: href.to_owned(),
            ..Self::default()
        };
        if let Some(rel) = rel {
            link.add_rel(rel);
        }
        link
    }

    fn add_rel(&mut self, rel: &str) {
        if !self.rel.iter().any(|r| r == rel) {
            self.rel.push(rel.to_owned());
        }
    }

    /// `getHref()`.
    #[must_use]
    pub fn get_href(&self) -> &str {
        &self.href
    }

    /// `isTemplated()`: the target has a `{` or a `}`.
    #[must_use]
    pub fn is_templated(&self) -> bool {
        self.href.contains(['{', '}'])
    }

    /// `getRels()`.
    #[must_use]
    pub fn get_rels(&self) -> Vec<String> {
        self.rel.clone()
    }

    /// `getAttributes()`.
    #[must_use]
    pub fn get_attributes(&self) -> &PhpArray {
        &self.attributes
    }

    /// `withHref($href)`.
    #[must_use]
    pub fn with_href(&self, href: &str) -> Self {
        let mut that = self.clone();
        href.clone_into(&mut that.href);
        that
    }

    /// `withRel($rel)`.
    #[must_use]
    pub fn with_rel(&self, rel: &str) -> Self {
        let mut that = self.clone();
        that.add_rel(rel);
        that
    }

    /// `withoutRel($rel)`.
    #[must_use]
    pub fn without_rel(&self, rel: &str) -> Self {
        let mut that = self.clone();
        that.rel.retain(|r| r != rel);
        that
    }

    /// `withAttribute($attribute, $value)`.
    #[must_use]
    pub fn with_attribute(&self, attribute: &str, value: impl Into<Value>) -> Self {
        let mut that = self.clone();
        that.attributes
            .insert(Key::from_bytes(attribute.as_bytes()), value.into());
        that
    }

    /// `withoutAttribute($attribute)`.
    #[must_use]
    pub fn without_attribute(&self, attribute: &str) -> Self {
        let mut that = self.clone();
        that.attributes
            .remove(&Key::from_bytes(attribute.as_bytes()));
        that
    }
}

/// The text of the argument at `index`, `None` for `null`.
fn text(arguments: &[Value], index: usize) -> Option<String> {
    let given = arguments.get(index).filter(|given| !given.is_null())?;
    let text = given.to_php_string_or_stringable()?;
    Some(text.to_string_lossy().into_owned())
}

impl Link {
    /// `new Link(...$arguments)`.
    #[must_use]
    pub fn construct(arguments: &[Value]) -> Value {
        let href = text(arguments, 1).unwrap_or_default();
        Value::new_object(Self::new(text(arguments, 0).as_deref(), &href))
    }

    /// The link that `value` is, the same object.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        let object: Arc<dyn Any + Send + Sync> = value.as_object()?.clone();
        object.downcast().ok()
    }
}

impl PhpObject for Link {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [CLASS, LINK_INTERFACE, EVOLVABLE_LINK_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "getHref",
            "isTemplated",
            "getRels",
            "getAttributes",
            "withHref",
            "withRel",
            "withoutRel",
            "withAttribute",
            "withoutAttribute",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let first = || text(arguments, 0).unwrap_or_default();
        let name = name.to_ascii_lowercase();
        let changed = match name.as_str() {
            "withhref" => Some(self.with_href(&first())),
            "withrel" => Some(self.with_rel(&first())),
            "withoutrel" => Some(self.without_rel(&first())),
            "withattribute" => {
                let value = arguments.get(1).cloned().unwrap_or(Value::Null);
                Some(self.with_attribute(&first(), value))
            }
            "withoutattribute" => Some(self.without_attribute(&first())),
            _ => None,
        };
        if let Some(link) = changed {
            return Some(Ok(Value::new_object(link)));
        }
        Some(Ok(match name.as_str() {
            "gethref" => Value::String(PhpString::from(self.get_href())),
            "istemplated" => Value::Bool(self.is_templated()),
            "getrels" => Value::Array(PhpArray::list(
                self.rel
                    .iter()
                    .map(|r| Value::String(PhpString::from(r.as_str()))),
            )),
            "getattributes" => Value::Array(self.attributes.clone()),
            _ => return None,
        }))
    }
}
