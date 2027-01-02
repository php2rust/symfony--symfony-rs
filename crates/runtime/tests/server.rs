//! The HTTP adapter and `HttpKernelRunner`: the parameters nginx sends,
//! the response it makes of PHP-FPM's, and whole requests through
//! `FrontController` with a small kernel (the response sent before
//! `terminate()` ends, uploaded files removed, an uncaught throwable, the
//! paths the web server refuses).
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, HttpBody, to_bytes};
use axum::http::{Request, StatusCode};
use php2rs_compatibility_tools::value::datetime::{
    date_default_timezone_get, date_default_timezone_set,
};
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_runtime::http_kernel_runner::{HttpKernelRunner, RunnableKernel};
use php2rs_rustfony_runtime::server::{
    FrontController, NGINX_BUFFER, ServerConfig, fastcgi_params, into_response,
};
use symfony_error_handler::engine::{self, ExceptionCallable};
use symfony_http_foundation::event_stream_response::{self, EventCallback, Events};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::php::{
    FinishRequest, OutputCall, set_globals, take_globals, with_output,
};
use symfony_http_foundation::request::Request as PhpRequest;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::sapi::{CgiResponse, Ini};
use symfony_http_foundation::server_event::ServerEvent;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::{HttpKernelInterface, TerminableInterface};
use tower::ServiceExt;

fn texts(params: &[(PhpString, PhpString)]) -> Vec<(String, String)> {
    params
        .iter()
        .map(|(n, v)| {
            (
                n.to_string_lossy().into_owned(),
                v.to_string_lossy().into_owned(),
            )
        })
        .collect()
}

#[test]
fn sends_nginx_fastcgi_params() {
    let (parts, ()) = Request::builder()
        .method("POST")
        .uri("/inspect?a=1&b")
        .header("Host", "lab.example")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Cookie", "a=1")
        .header("Cookie", "b=2")
        .header("Accept", "text/html")
        .header("Accept", "*/*")
        .header("X_Underscore", "dropped")
        .header("Proxy", "http://evil")
        .body(())
        .unwrap()
        .into_parts();
    let config = ServerConfig {
        server_name: PhpString::from("lab.example"),
        ..ServerConfig::default()
    };
    let params = fastcgi_params(
        &parts,
        3,
        &config,
        SocketAddr::from(([192, 0, 2, 10], 50432)),
    );
    let expected: Vec<(String, String)> = [
        ("QUERY_STRING", "a=1&b"),
        ("REQUEST_METHOD", "POST"),
        ("CONTENT_TYPE", "application/x-www-form-urlencoded"),
        ("CONTENT_LENGTH", "3"),
        ("SCRIPT_NAME", "/index.php"),
        ("REQUEST_URI", "/inspect?a=1&b"),
        ("DOCUMENT_URI", "/index.php"),
        ("DOCUMENT_ROOT", "/srv/app/public"),
        ("SERVER_PROTOCOL", "HTTP/1.1"),
        ("REQUEST_SCHEME", "http"),
        ("GATEWAY_INTERFACE", "CGI/1.1"),
        ("SERVER_SOFTWARE", "nginx"),
        ("REMOTE_ADDR", "192.0.2.10"),
        ("REMOTE_PORT", "50432"),
        ("SERVER_ADDR", "127.0.0.1"),
        ("SERVER_PORT", "80"),
        ("SERVER_NAME", "lab.example"),
        ("REDIRECT_STATUS", "200"),
        ("SCRIPT_FILENAME", "/srv/app/public/index.php"),
        ("HTTP_HOST", "lab.example"),
        ("HTTP_CONTENT_TYPE", "application/x-www-form-urlencoded"),
        ("HTTP_COOKIE", "a=1; b=2"),
        ("HTTP_ACCEPT", "text/html, */*"),
    ]
    .iter()
    .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
    .collect();
    assert_eq!(expected, texts(&params));

    let https = ServerConfig {
        https: true,
        server_addr: SocketAddr::from(([127, 0, 0, 1], 443)),
        ..ServerConfig::default()
    };
    let (parts, ()) = Request::builder().uri("/").body(()).unwrap().into_parts();
    let params = texts(&fastcgi_params(&parts, 0, &https, https.remote_addr));
    assert!(params.contains(&("HTTPS".to_owned(), "on".to_owned())));
    assert!(params.contains(&("REQUEST_SCHEME".to_owned(), "https".to_owned())));
    assert!(params.contains(&("CONTENT_LENGTH".to_owned(), String::new())));
}

