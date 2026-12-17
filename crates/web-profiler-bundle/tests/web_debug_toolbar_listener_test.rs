//! Port of Tests/EventListener/WebDebugToolbarListenerTest.php.
//!
//! The Twig mock is [`support::TwigStub`]; the CSP handler, the dump data
//! collector and the URL generator mocks record their calls and are
//! checked as PHPUnit checks the mocks' expectations. `injectToolbar()`
//! is public in the port (PHP reaches it by reflection). What `send()`
//! echoes is read from the recorded output in place of
//! `expectOutputString()`.
//!
//! Upstream: symfony/web-profiler-bundle Tests/EventListener/WebDebugToolbarListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Handle, PhpArray, PhpString, Thrown, Value};
use rstest::rstest;
use symfony_http_foundation::binary_file_response::{self, FileArgument};
use symfony_http_foundation::event_stream_response::{self, EventCallback, Events};
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::server_event::ServerEvent;
use symfony_routing::exception::{Class, Error as RoutingError};
use symfony_routing::request_context::RequestContext;
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_web_profiler_bundle::csp::{CspHandlerInterface, Nonces};
use symfony_web_profiler_bundle::event_listener::WebDebugToolbarListener;
use symfony_web_profiler_bundle::event_listener::web_debug_toolbar_listener::{
    DISABLED, DumpNonceTarget, ENABLED, Options,
};

use crate::support::{
    MAIN_REQUEST, SUB_REQUEST, content, event, output_of, request_with_format, twig,
};

fn response(content: &str, status: i64) -> Response {
    Response::new(Some(content), status, ResponseHeaderBag::empty()).unwrap()
}

fn set(response: &mut Response, name: &str, value: &str) {
    response
        .headers_mut()
        .set(name.as_bytes(), value, true)
        .unwrap();
}

fn listener(render: &'static str, options: Options) -> WebDebugToolbarListener {
    WebDebugToolbarListener::new(twig(render), options)
}

/// `new WebDebugToolbarListener($this->getTwigMock())`.
fn default_listener() -> WebDebugToolbarListener {
    listener("WDT", Options::default())
}

/// Dispatches the event to the listener; the response after it.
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

/// `getInjectToolbarTests()`.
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
fn testInjectToolbar(#[case] content_text: &str, #[case] expected: &str) {
    let listener = default_listener();

    let mut response = response(content_text, 200);

    let nonces = Nonces::new("scripto", "stylo");
    listener
        .inject_toolbar(
            &mut response,
            &Handle::new(Request::create("/").unwrap()),
            Some(&nonces),
        )
        .unwrap();
    assert_eq!(Some(expected.to_owned()), content(&response));
}

/// `provideRedirects()`.
#[rstest]
#[case(301)]
#[case(302)]
fn testHtmlRedirectionIsIntercepted(#[case] status_code: i64) {
    let mut response = response("Some content", status_code);
    set(&mut response, "Location", "https://example.com/");
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let listener = listener(
        "Redirection",
        Options {
            intercept_redirects: true,
            ..Options::default()
        },
    );
    let response = respond(&listener, Request::default(), MAIN_REQUEST, response);

    assert_eq!(200, response.get_status_code());
    assert_eq!(Some("Redirection".to_owned()), content(&response));
}

