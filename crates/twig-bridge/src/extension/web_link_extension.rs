//! Port of Symfony\Bridge\Twig\Extension\WebLinkExtension.php: the
//! `link()`, `preload()`, `dns_prefetch()`, `preconnect()`, `prefetch()`
//! and `prerender()` functions, which add a link to the main request's
//! `_links` attribute (a `GenericLinkProvider`) and return the URI.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/WebLinkExtension.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_web_link::generic_link_provider::GenericLinkProvider;
use symfony_web_link::link::Link;
use twig::extension::Extension;
use twig::extension::attribute::ClassMetadata;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{TwigCallable, named_functions};

use super::attribute_declarations::{Declaration, class_metadata};
use crate::php;

/// `final class WebLinkExtension extends AbstractExtension`.
#[derive(Debug)]
pub struct WebLinkExtension {
    request_stack: RequestStack,
}

/// `Symfony\Bridge\Twig\Extension\WebLinkExtension::`.
const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\WebLinkExtension::";

/// The functions: Twig name, method name, Rust function and the
/// relation (`None`: `link()`, which takes it as an argument).
const FUNCTIONS: [(&str, &str, &str, Option<&str>); 6] = [
    ("link", "link", "link", None),
    ("preload", "preload", "preload", Some("preload")),
    (
        "dns_prefetch",
        "dnsPrefetch",
        "dns_prefetch",
        Some("dns-prefetch"),
    ),
    ("preconnect", "preconnect", "preconnect", Some("preconnect")),
    ("prefetch", "prefetch", "prefetch", Some("prefetch")),
    ("prerender", "prerender", "prerender", Some("prerender")),
];

impl WebLinkExtension {
    /// `Symfony\Bridge\Twig\Extension\WebLinkExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\WebLinkExtension";

    /// The Rust functions of the callables
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub fn rust_functions() -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::web_link_extension",
            crate::extension::web_link_extension,
            [link, preload, dns_prefetch, preconnect, prefetch, prerender]
        )
    }

    /// What the attributes of the class declare: `new
    /// AttributeExtension(WebLinkExtension::class)`.
    #[must_use]
    pub fn attributes() -> ClassMetadata {
        class_metadata(
            Self::CLASS,
            &functions(),
            &[
                ("link", Declaration::Function("link")),
                ("preload", Declaration::Function("preload")),
                ("dnsPrefetch", Declaration::Function("dns_prefetch")),
                ("preconnect", Declaration::Function("preconnect")),
                ("prefetch", Declaration::Function("prefetch")),
                ("prerender", Declaration::Function("prerender")),
            ],
        )
    }

    /// `new WebLinkExtension($requestStack)`.
    #[must_use]
    pub const fn new(request_stack: RequestStack) -> Self {
        Self { request_stack }
    }

    /// `link($uri, $rel, $attributes)`: adds a "Link" HTTP header (the link
    /// joins the main request's `_links`), and returns the URI.
    pub fn link(&self, uri: &str, rel: &str, attributes: &PhpArray) -> String {
        let Some(request) = self.request_stack.get_main_request() else {
            return uri.to_owned();
        };

        let mut link = Link::new(Some(rel), uri);
        for (key, value) in attributes.iter() {
            link = link.with_attribute(
                &key.to_value()
                    .to_php_string()
                    .unwrap_or_default()
                    .to_string_lossy(),
                value.clone(),
            );
        }

        request.with_mut(|request| {
            let attributes = request.attributes_mut();
            let provider =
                GenericLinkProvider::of(&attributes.get("_links", Value::Null)).unwrap_or_default();
            attributes.set("_links", provider.with_link(Arc::new(link)).value());
        });

        uri.to_owned()
    }

    /// `preload($uri, $attributes)`: preloads a resource.
    pub fn preload(&self, uri: &str, attributes: &PhpArray) -> String {
        self.link(uri, "preload", attributes)
    }

    /// `dnsPrefetch($uri, $attributes)`: resolves a resource origin as
    /// early as possible.
    pub fn dns_prefetch(&self, uri: &str, attributes: &PhpArray) -> String {
        self.link(uri, "dns-prefetch", attributes)
    }

    /// `preconnect($uri, $attributes)`: initiates an early connection to a
    /// resource (DNS resolution, TCP handshake, TLS negotiation).
    pub fn preconnect(&self, uri: &str, attributes: &PhpArray) -> String {
        self.link(uri, "preconnect", attributes)
    }

    /// `prefetch($uri, $attributes)`: indicates to the client that it
    /// should prefetch this resource.
    pub fn prefetch(&self, uri: &str, attributes: &PhpArray) -> String {
        self.link(uri, "prefetch", attributes)
    }

    /// `prerender($uri, $attributes)`: indicates to the client that it
    /// should prerender this resource.
    pub fn prerender(&self, uri: &str, attributes: &PhpArray) -> String {
        self.link(uri, "prerender", attributes)
    }
}

