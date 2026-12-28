//! HIncludeFragmentRendererTest.php at symfony/http-kernel v8.2.2, on
//! `HIncludeFragmentRenderer`. Names and assertions are PHPUnit's; Twig's
//! `Environment` over an empty `ArrayLoader` is a template engine that has
//! no template.
//!
//! Upstream: symfony/http-kernel Tests/Fragment/HIncludeFragmentRendererTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, php_array};
use php2rs_rustfony_http_kernel::controller_reference::ControllerReference;
use php2rs_rustfony_http_kernel::exception::{Throwable, instance_of};
use php2rs_rustfony_http_kernel::fragment::{
    FragmentRendererInterface, FragmentUri, HIncludeFragmentRenderer, TemplateEngine,
};
use regex::Regex;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::uri_signer::UriSigner;

fn create() -> RequestHandle {
    Handle::new(Request::create("/").unwrap())
}

fn signer() -> UriSigner {
    UriSigner::new("foo", None, None, None).unwrap()
}

fn content(strategy: &HIncludeFragmentRenderer, uri: FragmentUri, options: &PhpArray) -> String {
    strategy
        .render(uri, &create(), options)
        .unwrap()
        .with(|r| r.get_content().cloned().unwrap_or_default())
        .to_string_lossy()
        .into_owned()
}

fn main_controller() -> FragmentUri {
    FragmentUri::Controller(ControllerReference::new(
        "main_controller",
        PhpArray::new(),
        PhpArray::new(),
    ))
}

#[test]
fn testRenderExceptionWhenControllerAndNoSigner() {
    let strategy = HIncludeFragmentRenderer::new(None, None, None, None);
    let e = strategy
        .render(main_controller(), &create(), &PhpArray::new())
        .err()
        .unwrap();
    assert!(instance_of(e.as_ref(), "LogicException"));
}

#[test]
fn testRenderWithControllerAndSigner() {
    let strategy = HIncludeFragmentRenderer::new(None, Some(signer()), None, None);

    let pattern = Regex::new(r#"^<hx:include src="/_fragment\?_expiration=.+&amp;_hash=.+&amp;_path=_format%3Dhtml%26_locale%3Den%26_controller%3Dmain_controller"></hx:include>$"#).unwrap();
    assert!(pattern.is_match(&content(&strategy, main_controller(), &PhpArray::new())));
}

#[test]
fn testRenderWithUri() {
    let strategy = HIncludeFragmentRenderer::new(None, None, None, None);
    assert_eq!(
        "<hx:include src=\"/foo\"></hx:include>",
        content(&strategy, "/foo".into(), &PhpArray::new())
    );

    let strategy = HIncludeFragmentRenderer::new(None, Some(signer()), None, None);
    assert_eq!(
        "<hx:include src=\"/foo\"></hx:include>",
        content(&strategy, "/foo".into(), &PhpArray::new())
    );
}

#[test]
fn testRenderWithDefault() {
    // only default
    let strategy = HIncludeFragmentRenderer::new(None, None, None, None);
    assert_eq!(
        "<hx:include src=\"/foo\">default</hx:include>",
        content(
            &strategy,
            "/foo".into(),
            &php_array! { "default" => "default" }
        )
    );

    // only global default
    let strategy =
        HIncludeFragmentRenderer::new(None, None, Some(PhpString::from("global_default")), None);
    assert_eq!(
        "<hx:include src=\"/foo\">global_default</hx:include>",
        content(&strategy, "/foo".into(), &PhpArray::new())
    );

    // global default and default
    let strategy =
        HIncludeFragmentRenderer::new(None, None, Some(PhpString::from("global_default")), None);
    assert_eq!(
        "<hx:include src=\"/foo\">default</hx:include>",
        content(
            &strategy,
            "/foo".into(),
            &php_array! { "default" => "default" }
        )
    );
}

#[test]
fn testRenderWithAttributesOptions() {
    // with id
    let strategy = HIncludeFragmentRenderer::new(None, None, None, None);
    assert_eq!(
        "<hx:include src=\"/foo\" id=\"bar\">default</hx:include>",
        content(
            &strategy,
            "/foo".into(),
            &php_array! { "default" => "default", "id" => "bar" }
        )
    );

    // with attributes
    let strategy = HIncludeFragmentRenderer::new(None, None, None, None);
    assert_eq!(
        "<hx:include src=\"/foo\" p1=\"v1\" p2=\"v2\">default</hx:include>",
        content(
            &strategy,
            "/foo".into(),
            &php_array! { "default" => "default", "attributes" => php_array! { "p1" => "v1", "p2" => "v2" } }
        )
    );

    // with id & attributes
    let strategy = HIncludeFragmentRenderer::new(None, None, None, None);
    assert_eq!(
        "<hx:include src=\"/foo\" p1=\"v1\" p2=\"v2\" id=\"bar\">default</hx:include>",
        content(
            &strategy,
            "/foo".into(),
            &php_array! { "default" => "default", "id" => "bar", "attributes" => php_array! { "p1" => "v1", "p2" => "v2" } }
        )
    );
}

/// `new Environment(new ArrayLoader())`: no template exists.
struct EmptyArrayLoader;

impl TemplateEngine for EmptyArrayLoader {
    fn exists(&self, _: &[u8]) -> bool {
        false
    }

    fn render(&self, _: &[u8]) -> Result<PhpString, Throwable> {
        unreachable!("no template exists")
    }
}

#[test]
fn testRenderWithTwigAndDefaultText() {
    let strategy =
        HIncludeFragmentRenderer::new(Some(Arc::new(EmptyArrayLoader)), None, None, None);
    assert_eq!(
        "<hx:include src=\"/foo\">loading...</hx:include>",
        content(
            &strategy,
            "/foo".into(),
            &php_array! { "default" => "loading..." }
        )
    );
}
