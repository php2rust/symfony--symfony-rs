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

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::link::Link;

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
        vec!["getLinks".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let _ = arguments;
        name.eq_ignore_ascii_case("getLinks").then(|| {
            Ok(Value::Array(PhpArray::list(
                self.links
                    .iter()
                    .map(|link| Value::new_object(Link::clone(link))),
            )))
        })
    }
}
