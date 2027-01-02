//! SubRequestHandlerTest.php at symfony/http-kernel v8.2.3, on
//! `http_cache::sub_request_handler::handle`. Names and assertions are
//! PHPUnit's; `TestSubRequestHandlerKernel` runs its callback and answers
//! an empty response. The trusted proxies are this thread's, so the
//! `tearDown()` restore is each test's last step.
//!
//! Upstream: symfony/http-kernel Tests/HttpCache/SubRequestHandlerTest.php

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_cache::sub_request_handler;
use php2rs_rustfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_foundation::request::{Create, Duplicate, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

type Callback = Box<dyn Fn(&mut Request) + Send + Sync>;

/// `TestSubRequestHandlerKernel`.
struct TestSubRequestHandlerKernel(Callback);

impl HttpKernelInterface for TestSubRequestHandlerKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        request.with_mut(|r| (self.0)(r));
        Ok(Handle::new(Response::default()))
    }
}

fn get_global_state() -> (Vec<PhpString>, i64) {
    (
        Request::get_trusted_proxies(),
        Request::get_trusted_header_set(),
    )
}

fn create() -> RequestHandle {
    let request = Request::create("/").unwrap();
    Handle::new(request)
}

fn set(request: &RequestHandle, server: &[(&str, &str)], headers: &[(&str, &str)]) {
    request.with_mut(|r| {
        for (key, value) in server {
            r.server_mut().set(key, Value::string(*value));
        }
        for (key, value) in headers {
            r.headers_mut().set(key.as_bytes(), *value, true).unwrap();
        }
    });
}

fn header(r: &Request, name: &str) -> Option<String> {
    r.headers()
        .get(name, None)
        .map(|v| v.to_string_lossy().into_owned())
}

fn remote_addr(r: &Request) -> Value {
    r.server().get("REMOTE_ADDR", Value::Null)
}

