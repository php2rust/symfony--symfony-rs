//! EsiFragmentRendererTest.php at symfony/http-kernel v8.2.2, on
//! `EsiFragmentRenderer`. Names and assertions are PHPUnit's; the inline
//! strategy is a struct that counts its `render()` calls (`expects($this->once())`
//! when the test says it is called).
//!
//! Upstream: symfony/http-kernel Tests/Fragment/EsiFragmentRendererTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::controller_reference::ControllerReference;
use php2rs_rustfony_http_kernel::exception::{Throwable, instance_of};
use php2rs_rustfony_http_kernel::fragment::{
    EsiFragmentRenderer, FragmentRendererInterface, FragmentUri,
};
use php2rs_rustfony_http_kernel::http_cache::Esi;
use regex::Regex;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::uri_signer::UriSigner;

/// `getInlineStrategy($called)`: a stub, or a mock whose `render()` is
/// expected once.
struct InlineStrategy {
    called: bool,
    calls: AtomicUsize,
}

impl FragmentRendererInterface for InlineStrategy {
    fn render(
        &self,
        _uri: FragmentUri,
        _request: &RequestHandle,
        _options: &PhpArray,
    ) -> Result<ResponseHandle, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(Handle::new(
            Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty()).unwrap(),
        ))
    }

    fn get_name(&self) -> PhpString {
        PhpString::from("inline")
    }
}

impl Drop for InlineStrategy {
    fn drop(&mut self) {
        if self.called && !std::thread::panicking() {
            assert_eq!(1, self.calls.load(Ordering::SeqCst));
        }
    }
}

fn get_inline_strategy(called: bool) -> Arc<InlineStrategy> {
    Arc::new(InlineStrategy {
        called,
        calls: AtomicUsize::new(0),
    })
}

fn strategy(called: bool, signer: Option<UriSigner>) -> EsiFragmentRenderer {
    EsiFragmentRenderer::new(
        Some(Arc::new(Esi::new())),
        get_inline_strategy(called),
        signer,
    )
}

fn signer() -> UriSigner {
    UriSigner::new("foo", None, None, None).unwrap()
}

/// `Request::create($uri)` with the locale `fr` and
/// `Surrogate-Capability: ESI/1.0`.
fn capable_request(uri: &str) -> RequestHandle {
    let request = Handle::new(Request::create(uri).unwrap());
    request.with_mut(|r| {
        r.set_locale("fr");
        r.headers_mut()
            .set(b"Surrogate-Capability", "ESI/1.0", true)
            .unwrap();
    });
    request
}

fn content(response: &ResponseHandle) -> String {
    response
        .with(|r| r.get_content().cloned().unwrap_or_default())
        .to_string_lossy()
        .into_owned()
}

fn reference(controller: &str) -> ControllerReference {
    ControllerReference::new(controller, PhpArray::new(), PhpArray::new())
}

#[test]
fn testRenderFallbackToInlineStrategyIfEsiNotSupported() {
    let strategy = strategy(true, None);
    strategy
        .render(
            FragmentUri::from("/"),
            &Handle::new(Request::create("/").unwrap()),
            &PhpArray::new(),
        )
        .unwrap();
}

#[test]
fn testRenderFallbackWithScalar() {
    let strategy = strategy(true, Some(signer()));
    let request = Handle::new(Request::create("/").unwrap());
    let reference = ControllerReference::new(
        "main_controller",
        php_array! { "foo" => Value::Array(PhpArray::list([Value::Bool(true)])) },
        PhpArray::new(),
    );
    strategy
        .render(
            FragmentUri::Controller(reference),
            &request,
            &PhpArray::new(),
        )
        .unwrap();
}

#[test]
fn testRender() {
    let strategy = strategy(false, None);

    let request = capable_request("/");

    let render = |options: PhpArray| {
        content(
            &strategy
                .render(FragmentUri::from("/"), &request, &options)
                .unwrap(),
        )
    };
    assert_eq!("<esi:include src=\"/\" />", render(PhpArray::new()));
    assert_eq!(
        "<esi:comment text=\"This is a comment\" />\n<esi:include src=\"/\" />",
        render(php_array! { "comment" => Value::string("This is a comment") })
    );
    assert_eq!(
        "<esi:include src=\"/\" alt=\"foo\" />",
        render(php_array! { "alt" => Value::string("foo") })
    );
}

#[test]
fn testRenderControllerReference() {
    let strategy = strategy(false, Some(signer()));

    let request = capable_request("/");

    let options = php_array! { "alt" => reference("alt_controller").into_value() };
    let response = strategy
        .render(
            FragmentUri::Controller(reference("main_controller")),
            &request,
            &options,
        )
        .unwrap();
    assert!(Regex::new(r#"^<esi:include src="/_fragment\?_expiration=.+&_hash=.+&_path=_format%3Dhtml%26_locale%3Dfr%26_controller%3Dmain_controller" alt="/_fragment\?_expiration=.+&_hash=.+&_path=_format%3Dhtml%26_locale%3Dfr%26_controller%3Dalt_controller" />$"#).unwrap().is_match(&content(&response)));
}

#[test]
fn testRenderControllerReferenceWithAbsoluteUri() {
    let strategy = strategy(false, Some(signer()));

    let request = capable_request("http://localhost/");

    let options = php_array! {
        "alt" => reference("alt_controller").into_value(),
        "absolute_uri" => Value::Bool(true),
    };
    let response = strategy
        .render(
            FragmentUri::Controller(reference("main_controller")),
            &request,
            &options,
        )
        .unwrap();
    assert!(Regex::new(r#"^<esi:include src="http://localhost/_fragment\?_expiration=.+&_hash=.+&_path=_format%3Dhtml%26_locale%3Dfr%26_controller%3Dmain_controller" alt="http://localhost/_fragment\?_expiration=.+&_hash=.+&_path=_format%3Dhtml%26_locale%3Dfr%26_controller%3Dalt_controller" />$"#).unwrap().is_match(&content(&response)));
}

#[test]
fn testRenderControllerReferenceWithoutSignerThrowsException() {
    let strategy = strategy(false, None);

    let request = capable_request("/");

    let e = strategy
        .render(
            FragmentUri::Controller(reference("main_controller")),
            &request,
            &PhpArray::new(),
        )
        .err()
        .unwrap();
    assert!(instance_of(e.as_ref(), "LogicException"));
}

#[test]
fn testRenderAltControllerReferenceWithoutSignerThrowsException() {
    let strategy = strategy(false, None);

    let request = capable_request("/");

    let options = php_array! { "alt" => reference("alt_controller").into_value() };
    let e = strategy
        .render(FragmentUri::from("/"), &request, &options)
        .err()
        .unwrap();
    assert!(instance_of(e.as_ref(), "LogicException"));
}
