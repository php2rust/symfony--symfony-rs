//! HttpKernelExtensionTest.php at symfony/twig-bridge 934f61e2. Names and
//! assertions are PHPUnit's.
//!
//! Adapted where PHP has something Rust has not: Twig-rs compiles
//! templates to Rust at build time, so `{{ render("foo") }}` and
//! `{{ fragment_uri(controller(...)) }}` are the runtime's and the
//! extension's methods those functions call. The template's exception is
//! the one the runtime gives (Twig wraps it in a `RuntimeError` when it
//! renders), and the URI is the one before Twig escapes it (`&` for
//! `&amp;`). The mocked renderer is a struct that counts its calls.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/HttpKernelExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc"
)]

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, php_array};
use regex::Regex;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::uri_signer::UriSigner;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable, instance_of, message_of};
use symfony_http_kernel::fragment::{
    FragmentHandler, FragmentRendererInterface, FragmentUri, FragmentUriGenerator,
};
use symfony_twig_bridge::extension::{HttpKernelExtension, HttpKernelRuntime};
use twig::extension::Extension;
use twig::{Environment, EnvironmentOptions, Source};

/// The mocked `inline` renderer: its response or exception, once.
struct Strategy {
    result: Result<&'static str, Throwable>,
    names: AtomicUsize,
    renders: AtomicUsize,
}

impl FragmentRendererInterface for Strategy {
    fn render(
        &self,
        _: FragmentUri,
        _: &RequestHandle,
        _: &PhpArray,
    ) -> Result<ResponseHandle, Throwable> {
        self.renders.fetch_add(1, Ordering::SeqCst);
        let content = self.result.clone()?;
        Ok(Handle::new(
            Response::new(Some(content), 200, ResponseHeaderBag::empty()).unwrap(),
        ))
    }

    fn get_name(&self) -> PhpString {
        self.names.fetch_add(1, Ordering::SeqCst);
        PhpString::from("inline")
    }
}

fn get_fragment_handler(
    result: Result<&'static str, Throwable>,
) -> (FragmentHandler, Arc<Strategy>) {
    let strategy = Arc::new(Strategy {
        result,
        names: AtomicUsize::new(0),
        renders: AtomicUsize::new(0),
    });

    let context = RequestStack::default();

    context.push(Handle::new(Request::create("/").unwrap()));

    (
        FragmentHandler::new(context, vec![strategy.clone()], false),
        strategy,
    )
}

/// `{{ render("foo") }}`.
fn render_template(renderer: FragmentHandler) -> Result<PhpString, twig::error::Error> {
    HttpKernelRuntime::new(Arc::new(renderer), None).render_fragment("foo".into(), PhpArray::new())
}

#[test]
fn testFragmentWithError() {
    let (renderer, strategy) =
        get_fragment_handler(Err(
            PhpException::new(PhpClass::Exception, "foo").throwable()
        ));

    let e = render_template(renderer).unwrap_err();
    assert_eq!("Exception", e.class());
    assert_eq!(b"foo", e.message());
    assert_eq!(1, strategy.names.load(Ordering::SeqCst));
    assert_eq!(1, strategy.renders.load(Ordering::SeqCst));
}

#[test]
fn testRenderFragment() {
    let (renderer, strategy) = get_fragment_handler(Ok("html"));

    let response = render_template(renderer).unwrap();

    assert_eq!(PhpString::from("html"), response);
    assert_eq!(1, strategy.names.load(Ordering::SeqCst));
    assert_eq!(1, strategy.renders.load(Ordering::SeqCst));
}

#[test]
fn testUnknownFragmentRenderer() {
    let renderer = FragmentHandler::new(RequestStack::default(), Vec::new(), false);

    let e = renderer
        .render("/foo".into(), "inline", PhpArray::new())
        .unwrap_err();
    assert!(instance_of(e.as_ref(), "InvalidArgumentException"));
    assert_eq!(
        "The \"inline\" renderer does not exist.",
        message_of(e.as_ref()).to_string_lossy()
    );
}

#[test]
fn testRenderHIncludeIsDeprecatedAtParseTime() {
    let twig = Environment::with_options(
        vec![Rc::new(HttpKernelExtension)],
        EnvironmentOptions {
            debug: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();

    let (module, deprecations) = symfony_deprecation_contracts::collect(|| {
        twig.parse(twig.tokenize(Source::new("{{ render_hinclude(\"/foo\") }}", "index"))?)
    });
    module.unwrap();

    assert_eq!(
        vec![
            "Since symfony/twig-bridge 8.2: Twig Function \"render_hinclude\" is deprecated; use \"render_esi() or render(), or Symfony UX Turbo\" instead in index at line 1."
        ],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message))
            .collect::<Vec<_>>()
    );
}

#[test]
fn testGenerateFragmentUri() {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(Request::create("/").unwrap()));

    let fragment_handler = FragmentHandler::new(request_stack.clone(), Vec::new(), false);
    let fragment_uri_generator = FragmentUriGenerator::new(
        "/_fragment",
        Some(UriSigner::new("s3cr3t", None, None, None).unwrap()),
        Some(request_stack),
    );

    let kernel_runtime = HttpKernelRuntime::new(
        Arc::new(fragment_handler),
        Some(Arc::new(fragment_uri_generator)),
    );

    let extension = HttpKernelExtension;
    let names: Vec<Vec<u8>> = extension
        .functions()
        .iter()
        .map(|f| f.name().to_vec())
        .collect();
    assert_eq!(
        vec![
            b"render".to_vec(),
            b"render_hinclude".to_vec(),
            b"render_*".to_vec(),
            b"fragment_uri".to_vec(),
            b"controller".to_vec()
        ],
        names
    );

    // {{ fragment_uri(controller("Symfony\\Bundle\\TwigBundle\\Controller\\TemplateController::templateAction", {template: "foo.html.twig"})) }}
    let mut controller = HttpKernelExtension::controller(
        b"Symfony\\Bundle\\TwigBundle\\Controller\\TemplateController::templateAction",
        php_array! { "template" => "foo.html.twig" },
        PhpArray::new(),
    );
    let uri = kernel_runtime
        .generate_fragment_uri(&mut controller, false, true, true)
        .unwrap();

    let pattern = Regex::new(r"/_fragment\?(?:_expiration=.+&)?_hash=.+&_path=template%3Dfoo.html.twig%26_format%3Dhtml%26_locale%3Den%26_controller%3DSymfony%255CBundle%255CTwigBundle%255CController%255CTemplateController%253A%253AtemplateAction$").unwrap();
    assert!(pattern.is_match(&uri.to_string_lossy()));
}