#[tokio::test]
async fn passes_php_fpm_responses_as_nginx_does() {
    let lines = |lines: &[&str]| CgiResponse {
        headers: lines.iter().map(|l| PhpString::from(*l)).collect(),
        body: b"body".to_vec(),
    };
    let response = into_response(
        &lines(&[
            "Status: 404 Not Found",
            "X-A: 1",
            "x-a: 2",
            "NoColon",
            "Bad Name: v",
            "Content-type: text/html; charset=UTF-8",
        ]),
        false,
    );
    assert_eq!(StatusCode::NOT_FOUND, response.status());
    let values: Vec<_> = response.headers().get_all("x-a").iter().collect();
    assert_eq!(values, ["1", "2"]);
    assert!(response.headers().get("nocolon").is_none());
    assert_eq!(
        response.headers()["content-type"],
        "text/html; charset=UTF-8"
    );
    assert_eq!(
        &to_bytes(response.into_body(), 64).await.unwrap()[..],
        b"body"
    );

    for (status, expected) in [
        ("Status: 299", 299),
        ("Status: 99 Low", 502),
        ("Status: abc", 502),
        ("Status: 4040 Long", 404),
    ] {
        let response = into_response(&lines(&[status]), true);
        assert_eq!(expected, response.status().as_u16(), "{status}");
        assert!(to_bytes(response.into_body(), 64).await.unwrap().is_empty());
    }
}

/// A kernel that answers with a fixed response and reports `terminate()`.
struct FakeKernel {
    content: &'static str,
    fail: bool,
    terminated: Mutex<std::sync::mpsc::Sender<&'static str>>,
}

impl HttpKernelInterface for FakeKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        if self.fail {
            return Err(PhpException::new(PhpClass::LogicException, "broken").throwable());
        }
        let uri = request.with_mut(PhpRequest::get_request_uri).unwrap();
        let headers = ResponseHeaderBag::new([("X-Uri", uri)]).unwrap();
        Ok(Handle::new(
            Response::new(Some(self.content), 201, headers).unwrap(),
        ))
    }
}

impl TerminableInterface for FakeKernel {
    fn terminate(&self, _: &RequestHandle, _: &ResponseHandle) -> Result<(), Throwable> {
        // terminate() runs after the client has the response.
        std::thread::sleep(Duration::from_millis(50));
        let _ = self.terminated.lock().unwrap().send("terminated");
        Ok(())
    }
}

impl RunnableKernel for FakeKernel {
    fn as_terminable(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }
}

fn front(fail: bool) -> (axum::Router, Receiver<&'static str>) {
    let (sender, receiver) = channel();
    let sender = Arc::new(Mutex::new(sender));
    let kernel = Arc::new(move || {
        let kernel: Arc<dyn RunnableKernel> = Arc::new(FakeKernel {
            content: "made",
            fail,
            terminated: Mutex::new(sender.lock().unwrap().clone()),
        });
        Ok(kernel)
    });
    let front = FrontController::new(ServerConfig::default(), Ini::default(), kernel);
    (Arc::new(front).router(), receiver)
}