/// `getFunctions()`.
fn functions() -> Vec<TwigCallable> {
    FUNCTIONS
        .iter()
        .map(|(name, method, function, rel)| {
            let mut parameters = vec![Parameter::required("uri")];
            if rel.is_none() {
                parameters.push(Parameter::required("rel"));
            }
            parameters.push(Parameter::array_default("attributes"));
            TwigCallable::function(name, Some(&format!("{METHOD}{method}"))).rust(
                &format!("::symfony_twig_bridge::extension::web_link_extension::{function}"),
                parameters,
            )
        })
        .collect()
}

impl Extension for WebLinkExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        Self::rust_functions()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// Calls `method` of the environment's extension with the arguments
/// (`$uri`, then `$rel` when `rel` is `None`, then `$attributes`).
fn call_link(call: &Call<'_>, arguments: &[Value], method: &str, rel: Option<&str>) -> R {
    let method = format!("{METHOD}{method}");
    let extension =
        crate::service::extension_of::<WebLinkExtension>(call.env, WebLinkExtension::CLASS)?;
    let extension = &*extension;
    let argument = |position: usize| arguments.get(position - 1).unwrap_or(&Value::Null);
    let uri = php::string(argument(1), &method, 1, "uri")?;
    let (rel, attributes_position) = match rel {
        Some(rel) => (PhpString::from(rel), 2),
        None => (php::string(argument(2), &method, 2, "rel")?, 3),
    };
    let attributes = match arguments.get(attributes_position - 1) {
        None => PhpArray::new(),
        Some(attributes) => php::array(attributes, &method, attributes_position, "attributes")?,
    };
    Ok(Value::from(extension.link(
        &uri.to_string_lossy(),
        &rel.to_string_lossy(),
        &attributes,
    )))
}

/// The `link(uri, rel, attributes)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn link(call: &Call<'_>, arguments: Vec<Value>) -> R {
    call_link(call, &arguments, "link", None)
}

/// The `preload(uri, attributes)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn preload(call: &Call<'_>, arguments: Vec<Value>) -> R {
    call_link(call, &arguments, "preload", Some("preload"))
}

/// The `dns_prefetch(uri, attributes)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn dns_prefetch(call: &Call<'_>, arguments: Vec<Value>) -> R {
    call_link(call, &arguments, "dnsPrefetch", Some("dns-prefetch"))
}

/// The `preconnect(uri, attributes)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn preconnect(call: &Call<'_>, arguments: Vec<Value>) -> R {
    call_link(call, &arguments, "preconnect", Some("preconnect"))
}

/// The `prefetch(uri, attributes)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn prefetch(call: &Call<'_>, arguments: Vec<Value>) -> R {
    call_link(call, &arguments, "prefetch", Some("prefetch"))
}

/// The `prerender(uri, attributes)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn prerender(call: &Call<'_>, arguments: Vec<Value>) -> R {
    call_link(call, &arguments, "prerender", Some("prerender"))
}
