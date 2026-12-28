//! Port of Tests/EventListener/WebDebugToolbarStreamedResponseListenerTest.php.
//!
//! A streamed response's content is what `sendContent()` echoes, read
//! from the recorded output in place of `ob_start()`/`ob_get_contents()`.
//!
//! Upstream: symfony/web-profiler-bundle Tests/EventListener/WebDebugToolbarStreamedResponseListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Handle;
use rstest::rstest;
use symfony_event_dispatcher::{SubscribedMethod, Subscription};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_web_profiler_bundle::csp::Nonces;
use symfony_web_profiler_bundle::event_listener::WebDebugToolbarListener;
use symfony_web_profiler_bundle::event_listener::web_debug_toolbar_listener::Options;

use crate::support::{InterceptorTwig, MAIN_REQUEST, SUB_REQUEST, event, output_of, twig};

/// `createCallbackFromContent($content)`.
fn streamed(content: &'static str, status: i64) -> Response {
    streamed_response::new(
        CallbackOrChunks::Callback(Arc::new(move || {
            streamed_response::echo(content);
            Ok(())
        })),
        status,
        ResponseHeaderBag::empty(),
    )
    .unwrap()
}

fn set(response: &mut Response, name: &str, value: &str) {
    response
        .headers_mut()
        .set(name.as_bytes(), value, true)
        .unwrap();
}

/// `getContentFromStreamedResponse($response)`.
fn get_content_from_streamed_response(response: &mut Response) -> String {
    let (output, result) = output_of(|| response.send_content().map(|_| ()));
    result.unwrap();
    output
}

fn listener(render: &'static str, intercept_redirects: bool) -> WebDebugToolbarListener {
    WebDebugToolbarListener::new(
        twig(render),
        Options {
            intercept_redirects,
            ..Options::default()
        },
    )
}

fn respond(
    listener: &WebDebugToolbarListener,
    request: Request,
    request_type: i64,
    response: Response,
) -> Response {
    let mut event = event(request, request_type, response);
    listener.on_kernel_response(&mut event).unwrap();
    event.get_response().with(Clone::clone)
}

const PAGE: &str = "<html><head></head><body></body></html>";

/// `provideInjectedToolbarHtml()`.
#[rstest]
#[case::simple(
    "<html><head></head><body></body></html>",
    "<html><head></head><body>\nWDT\n</body></html>"
)]
#[case::textarea(
    "<html>
            <head></head>
            <body>
            <textarea><html><head></head><body></body></html></textarea>
            </body>
            </html>",
    "<html>
            <head></head>
            <body>
            <textarea><html><head></head><body></body></html></textarea>
            \nWDT\n</body>
            </html>"
)]
fn testInjectToolbar(#[case] content: &'static str, #[case] expected: &str) {
    let listener = listener("WDT", false);

    let mut response = streamed(content, 200);

    let nonces = Nonces::new("scripto", "stylo");
    listener
        .inject_toolbar(
            &mut response,
            &Handle::new(Request::create("/").unwrap()),
            Some(&nonces),
        )
        .unwrap();
    assert_eq!(expected, get_content_from_streamed_response(&mut response));
}

#[test]
fn testAjaxInterceptorIsNotInjectedInStreamedResponses() {
    let listener = WebDebugToolbarListener::new(
        Arc::new(InterceptorTwig { nonce: None }),
        Options::default(),
    );

    let mut response = streamed_response::new(
        CallbackOrChunks::Callback(Arc::new(|| {
            streamed_response::echo("<html><body><script>var config = ");
            streamed_response::echo("{\"debug\": true}");
            streamed_response::echo(
                ";\nvar tpl = '<script>x()</' + 'script>';\n</script></body></html>",
            );
            Ok(())
        })),
        200,
        ResponseHeaderBag::empty(),
    )
    .unwrap();
    listener
        .inject_toolbar(
            &mut response,
            &Handle::new(Request::create("/").unwrap()),
            None,
        )
        .unwrap();

    assert_eq!(
        "<html><body><script>var config = {\"debug\": true};\nvar tpl = '<script>x()</' + 'script>';\n</script>\nWDT\n</body></html>",
        get_content_from_streamed_response(&mut response)
    );
}

/// `provideRedirects()`.
#[rstest]
#[case(301)]
#[case(302)]
#[case(307)]
#[case(308)]
fn testHtmlRedirectionIsIntercepted(#[case] status_code: i64) {
    let mut response = streamed("Some content", status_code);
    set(&mut response, "Location", "https://example.com/");
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let mut response = respond(
        &listener("Redirection", true),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(200, response.get_status_code());
    assert_eq!(
        "Redirection",
        get_content_from_streamed_response(&mut response)
    );
}

#[test]
fn testToolbarIsInjected() {
    let mut response = streamed(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let mut response = respond(
        &listener("WDT", false),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(
        "<html><head></head><body>\nWDT\n</body></html>",
        get_content_from_streamed_response(&mut response)
    );
}

#[test]
fn testToolbarIsNotInjectedOnIncompleteHtmlResponses() {
    let mut response = streamed("<div>Some content</div>", 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let mut response = respond(
        &listener("WDT", false),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(
        "<div>Some content</div>",
        get_content_from_streamed_response(&mut response)
    );
}

#[test]
fn testToolbarIsNotInjectedOnXmlHttpRequests() {
    let mut response = streamed(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let mut request = Request::default();
    request
        .headers_mut()
        .set(b"X-Requested-With", "XMLHttpRequest", true)
        .unwrap();

    let mut response = respond(&listener("WDT", false), request, MAIN_REQUEST, response);

    assert_eq!(PAGE, get_content_from_streamed_response(&mut response));
}

#[test]
fn testToolbarIsNotInjectedOnSubRequest() {
    let mut response = streamed(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let mut response = respond(
        &listener("WDT", false),
        Request::default(),
        SUB_REQUEST,
        response,
    );

    assert_eq!(PAGE, get_content_from_streamed_response(&mut response));
}

#[test]
fn testToolbarIsNotInjectedOnContentDispositionAttachment() {
    let mut response = streamed(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");
    set(
        &mut response,
        "Content-Disposition",
        "attachment; filename=test.html",
    );

    let mut response = respond(
        &listener("WDT", false),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(PAGE, get_content_from_streamed_response(&mut response));
}

#[test]
fn testToolbarIsNotInjectedOnNonHtmlContentType() {
    let mut response = streamed(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");
    set(&mut response, "Content-Type", "text/xml");

    let mut response = respond(
        &listener("WDT", false),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(PAGE, get_content_from_streamed_response(&mut response));
}

#[test]
fn testListenerPriorityIsLowerThanProfilerListener() {
    let events = WebDebugToolbarListener::get_subscribed_events();

    let response = events
        .iter()
        .find(|(name, _)| *name == KernelEvents::RESPONSE)
        .map(|(_, subscription)| subscription);
    let Some(Subscription::KeyedMethods(methods)) = response else {
        panic!("not a list of methods");
    };
    let method = |method, priority, before, after| SubscribedMethod {
        method,
        priority: Some(priority),
        before,
        after,
    };
    let session = "Symfony\\Component\\HttpKernel\\EventListener\\SessionListener";
    let profiler = "Symfony\\Component\\HttpKernel\\EventListener\\ProfilerListener";
    assert_eq!(
        &[
            method(
                "keepFlashesOfInterceptedRedirects",
                -999,
                vec![session],
                vec![]
            ),
            method("applyCspNoncesToDumps", -1023, vec![profiler], vec![]),
            method("onKernelResponse", -2048, vec![], vec![profiler]),
        ],
        methods.as_slice()
    );
}