fn client_ip(r: &mut Request) -> String {
    r.get_client_ip()
        .unwrap()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn run(test: impl FnOnce()) {
    let global_state = get_global_state();
    test();
    Request::set_trusted_proxies(global_state.0, global_state.1).unwrap();
}

#[test]
fn testTrustedHeadersAreKept() {
    run(|| {
        Request::set_trusted_proxies(["10.0.0.1"], -1).unwrap();
        let global_state = get_global_state();

        let request = create();
        set(
            &request,
            &[("REMOTE_ADDR", "10.0.0.1")],
            &[
                ("X-Forwarded-For", "10.0.0.2"),
                ("X-Forwarded-Host", "Good"),
                ("X-Forwarded-Port", "1234"),
                ("X-Forwarded-Proto", "https"),
                ("X-Forwarded-Prefix", "/admin"),
            ],
        );

        let kernel = TestSubRequestHandlerKernel(Box::new(|request| {
            assert_eq!(Value::string("127.0.0.1"), remote_addr(request));
            assert_eq!("10.0.0.2", client_ip(request));
            assert_eq!(Some("Good".to_owned()), header(request, "X-Forwarded-Host"));
            assert_eq!(Some("1234".to_owned()), header(request, "X-Forwarded-Port"));
            assert_eq!(
                Some("https".to_owned()),
                header(request, "X-Forwarded-Proto")
            );
            assert_eq!(
                Some("/admin".to_owned()),
                header(request, "X-Forwarded-Prefix")
            );
        }));

        sub_request_handler::handle(&kernel, &request, MAIN_REQUEST, true).unwrap();

        assert_eq!(global_state, get_global_state());
    });
}

#[test]
fn testUntrustedHeadersAreRemoved() {
    run(|| {
        let global_state = get_global_state();
        let request = create();
        set(
            &request,
            &[("REMOTE_ADDR", "10.0.0.1")],
            &[
                ("X-Forwarded-For", "10.0.0.2"),
                ("X-Forwarded-Host", "Evil"),
                ("X-Forwarded-Port", "1234"),
                ("X-Forwarded-Proto", "http"),
                ("X-Forwarded-Prefix", "/admin"),
                ("Forwarded", "Evil2"),
            ],
        );

        let kernel = TestSubRequestHandlerKernel(Box::new(|request| {
            assert_eq!(Value::string("127.0.0.1"), remote_addr(request));
            assert_eq!("10.0.0.1", client_ip(request));
            assert!(!request.headers().has("X-Forwarded-Host"));
            assert!(!request.headers().has("X-Forwarded-Port"));
            assert!(!request.headers().has("X-Forwarded-Proto"));
            assert!(!request.headers().has("X-Forwarded-Prefix"));
            assert_eq!(
                Some("for=\"10.0.0.1\";host=\"localhost\";proto=http".to_owned()),
                header(request, "Forwarded")
            );
        }));

        sub_request_handler::handle(&kernel, &request, MAIN_REQUEST, true).unwrap();

        assert_eq!(global_state, get_global_state());
    });
}

#[test]
fn testTrustedForwardedHeader() {
    run(|| {
        Request::set_trusted_proxies(["10.0.0.1"], -1).unwrap();
        let global_state = get_global_state();

        let request = create();
        set(
            &request,
            &[("REMOTE_ADDR", "10.0.0.1")],
            &[(
                "Forwarded",
                "for=\"10.0.0.2\";host=\"foo.bar:1234\";proto=https",
            )],
        );

        let kernel = TestSubRequestHandlerKernel(Box::new(|request| {
            assert_eq!(Value::string("127.0.0.1"), remote_addr(request));
            assert_eq!("10.0.0.2", client_ip(request));
            assert_eq!(
                "foo.bar:1234",
                request.get_http_host().unwrap().to_string_lossy()
            );
            assert_eq!("https", request.get_scheme().unwrap());
            assert_eq!(Value::Int(1234), request.get_port().unwrap());
        }));

        sub_request_handler::handle(&kernel, &request, MAIN_REQUEST, true).unwrap();

        assert_eq!(global_state, get_global_state());
    });
}

#[test]
fn testTrustedXForwardedForHeader() {
    run(|| {
        Request::set_trusted_proxies(["10.0.0.1"], -1).unwrap();
        let global_state = get_global_state();

        let request = create();
        set(
            &request,
            &[("REMOTE_ADDR", "10.0.0.1")],
            &[
                ("X-Forwarded-For", "10.0.0.2"),
                ("X-Forwarded-Host", "foo.bar"),
                ("X-Forwarded-Proto", "https"),
                ("X-Forwarded-Prefix", "/admin"),
            ],
        );

        let kernel = TestSubRequestHandlerKernel(Box::new(|request| {
            assert_eq!(Value::string("127.0.0.1"), remote_addr(request));
            assert_eq!("10.0.0.2", client_ip(request));
            assert_eq!(
                "foo.bar",
                request.get_http_host().unwrap().to_string_lossy()
            );
            assert_eq!("https", request.get_scheme().unwrap());
            assert_eq!("/admin", request.get_base_url().unwrap().to_string_lossy());
        }));

        sub_request_handler::handle(&kernel, &request, MAIN_REQUEST, true).unwrap();

        assert_eq!(global_state, get_global_state());
    });
}

/// `Request::create($uri, 'GET', [], [], [], $server)`.
fn create_with_server(uri: &str, server: PhpArray) -> Request {
    Request::create_with(
        uri,
        Create {
            server,
            ..Create::default()
        },
    )
    .unwrap()
}

#[test]
fn testClientWithoutIpIsNotForwardedAsLocalhost() {
    let global_state = get_global_state();
    for address in [Some("unix:"), Some("@"), Some(""), None] {
        let request = create();
        set(&request, &[], &[("X-Forwarded-For", "10.0.0.2")]);
        match address {
            Some(address) => set(&request, &[("REMOTE_ADDR", address)], &[]),
            None => request.with_mut(|r| {
                r.server_mut().remove("REMOTE_ADDR");
            }),
        }

        let kernel = TestSubRequestHandlerKernel(Box::new(move |r| {
            assert_eq!(address.map_or(Value::Null, Value::from), remote_addr(r));
            assert_eq!(None, header(r, "X-Forwarded-For"));
            assert_eq!(address.map(PhpString::from), r.get_client_ip().unwrap());
        }));

        sub_request_handler::handle(&kernel, &request, MAIN_REQUEST, true).unwrap();
    }
    assert_eq!(global_state, get_global_state());
}

#[test]
fn testOtherRequestsFromLocalhostAreNotTrusted() {
    let global_state = get_global_state();
    let main_request = Handle::new(Request::create("https://example.com/").unwrap());
    set(
        &main_request,
        &[("REMOTE_ADDR", "127.0.0.1")],
        &[
            ("X-Forwarded-For", "10.0.0.2"),
            ("X-Forwarded-Host", "evil.example"),
            ("X-Forwarded-Proto", "http"),
            ("X-Forwarded-Prefix", "//evil.example"),
        ],
    );

    let main = main_request.clone();
    let kernel = TestSubRequestHandlerKernel(Box::new(move |r| {
        assert_eq!(r.get_host().unwrap(), "example.com");
        main.with_mut(|main| {
            assert_eq!("127.0.0.1", client_ip(main));
            assert_eq!(main.get_host().unwrap(), "example.com");
            assert!(main.is_secure().unwrap());
            assert_eq!(main.get_base_url().unwrap(), "");
        });
    }));

    let server = main_request.with(|r| r.server().all().clone());
    let sub_request = Handle::new(create_with_server("/_fragment", server));
    sub_request_handler::handle(&kernel, &sub_request, SUB_REQUEST, false).unwrap();

    assert_eq!(global_state, get_global_state());
}

#[test]
fn testRequestsCopiedFromTheSubRequestAreTrusted() {
    run(|| {
        Request::set_trusted_proxies(["10.0.0.1"], -1).unwrap();
        let request = create();
        set(
            &request,
            &[("REMOTE_ADDR", "10.0.0.1")],
            &[
                ("X-Forwarded-For", "10.0.0.2"),
                ("X-Forwarded-Host", "foo.bar"),
            ],
        );

        let kernel = TestSubRequestHandlerKernel(Box::new(|r| {
            let mut copy = create_with_server("/login", r.server().all().clone());
            assert_eq!("10.0.0.2", client_ip(&mut copy));
            assert_eq!(copy.get_host().unwrap(), "foo.bar");
            let mut duplicate = r.duplicate(Duplicate::default()).unwrap();
            assert_eq!("10.0.0.2", client_ip(&mut duplicate));
        }));

        sub_request_handler::handle(&kernel, &request, MAIN_REQUEST, true).unwrap();
    });
}

#[test]
fn testNestedSubRequestsKeepTheClientIp() {
    let request = create();
    set(&request, &[("REMOTE_ADDR", "10.0.0.1")], &[]);

    let kernel = TestSubRequestHandlerKernel(Box::new(|r| {
        let fragment_kernel = TestSubRequestHandlerKernel(Box::new(|fragment| {
            assert_eq!(Value::from("127.0.0.1"), remote_addr(fragment));
            assert_eq!("10.0.0.1", client_ip(fragment));
        }));

        let fragment = Handle::new(create_with_server("/_fragment", r.server().all().clone()));
        sub_request_handler::handle(&fragment_kernel, &fragment, SUB_REQUEST, false).unwrap();
    }));

    sub_request_handler::handle(&kernel, &request, MAIN_REQUEST, true).unwrap();
}
