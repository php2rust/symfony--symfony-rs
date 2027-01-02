//! Port of Symfony\Component\WebLink\GenericLinkProvider.php: a PSR-13
//! link provider (an `EvolvableLinkProviderInterface`). PHP keys each link
//! by its object id (`spl_object_id()`), so a provider holds a link
//! object once; here a link object is an [`Arc<Link>`] and two links are
//! the same object when their `Arc`s point to the same link.
//!
//! As a PHP value ([`GenericLinkProvider::value`]) a provider is what
//! `AbstractController::addLink()` keeps in the `_links` request
//! attribute, which `AddLinkHeaderListener` reads.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link GenericLinkProvider.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::link::{LINK_INTERFACE, Link};

/// `Symfony\Component\WebLink\GenericLinkProvider`.
pub const CLASS: &str = "Symfony\\Component\\WebLink\\GenericLinkProvider";

/// `Psr\Link\LinkProviderInterface`.
pub const LINK_PROVIDER_INTERFACE: &str = "Psr\\Link\\LinkProviderInterface";

/// `Psr\Link\EvolvableLinkProviderInterface`.
pub const EVOLVABLE_LINK_PROVIDER_INTERFACE: &str = "Psr\\Link\\EvolvableLinkProviderInterface";

/// `GenericLinkProvider`.
#[derive(Debug, Clone, Default)]
pub struct GenericLinkProvider {
    links: Vec<Arc<Link>>,
}

impl GenericLinkProvider {
    /// A provider of new links, made at once (upstream's closure bound to
    /// `GenericLinkProvider`).
    pub(crate) const fn from_new_links(links: Vec<Arc<Link>>) -> Self {
        Self { links }
    }

    /// `new GenericLinkProvider($links)`.
    #[must_use]
    pub fn new(links: impl IntoIterator<Item = Arc<Link>>) -> Self {
        let mut that = Self::default();
        for link in links {
            that = that.with_link(link);
        }
        that
    }

    /// `getLinks()`.
    #[must_use]
    pub fn get_links(&self) -> Vec<Arc<Link>> {
        self.links.clone()
    }

    /// `getLinksByRel($rel)`.
    #[must_use]
    pub fn get_links_by_rel(&self, rel: &str) -> Vec<Arc<Link>> {
        self.links
            .iter()
            .filter(|link| link.get_rels().iter().any(|r| r == rel))
            .cloned()
            .collect()
    }

    /// `withLink($link)`.
    #[must_use]
    pub fn with_link(&self, link: Arc<Link>) -> Self {
        let mut that = self.clone();
        match that.links.iter_mut().find(|l| Arc::ptr_eq(l, &link)) {
            Some(slot) => *slot = link,
            None => that.links.push(link),
        }
        that
    }

    /// `withoutLink($link)`.
    #[must_use]
    pub fn without_link(&self, link: &Arc<Link>) -> Self {
        let mut that = self.clone();
        that.links.retain(|l| !Arc::ptr_eq(l, link));
        that
    }

    /// The provider as a PHP value.
    #[must_use]
    pub fn value(self) -> Value {
        Value::new_object(self)
    }

    /// The provider a PHP value holds ([`GenericLinkProvider::value`]).
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        value.as_object()?.downcast_ref::<Self>().cloned()
    }
}

impl PhpObject for GenericLinkProvider {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            CLASS,
            LINK_PROVIDER_INTERFACE,
            EVOLVABLE_LINK_PROVIDER_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["getLinks", "getLinksByRel", "withLink", "withoutLink"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let given = arguments.first().unwrap_or(&Value::Null);
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getlinks" => list(&self.links),
            "getlinksbyrel" => {
                let rel = given.to_php_string_or_stringable().unwrap_or_default();
                list(&self.get_links_by_rel(&rel.to_string_lossy()))
            }
            method @ ("withlink" | "withoutlink") => {
                let (method, change): (_, fn(&Self, Arc<Link>) -> Self) = match method {
                    "withlink" => ("withLink", Self::with_link),
                    _ => ("withoutLink", |this, link| this.without_link(&link)),
                };
                match link(method, given) {
                    Ok(link) => change(self, link).value(),
                    Err(thrown) => return Some(Err(thrown)),
                }
            }
            _ => return None,
        }))
    }
}

/// The links as PHP values: the same objects.
fn list(links: &[Arc<Link>]) -> Value {
    let links = links.iter().map(|link| {
        let link: Object = Arc::clone(link) as _;
        Value::Object(link)
    });
    PhpArray::list(links).into()
}

/// The link of the only argument of `$method`.
fn link(method: &str, given: &Value) -> Result<Arc<Link>, Thrown> {
    Link::of(given).ok_or_else(|| {
        let given = given
            .as_object()
            .map_or_else(|| given.debug_type(), |object| object.class().to_owned());
        let message = format!(
            "{CLASS}::{method}(): Argument #1 ($link) must be of type {LINK_INTERFACE}, {given} given"
        );
        Thrown::new("TypeError", message, 0)
    })
}

impl GenericLinkProvider {
    /// `new GenericLinkProvider($links)`. An entry that is no [`Link`] is
    /// left out.
    #[must_use]
    pub fn construct(arguments: &[Value]) -> Value {
        let links = arguments.first().and_then(Value::as_array);
        let links = links.into_iter().flat_map(PhpArray::values);
        Self::new(links.filter_map(Link::of)).value()
    }
}