#[tokio::test(flavor = "multi_thread")]
async fn serves_the_kernel_and_terminates_after_the_response() {
    let (router, terminated) = front(false);
    let response = router
        .oneshot(
            Request::builder()
                .uri("/x?y=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::CREATED, response.status());
    assert_eq!(response.headers()["x-uri"], "/x?y=1");
    assert_eq!(response.headers()["cache-control"], "no-cache, private");
    // The response came back while terminate() was still running.
    assert!(terminated.try_recv().is_err());
    assert_eq!(
        &to_bytes(response.into_body(), 64).await.unwrap()[..],
        b"made"
    );
    assert_eq!(
        Ok("terminated"),
        terminated.recv_timeout(Duration::from_secs(5))
    );
}

/// A kernel that answers with a `StreamedResponse` of chunks.
struct StreamingKernel;

impl HttpKernelInterface for StreamingKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        let chunks = ["first ", "second ", "third"].map(PhpString::from).to_vec();
        let response = streamed_response::new(
            CallbackOrChunks::Chunks(chunks),
            200,
            ResponseHeaderBag::new([("Content-Type", "text/plain")]).unwrap(),
        )
        .unwrap();
        Ok(Handle::new(response))
    }
}

impl RunnableKernel for StreamingKernel {}

/// A kernel that throws, with the exception handler `handler`. Also waits
/// until the shutdown function has run.
async fn uncaught(handler: ExceptionCallable) -> (StatusCode, Vec<u8>) {
    let (sender, _receiver) = channel();
    let sender = Arc::new(Mutex::new(sender));
    let kernel = Arc::new(move || {
        let kernel: Arc<dyn RunnableKernel> = Arc::new(FakeKernel {
            content: "made",
            fail: true,
            terminated: Mutex::new(sender.lock().unwrap().clone()),
        });
        Ok(kernel)
    });
    let (ended, end) = channel();
    let ended = Mutex::new(ended);
    let front = FrontController::new(ServerConfig::default(), Ini::default(), kernel)
        .with_bootstrap(Arc::new(move || {
            engine::set_exception_handler(Some(handler.clone()));
        }))
        .with_shutdown(Arc::new(move || {
            ended.lock().unwrap().send(()).unwrap();
        }));
    let response = Arc::new(front)
        .router()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 64).await.unwrap();
    end.recv_timeout(Duration::from_secs(5)).unwrap();
    (status, body.to_vec())
}