#[test]
fn testNonHtmlRedirectionIsNotIntercepted() {
    let mut response = response("Some content", 301);
    set(&mut response, "Location", "https://example.com/");
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let listener = listener(
        "Redirection",
        Options {
            intercept_redirects: true,
            ..Options::default()
        },
    );
    let response = respond(
        &listener,
        request_with_format("json"),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(301, response.get_status_code());
    assert_eq!(Some("Some content".to_owned()), content(&response));
}

const PAGE: &str = "<html><head></head><body></body></html>";

#[test]
fn testToolbarIsInjected() {
    let mut response = response(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let response = respond(
        &default_listener(),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(
        Some("<html><head></head><body>\nWDT\n</body></html>".to_owned()),
        content(&response)
    );
}

#[test]
fn testToolbarIsNotInjectedOnNonHtmlContentType() {
    let mut response = response(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");
    set(&mut response, "Content-Type", "text/xml");

    let response = respond(
        &default_listener(),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(Some(PAGE.to_owned()), content(&response));
}

#[test]
fn testToolbarIsNotInjectedOnBinaryFileResponse() {
    let dir = std::env::temp_dir().join(format!("sf_toolbar{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("file.html");
    std::fs::write(&file, PAGE).unwrap();

    let mut response = binary_file_response::new(
        FileArgument::Path(file.to_string_lossy().as_bytes().to_vec()),
        200,
        [("Content-Type", HeaderValues::from("text/html"))],
        true,
        None,
        false,
        false,
    )
    .unwrap();
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let response = respond(
        &default_listener(),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(None, content(&response));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn testToolbarIsNotInjectedOnContentDispositionAttachment() {
    let mut response = response(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");
    set(
        &mut response,
        "Content-Disposition",
        "attachment; filename=test.html",
    );

    let response = respond(
        &default_listener(),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(Some(PAGE.to_owned()), content(&response));
}

#[rstest]
#[case(301)]
#[case(302)]
fn testToolbarIsNotInjectedOnRedirection(#[case] status_code: i64) {
    let mut response = response(PAGE, status_code);
    set(&mut response, "Location", "https://example.com/");
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let response = respond(
        &default_listener(),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(Some(PAGE.to_owned()), content(&response));
}

#[test]
fn testToolbarIsNotInjectedWhenThereIsNoNoXDebugTokenResponseHeader() {
    let response = response(PAGE, 200);

    let response = respond(
        &default_listener(),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(Some(PAGE.to_owned()), content(&response));
}

#[test]
fn testToolbarIsNotInjectedWhenOnSubRequest() {
    let mut response = response(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let response = respond(
        &default_listener(),
        Request::default(),
        SUB_REQUEST,
        response,
    );

    assert_eq!(Some(PAGE.to_owned()), content(&response));
}

#[test]
fn testToolbarIsNotInjectedOnIncompleteHtmlResponses() {
    let mut response = response("<div>Some content</div>", 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let response = respond(
        &default_listener(),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(
        Some("<div>Some content</div>".to_owned()),
        content(&response)
    );
}

fn xml_http_request() -> Request {
    let mut request = Request::default();
    request
        .headers_mut()
        .set(b"X-Requested-With", "XMLHttpRequest", true)
        .unwrap();
    request
}

#[test]
fn testToolbarIsNotInjectedOnXmlHttpRequests() {
    let mut response = response(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let response = respond(
        &default_listener(),
        xml_http_request(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(Some(PAGE.to_owned()), content(&response));
}

#[test]
fn testToolbarIsNotInjectedOnNonHtmlRequests() {
    let mut response = response(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let response = respond(
        &default_listener(),
        request_with_format("json"),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(Some(PAGE.to_owned()), content(&response));
}

/// `$this->createMock(UrlGeneratorInterface::class)` expecting
/// `generate('_profiler', ['token' => 'xxxxxxxx'], ABSOLUTE_URL)` once.
struct MockUrlGenerator {
    result: Result<&'static str, &'static str>,
    calls: AtomicUsize,
    context: RequestContext,
}

impl MockUrlGenerator {
    fn new(result: Result<&'static str, &'static str>) -> Arc<Self> {
        Arc::new(Self {
            result,
            calls: AtomicUsize::new(0),
            context: RequestContext::default(),
        })
    }
}

impl UrlGeneratorInterface for MockUrlGenerator {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        assert_eq!(b"_profiler", name);
        let mut expected = PhpArray::new();
        expected.insert("token", Value::string("xxxxxxxx"));
        assert_eq!(expected, parameters);
        assert_eq!(ReferenceType::AbsoluteUrl, reference_type);
        self.result
            .map(PhpString::from)
            .map_err(|message| RoutingError::new(Class::PhpException, message))
    }

    fn set_context(&mut self, context: RequestContext) {
        self.context = context;
    }

    fn context(&self) -> &RequestContext {
        &self.context
    }
}

fn with_generator(generator: &Arc<MockUrlGenerator>) -> WebDebugToolbarListener {
    listener(
        "WDT",
        Options {
            mode: ENABLED,
            url_generator: Some(generator.clone()),
            ..Options::default()
        },
    )
}

#[test]
fn testXDebugUrlHeader() {
    let mut response = response("", 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let url_generator = MockUrlGenerator::new(Ok("http://mydomain.com/_profiler/xxxxxxxx"));

    let response = respond(
        &with_generator(&url_generator),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(1, url_generator.calls.load(Ordering::SeqCst));
    assert_eq!(
        Some(PhpString::from("http://mydomain.com/_profiler/xxxxxxxx")),
        response.headers().get("X-Debug-Token-Link", None)
    );
}

#[test]
fn testThrowingUrlGenerator() {
    let mut response = response("", 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let url_generator = MockUrlGenerator::new(Err("foo"));

    let response = respond(
        &with_generator(&url_generator),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(1, url_generator.calls.load(Ordering::SeqCst));
    assert_eq!(
        Some(PhpString::from("Exception: foo")),
        response.headers().get("X-Debug-Error", None)
    );
}

#[test]
fn testThrowingErrorCleanup() {
    let mut response = response("", 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let url_generator = MockUrlGenerator::new(Err(
        "This\nmultiline\r\ntabbed text should\tcome out\r on\n \ta single plain\r\nline",
    ));

    let response = respond(
        &with_generator(&url_generator),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(1, url_generator.calls.load(Ordering::SeqCst));
    assert_eq!(
        Some(PhpString::from(
            "Exception: This multiline tabbed text should come out on a single plain line"
        )),
        response.headers().get("X-Debug-Error", None)
    );
}

/// `$this->createMock(ContentSecurityPolicyHandler::class)`.
struct MockCspHandler {
    nonces: Option<Nonces>,
    disable_calls: AtomicUsize,
    update_calls: AtomicUsize,
}

impl CspHandlerInterface for MockCspHandler {
    fn get_nonces(&self, _: &Request, _: &mut Response) -> Result<Nonces, Thrown> {
        Ok(Nonces::default())
    }

    fn disable_csp(&self) {
        self.disable_calls.fetch_add(1, Ordering::SeqCst);
    }

    fn update_response_headers(
        &self,
        _: &Request,
        _: &mut Response,
    ) -> Result<Option<Nonces>, Thrown> {
        self.update_calls.fetch_add(1, Ordering::SeqCst);
        // Unconfigured, a mock's array method returns [].
        Ok(self.nonces.clone())
    }
}

/// `$this->createMock(DumpDataCollector::class)`.
struct MockDumpDataCollector {
    dumps_count: i64,
    count_calls: AtomicUsize,
    nonces: Mutex<Vec<(Option<String>, Option<String>)>>,
}

impl DumpNonceTarget for MockDumpDataCollector {
    fn get_dumps_count(&self) -> i64 {
        self.count_calls.fetch_add(1, Ordering::SeqCst);
        self.dumps_count
    }

    fn set_nonce(&self, script_nonce: Option<&str>, style_nonce: Option<&str>) {
        self.nonces
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((
                script_nonce.map(str::to_owned),
                style_nonce.map(str::to_owned),
            ));
    }
}

fn csp_listener(
    csp_handler: &Arc<MockCspHandler>,
    dump_data_collector: &Arc<MockDumpDataCollector>,
) -> WebDebugToolbarListener {
    listener(
        "WDT",
        Options {
            mode: ENABLED,
            excluded_ajax_paths: String::new(),
            csp_handler: Some(csp_handler.clone()),
            dump_data_collector: Some(dump_data_collector.clone()),
            ..Options::default()
        },
    )
}

#[test]
fn testCspNonceIsForwardedToDumpDataCollectorWhenDumperWasUsed() {
    let mut response = response(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let csp_handler = Arc::new(MockCspHandler {
        nonces: Some(Nonces::new("script-abc", "style-xyz")),
        disable_calls: AtomicUsize::new(0),
        update_calls: AtomicUsize::new(0),
    });
    let dump_data_collector = Arc::new(MockDumpDataCollector {
        dumps_count: 1,
        count_calls: AtomicUsize::new(0),
        nonces: Mutex::new(Vec::new()),
    });

    let response = respond(
        &csp_listener(&csp_handler, &dump_data_collector),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(0, csp_handler.disable_calls.load(Ordering::SeqCst));
    assert_eq!(1, csp_handler.update_calls.load(Ordering::SeqCst));
    assert_eq!(1, dump_data_collector.count_calls.load(Ordering::SeqCst));
    assert_eq!(
        vec![(Some("script-abc".to_owned()), Some("style-xyz".to_owned()))],
        *dump_data_collector.nonces.lock().unwrap()
    );
    assert_eq!(
        Some("<html><head></head><body>\nWDT\n</body></html>".to_owned()),
        content(&response)
    );
}

#[test]
fn testCspNonceIsNotForwardedIfDumperWasNotUsed() {
    let mut response = response(PAGE, 200);
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let csp_handler = Arc::new(MockCspHandler {
        nonces: None,
        disable_calls: AtomicUsize::new(0),
        update_calls: AtomicUsize::new(0),
    });
    let dump_data_collector = Arc::new(MockDumpDataCollector {
        dumps_count: 0,
        count_calls: AtomicUsize::new(0),
        nonces: Mutex::new(Vec::new()),
    });

    let response = respond(
        &csp_listener(&csp_handler, &dump_data_collector),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(0, csp_handler.disable_calls.load(Ordering::SeqCst));
    assert_eq!(1, dump_data_collector.count_calls.load(Ordering::SeqCst));
    assert!(dump_data_collector.nonces.lock().unwrap().is_empty());
    assert_eq!(
        Some("<html><head></head><body>\nWDT\n</body></html>".to_owned()),
        content(&response)
    );
}

#[test]
fn testNullContentTypeWithNoDebugEnv() {
    let mut response = response(PAGE, 200);
    response
        .headers_mut()
        .set(b"Content-Type", HeaderValues::One(None), true)
        .unwrap();
    set(&mut response, "X-Debug-Token", "xxxxxxxx");

    let listener = listener(
        "WDT",
        Options {
            mode: ENABLED,
            ..Options::default()
        },
    );
    let mut event = event(Request::default(), MAIN_REQUEST, response);
    listener.on_kernel_response(&mut event).unwrap();

    // $this->expectNotToPerformAssertions();
}

fn ajax_listener(mode: i64, ajax_replace: bool) -> WebDebugToolbarListener {
    listener(
        "WDT",
        Options {
            mode,
            excluded_ajax_paths: String::new(),
            ajax_replace,
            ..Options::default()
        },
    )
}

#[test]
fn testAjaxReplaceHeaderOnDisabledToolbar() {
    let response = respond(
        &ajax_listener(DISABLED, true),
        Request::default(),
        MAIN_REQUEST,
        Response::default(),
    );

    assert!(!response.headers().has("Symfony-Debug-Toolbar-Replace"));
}

#[test]
fn testAjaxReplaceHeaderOnDisabledReplace() {
    let response = respond(
        &ajax_listener(ENABLED, false),
        Request::default(),
        MAIN_REQUEST,
        Response::default(),
    );

    assert!(!response.headers().has("Symfony-Debug-Toolbar-Replace"));
}

#[test]
fn testAjaxReplaceHeaderOnEnabledAndNonXHR() {
    let response = respond(
        &ajax_listener(ENABLED, true),
        Request::default(),
        MAIN_REQUEST,
        Response::default(),
    );

    assert!(!response.headers().has("Symfony-Debug-Toolbar-Replace"));
}

#[test]
fn testAjaxReplaceHeaderOnEnabledAndXHR() {
    let response = respond(
        &ajax_listener(ENABLED, true),
        xml_http_request(),
        MAIN_REQUEST,
        Response::default(),
    );

    assert_eq!(
        Some(PhpString::from("1")),
        response
            .headers()
            .get("Symfony-Debug-Toolbar-Replace", None)
    );
}

#[test]
fn testAjaxReplaceHeaderOnEnabledAndXHRButPreviouslySet() {
    let mut response = Response::default();
    set(&mut response, "Symfony-Debug-Toolbar-Replace", "0");

    let response = respond(
        &ajax_listener(ENABLED, true),
        xml_http_request(),
        MAIN_REQUEST,
        response,
    );

    assert_eq!(
        Some(PhpString::from("0")),
        response
            .headers()
            .get("Symfony-Debug-Toolbar-Replace", None)
    );
}

/// `new EventStreamResponse($callback, 200, ['X-Debug-Token' => ..., 'X-Debug-Token-Link' => ...])`.
fn event_stream(callback: EventCallback) -> Response {
    event_stream_response::new(
        Some(callback),
        200,
        [
            ("X-Debug-Token", HeaderValues::from("aabbcc")),
            ("X-Debug-Token-Link", HeaderValues::from("test://foobar")),
        ],
        None,
    )
    .unwrap()
}

#[test]
fn testEventStreamResponseHasDebugEvents() {
    let response = event_stream(Arc::new(|_| {
        let events: Events = Box::new(std::iter::once(Ok(ServerEvent::data("some data"))));
        Ok(Some(events))
    }));

    let mut response = respond(
        &default_listener(),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    let (output, result) = output_of(|| response.send(false).map(|_| ()));
    result.unwrap();
    assert_eq!(
        "event: symfony:debug:started
data: aabbcc
data: test://foobar

data: some data

event: symfony:debug:finished
data: -

",
        output
    );
}

#[test]
fn testEventStreamResponseHasDebugEventForException() {
    let response = event_stream(Arc::new(|_| {
        let events: Events = Box::new(
            [
                Ok(ServerEvent::data("some data")),
                Err(
                    Arc::new(Thrown::new("RuntimeException", "Something went wrong", 0))
                        as symfony_http_foundation::streamed_response::Throwable,
                ),
            ]
            .into_iter(),
        );
        Ok(Some(events))
    }));

    let mut response = respond(
        &default_listener(),
        Request::default(),
        MAIN_REQUEST,
        response,
    );

    let (output, result) = output_of(|| response.send(false).map(|_| ()));
    assert_eq!(
        "event: symfony:debug:started
data: aabbcc
data: test://foobar

data: some data

event: symfony:debug:error
data: error

event: symfony:debug:finished
data: -

",
        output
    );
    let error = result.unwrap_err();
    let thrown = error.downcast_ref::<Thrown>().unwrap();
    assert_eq!("RuntimeException", thrown.class);
    assert_eq!(PhpString::from("Something went wrong"), thrown.message);
}
