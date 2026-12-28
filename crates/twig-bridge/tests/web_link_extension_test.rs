//! Port of Tests/Extension/WebLinkExtensionTest.php.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/WebLinkExtensionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_twig_bridge::extension::WebLinkExtension;
use symfony_web_link::generic_link_provider::GenericLinkProvider;
use symfony_web_link::link::Link;

/// `$this->request` and `$this->extension`.
struct Case {
    request: RequestHandle,
    extension: WebLinkExtension,
}

/// `setUp()`.
#[fixture]
fn case() -> Case {
    let request = Handle::new(Request::default());

    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    Case {
        request,
        extension: WebLinkExtension::new(request_stack),
    }
}

impl Case {
    /// `array_values($this->request->attributes->get('_links')->getLinks())`.
    fn links(&self) -> Vec<Arc<Link>> {
        let links = self
            .request
            .with(|request| request.attributes().get("_links", Value::Null));
        GenericLinkProvider::of(&links).unwrap().get_links()
    }
}

/// `['as' => 'style', 'crossorigin' => true]`.
fn style_crossorigin() -> PhpArray {
    php_array!["as" => "style", "crossorigin" => true]
}

#[rstest]
fn testLink(case: Case) {
    assert_eq!(
        "/foo.css",
        case.extension.link(
            "/foo.css",
            "preload",
            &php_array!["as" => "style", "nopush" => true]
        )
    );

    let link = Link::new(Some("preload"), "/foo.css")
        .with_attribute("as", "style")
        .with_attribute("nopush", true);
    assert_eq!(vec![Arc::new(link)], case.links());
}

/// `(new Link($rel, '/foo.css'))->withAttribute('as', 'style')->withAttribute('crossorigin', true)`.
fn style_crossorigin_link(rel: &str) -> Link {
    Link::new(Some(rel), "/foo.css")
        .with_attribute("as", "style")
        .with_attribute("crossorigin", true)
}
#[rstest]
fn testPreload(case: Case) {
    assert_eq!(
        "/foo.css",
        case.extension.preload("/foo.css", &style_crossorigin())
    );

    assert_eq!(
        vec![Arc::new(style_crossorigin_link("preload"))],
        case.links()
    );
}

#[rstest]
fn testDnsPrefetch(case: Case) {
    assert_eq!(
        "/foo.css",
        case.extension
            .dns_prefetch("/foo.css", &style_crossorigin())
    );

    assert_eq!(
        vec![Arc::new(style_crossorigin_link("dns-prefetch"))],
        case.links()
    );
}

#[rstest]
fn testPreconnect(case: Case) {
    assert_eq!(
        "/foo.css",
        case.extension.preconnect("/foo.css", &style_crossorigin())
    );

    assert_eq!(
        vec![Arc::new(style_crossorigin_link("preconnect"))],
        case.links()
    );
}

#[rstest]
fn testPrefetch(case: Case) {
    assert_eq!(
        "/foo.css",
        case.extension.prefetch("/foo.css", &style_crossorigin())
    );

    assert_eq!(
        vec![Arc::new(style_crossorigin_link("prefetch"))],
        case.links()
    );
}

#[rstest]
fn testPrerender(case: Case) {
    assert_eq!(
        "/foo.css",
        case.extension.prerender("/foo.css", &style_crossorigin())
    );

    assert_eq!(
        vec![Arc::new(style_crossorigin_link("prerender"))],
        case.links()
    );
}