#[tokio::test(flavor = "multi_thread")]
async fn an_uncaught_throwable_goes_to_the_exception_handler() {
    let handler = ExceptionCallable::closure(Arc::new(|error| {
        let headers = ResponseHeaderBag::new([("X-Handled", "yes")]).unwrap();
        let content = format!("handled: {}", error.message);
        let mut response = Response::new(Some(content), 503, headers).unwrap();
        response.send(true).unwrap();
        Ok(())
    }));
    assert_eq!(
        (StatusCode::SERVICE_UNAVAILABLE, b"handled: broken".to_vec()),
        uncaught(handler).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_exception_handler_that_throws_leaves_the_error_uncaught() {
    let handler = ExceptionCallable::closure(Arc::new(Err));
    assert_eq!(
        (StatusCode::INTERNAL_SERVER_ERROR, Vec::new()),
        uncaught(handler).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_streamed_response_is_sent_by_its_callback() {
    let kernel = Arc::new(|| {
        let kernel: Arc<dyn RunnableKernel> = Arc::new(StreamingKernel);
        Ok(kernel)
    });
    let front = FrontController::new(ServerConfig::default(), Ini::default(), kernel);
    let response = Arc::new(front)
        .router()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(StatusCode::OK, response.status());
    // PHP-FPM adds `default_charset` to a text type set by `header()`.
    assert_eq!(
        response.headers()["content-type"],
        "text/plain;charset=UTF-8"
    );
    assert_eq!(
        &to_bytes(response.into_body(), 64).await.unwrap()[..],
        b"first second third"
    );
}

/// A kernel whose streamed response writes `first`, flushes, waits for
/// the test, then writes `rest`; with the headers it is given.
struct PausingKernel {
    first: Vec<u8>,
    rest: Vec<u8>,
    headers: Vec<(&'static str, &'static str)>,
    go: Arc<Mutex<Receiver<()>>>,
}

impl HttpKernelInterface for PausingKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        let (first, rest, go) = (self.first.clone(), self.rest.clone(), self.go.clone());
        let callback = Arc::new(move || {
            streamed_response::echo(PhpString::from(first.clone()));
            streamed_response::flush();
            // A closed channel (the test gave up) ends the wait too.
            let _ = go.lock().unwrap().recv_timeout(Duration::from_secs(5));
            streamed_response::echo(PhpString::from(rest.clone()));
            Ok(())
        });
        let headers = ResponseHeaderBag::new(self.headers.iter().copied()).unwrap();
        let response =
            streamed_response::new(CallbackOrChunks::Callback(callback), 200, headers).unwrap();
        Ok(Handle::new(response))
    }
}

impl RunnableKernel for PausingKernel {}

/// Serves a `PausingKernel`; the sender lets its script go on.
async fn pausing(
    first: &[u8],
    rest: &[u8],
    headers: Vec<(&'static str, &'static str)>,
) -> (axum::response::Response, std::sync::mpsc::Sender<()>) {
    let (go, wait) = channel();
    let wait = Arc::new(Mutex::new(wait));
    let (first, rest) = (first.to_vec(), rest.to_vec());
    let kernel = Arc::new(move || {
        let kernel: Arc<dyn RunnableKernel> = Arc::new(PausingKernel {
            first: first.clone(),
            rest: rest.clone(),
            headers: headers.clone(),
            go: wait.clone(),
        });
        Ok(kernel)
    });
    let front = FrontController::new(ServerConfig::default(), Ini::default(), kernel);
    let response = Arc::new(front)
        .router()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    (response, go)
}

/// The next piece of a body, or `None` when it has ended; `Err` when none
/// came within the wait.
async fn next_piece(body: &mut Body, wait: Duration) -> Result<Option<Vec<u8>>, ()> {
    let frame = std::future::poll_fn(|cx| std::pin::Pin::new(&mut *body).poll_frame(cx));
    match tokio::time::timeout(wait, frame).await {
        Err(_) => Err(()),
        Ok(None) => Ok(None),
        Ok(Some(frame)) => Ok(Some(
            frame.unwrap().into_data().map_or_default(|d| d.to_vec()),
        )),
    }
}

/// Every remaining byte of a body.
async fn rest_of(body: &mut Body) -> Vec<u8> {
    let mut all = Vec::new();
    while let Ok(Some(piece)) = next_piece(body, Duration::from_secs(5)).await {
        all.extend_from_slice(&piece);
    }
    all
}

#[tokio::test(flavor = "multi_thread")]
async fn x_accel_buffering_no_passes_each_flush_on() {
    let (response, go) = pausing(b"first", b" rest", vec![("X-Accel-Buffering", "no")]).await;
    assert_eq!(StatusCode::OK, response.status());
    // nginx hides the header from the client, and sends no length.
    assert!(response.headers().get("x-accel-buffering").is_none());
    assert!(response.headers().get("content-length").is_none());
    let mut body = response.into_body();
    // The flushed part arrives while the script still waits.
    assert_eq!(
        Ok(Some(b"first".to_vec())),
        next_piece(&mut body, Duration::from_secs(5)).await
    );
    go.send(()).unwrap();
    assert_eq!(b" rest".to_vec(), rest_of(&mut body).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn buffering_holds_a_small_flush_until_the_end() {
    let (response, go) = pausing(b"first", b" rest", Vec::new()).await;
    // The head comes at the first flush; the body waits in nginx's buffer.
    assert_eq!(StatusCode::OK, response.status());
    let mut body = response.into_body();
    assert_eq!(
        Err(()),
        next_piece(&mut body, Duration::from_millis(300)).await
    );
    go.send(()).unwrap();
    assert_eq!(b"first rest".to_vec(), rest_of(&mut body).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn buffering_passes_a_full_buffer_on() {
    let first = vec![b'a'; NGINX_BUFFER];
    let (response, go) = pausing(&first, b"end", Vec::new()).await;
    let mut body = response.into_body();
    assert_eq!(
        Ok(Some(first.clone())),
        next_piece(&mut body, Duration::from_secs(5)).await
    );
    go.send(()).unwrap();
    assert_eq!(b"end".to_vec(), rest_of(&mut body).await);
}

#[tokio::test]
async fn nginx_hides_the_x_accel_headers() {
    let response = into_response(
        &CgiResponse {
            headers: [
                "X-Accel-Redirect: /protected/file",
                "x-accel-expires: 10",
                "X-Accel-Limit-Rate: 100",
                "X-Accel-Buffering: no",
                "X-Accel-Charset: utf-8",
                "X-Accel-Other: kept",
                "Content-Type: text/plain",
            ]
            .map(PhpString::from)
            .to_vec(),
            body: b"x".to_vec(),
        },
        false,
    );
    let names: Vec<&str> = response
        .headers()
        .keys()
        .map(axum::http::HeaderName::as_str)
        .collect();
    assert_eq!(vec!["x-accel-other", "content-type"], names);
}

/// A kernel answering with an `EventStreamResponse` whose generator
/// waits for the test before each event after the first, and counts the
/// events it yields.
struct EventKernel {
    go: Arc<Mutex<Receiver<()>>>,
    yielded: Arc<std::sync::atomic::AtomicUsize>,
}

impl HttpKernelInterface for EventKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        let (go, yielded) = (self.go.clone(), self.yielded.clone());
        let callback: EventCallback = Arc::new(move |_| {
            let (go, yielded) = (go.clone(), yielded.clone());
            let events: Events = Box::new((0..5).map(move |i| {
                if i > 0 {
                    let _ = go.lock().unwrap().recv_timeout(Duration::from_secs(5));
                }
                yielded.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(ServerEvent::data(format!("event {i}").as_str()))
            }));
            Ok(Some(events))
        });
        let response =
            event_stream_response::new(Some(callback), 200, [("", ""); 0], None).unwrap();
        Ok(Handle::new(response))
    }
}

impl RunnableKernel for EventKernel {}

async fn events() -> (
    axum::response::Response,
    std::sync::mpsc::Sender<()>,
    Arc<std::sync::atomic::AtomicUsize>,
) {
    let (go, wait) = channel();
    let wait = Arc::new(Mutex::new(wait));
    let yielded = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = yielded.clone();
    let kernel = Arc::new(move || {
        let kernel: Arc<dyn RunnableKernel> = Arc::new(EventKernel {
            go: wait.clone(),
            yielded: counter.clone(),
        });
        Ok(kernel)
    });
    let front = FrontController::new(ServerConfig::default(), Ini::default(), kernel);
    let response = Arc::new(front)
        .router()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    (response, go, yielded)
}

#[tokio::test(flavor = "multi_thread")]
async fn server_events_reach_the_client_as_they_are_sent() {
    let (response, go, _) = events().await;
    // PHP-FPM adds `default_charset` to a text type set by `header()`.
    assert_eq!(
        response.headers()["content-type"],
        "text/event-stream;charset=UTF-8"
    );
    assert!(response.headers().get("x-accel-buffering").is_none());
    let mut body = response.into_body();
    let mut seen = Vec::new();
    // Each event is passed on before the generator is let go on.
    for i in 0..5 {
        while !String::from_utf8_lossy(&seen).contains(&format!("data: event {i}\n\n")) {
            let piece = next_piece(&mut body, Duration::from_secs(5)).await;
            seen.extend(piece.unwrap().unwrap());
        }
        let _ = go.send(());
    }
    assert_eq!(
        "data: event 0\n\ndata: event 1\n\ndata: event 2\n\ndata: event 3\n\ndata: event 4\n\n",
        String::from_utf8_lossy(&seen)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_gone_ends_the_event_loop() {
    let (response, go, yielded) = events().await;
    let mut body = response.into_body();
    let first = next_piece(&mut body, Duration::from_secs(5)).await;
    assert!(first.unwrap().is_some());
    drop(body);
    // The next event's flush finds the client gone; connection_aborted()
    // then ends the loop before the event after it.
    for _ in 0..4 {
        let _ = go.send(());
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let count = yielded.load(std::sync::atomic::Ordering::SeqCst);
    assert!(count < 5, "{count} events yielded");
}

/// A kernel that answers with the default time zone it finds, and leaves
/// another one behind.
struct TimeZoneKernel;

impl HttpKernelInterface for TimeZoneKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        let found = date_default_timezone_get().name();
        date_default_timezone_set("Europe/Paris");
        Ok(Handle::new(
            Response::new(Some(&*found), 200, ResponseHeaderBag::empty()).unwrap(),
        ))
    }
}

impl RunnableKernel for TimeZoneKernel {}

/// PHP ends a request with everything it set. A runtime with one blocking
/// thread would give the second request the thread of the first.
#[test]
fn a_request_does_not_see_what_another_one_set() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let kernel: php2rs_rustfony_runtime::server::KernelFactory =
        Arc::new(|| Ok(Arc::new(TimeZoneKernel) as Arc<dyn RunnableKernel>));
    let router = Arc::new(FrontController::new(
        ServerConfig::default(),
        Ini::default(),
        kernel,
    ))
    .router();
    runtime.block_on(async {
        for _ in 0..2 {
            let request = Request::builder().uri("/").body(Body::empty()).unwrap();
            let response = router.clone().oneshot(request).await.unwrap();
            let body = to_bytes(response.into_body(), 64).await.unwrap();
            assert_eq!(&body[..], b"UTC");
        }
    });
}

/// A kernel that counts the requests that run at the same time.
struct CountingKernel {
    running: Arc<AtomicUsize>,
    most: Arc<AtomicUsize>,
}

impl HttpKernelInterface for CountingKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        let running = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(running, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(20));
        self.running.fetch_sub(1, Ordering::SeqCst);
        Ok(Handle::new(
            Response::new(Some("ok"), 200, ResponseHeaderBag::empty()).unwrap(),
        ))
    }
}

impl RunnableKernel for CountingKernel {}

#[tokio::test]
async fn max_children_limits_the_requests_that_run_at_once() {
    let most = Arc::new(AtomicUsize::new(0));
    let running = Arc::new(AtomicUsize::new(0));
    let seen = most.clone();
    let kernel: php2rs_rustfony_runtime::server::KernelFactory = Arc::new(move || {
        Ok(Arc::new(CountingKernel {
            running: running.clone(),
            most: most.clone(),
        }) as Arc<dyn RunnableKernel>)
    });
    let config = ServerConfig {
        max_children: 2,
        ..ServerConfig::default()
    };
    let router = Arc::new(FrontController::new(config, Ini::default(), kernel)).router();
    let requests: Vec<_> = (0..6)
        .map(|_| {
            let request = Request::builder().uri("/").body(Body::empty()).unwrap();
            tokio::spawn(router.clone().oneshot(request))
        })
        .collect();
    for request in requests {
        assert_eq!(StatusCode::OK, request.await.unwrap().unwrap().status());
    }
    assert_eq!(2, seen.load(Ordering::SeqCst));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_uncaught_throwable_is_a_500() {
    let (router, _) = front(true);
    let response = router
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(StatusCode::INTERNAL_SERVER_ERROR, response.status());
    assert!(to_bytes(response.into_body(), 64).await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_web_server_refuses_php_paths_and_large_bodies() {
    for path in ["/index.php", "/index.php/x", "/other.php"] {
        let (router, _) = front(false);
        let response = router
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(StatusCode::NOT_FOUND, response.status(), "{path}");
    }
    let (router, _) = front(false);
    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/")
                .body(Body::from(vec![b'x'; 1024 * 1024 + 1]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::PAYLOAD_TOO_LARGE, response.status());
}

/// A kernel whose controller sees the uploaded file.
struct UploadKernel(Arc<Mutex<Vec<String>>>);

impl HttpKernelInterface for UploadKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let files = request.with(|r| r.files().all().clone());
        for (_, value) in files.iter() {
            if let Some(file) = symfony_http_foundation::file_bag::uploaded_file(value) {
                let path = String::from_utf8_lossy(file.file().get_pathname()).into_owned();
                assert!(std::path::Path::new(&path).exists());
                self.0.lock().unwrap().push(path);
            }
        }
        Ok(Handle::new(Response::default()))
    }
}

impl RunnableKernel for UploadKernel {}

#[tokio::test(flavor = "multi_thread")]
async fn uploaded_files_are_removed_after_the_request() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kernel_seen = seen.clone();
    let kernel = Arc::new(move || {
        let kernel: Arc<dyn RunnableKernel> = Arc::new(UploadKernel(kernel_seen.clone()));
        Ok(kernel)
    });
    let router = Arc::new(FrontController::new(
        ServerConfig::default(),
        Ini::default(),
        kernel,
    ))
    .router();
    let body = "--b\r\nContent-Disposition: form-data; name=\"f\"; filename=\"a.txt\"\r\n\r\ndata\r\n--b--\r\n";
    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/")
                .header("Content-Type", "multipart/form-data; boundary=b")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::OK, response.status());
    let path = seen
        .lock()
        .unwrap()
        .pop()
        .expect("the controller saw the file");
    let mut gone = false;
    for _ in 0..100 {
        if !std::path::Path::new(&path).exists() {
            gone = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(gone, "{path} was not removed");
}

/// A kernel that only records whether it was terminated.
struct Recorder(Mutex<bool>);

impl HttpKernelInterface for Recorder {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

impl TerminableInterface for Recorder {
    fn terminate(&self, _: &RequestHandle, _: &ResponseHandle) -> Result<(), Throwable> {
        *self.0.lock().unwrap() = true;
        Ok(())
    }
}

impl RunnableKernel for Recorder {
    fn as_terminable(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }
}

fn finishes(finish: FinishRequest, debug: bool) -> (Vec<OutputCall>, bool) {
    set_globals(symfony_http_foundation::php::Globals::default());
    with_output(|o| {
        o.finish_request = finish;
        o.sapi = PhpString::from("fpm-fcgi");
    });
    let kernel = Arc::new(Recorder(Mutex::new(false)));
    let request = Handle::new(PhpRequest::create("/").unwrap());
    let code = HttpKernelRunner::new(kernel.clone(), request, debug)
        .run()
        .unwrap();
    assert_eq!(0, code);
    let calls = take_globals().output.calls;
    let terminated = *kernel.0.lock().unwrap();
    (calls, terminated)
}

/// A service that keeps the request it worked for.
#[derive(Debug)]
struct Keeper(RequestHandle);

impl PhpObject for Keeper {
    fn class(&self) -> &'static str {
        "App\\Keeper"
    }

    fn properties(&self) -> PhpArray {
        let method = self.0.with_mut(PhpRequest::get_method);
        PhpArray::from_iter([("method", Value::from(method.unwrap_or_default()))])
    }
}

/// PHP's cycle collector frees the two.
#[test]
fn the_runner_frees_a_request_and_a_service_that_keep_each_other() {
    set_globals(symfony_http_foundation::php::Globals::default());
    let request = Handle::new(PhpRequest::create("/").unwrap());
    let keeper: Arc<dyn PhpObject> = Arc::new(Keeper(request.clone()));
    let kept = Arc::downgrade(&keeper);
    request.with_mut(|r| r.attributes_mut().set("keeper", Value::Object(keeper)));

    HttpKernelRunner::new(Arc::new(Recorder(Mutex::new(false))), request, false)
        .run()
        .unwrap();

    take_globals();
    assert_eq!(kept.strong_count(), 0);
}

#[test]
fn the_runner_finishes_the_request_as_the_sapi_allows() {
    let last = |calls: &[OutputCall]| calls.last().cloned();
    let (calls, terminated) = finishes(FinishRequest::FastCgi, false);
    assert_eq!(Some(OutputCall::FastcgiFinishRequest), last(&calls));
    assert!(terminated);
    // send(false) does not finish the request itself.
    assert_eq!(
        1,
        calls
            .iter()
            .filter(|c| **c == OutputCall::FastcgiFinishRequest)
            .count()
    );
    let (calls, _) = finishes(FinishRequest::LiteSpeed, false);
    assert_eq!(Some(OutputCall::LitespeedFinishRequest), last(&calls));
    for (finish, debug) in [(FinishRequest::FastCgi, true), (FinishRequest::None, false)] {
        let (calls, terminated) = finishes(finish, debug);
        assert_eq!(Some(OutputCall::Flush), last(&calls));
        assert!(terminated);
    }
}
