//! The tests of CurlHttpClientTest.php at symfony/http-client
//! f892301df77ac25613b19fc2450139c950d1368a: the reference tests of
//! symfony/http-client-contracts' `HttpClientTestCase` and of
//! symfony/http-client's own `HttpClientTestCase` run for `CurlHttpClient`
//! (see [`crate::http_client_test_case`] and
//! [`crate::component_http_client_test_case`]), then the class's own
//! tests.
//!
//! n/a in the parity manifest: `testHttp2PushVulcain*` (HTTP/2 server
//! push is not ported) and `testCompleteTypeError` (Rust's types refuse
//! a `stream()` argument that is no response at compile time).
//!
//! The NTLM tests need libcurl's NTLM, which the workspace's
//! `.cargo/config.toml` turns on (curl-sys does not).
//!
//! `testUnixSocket` skips when the Docker socket is missing or does not
//! answer (a socket file left by a stopped Docker daemon).
//!
//! Upstream: symfony/http-client Tests/CurlHttpClientTest.php

use std::collections::HashSet;
use std::net::TcpStream;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use php_value::{Key, PhpArray, Value};
use symfony_http_client::http_client_trait::set_server_var;
use symfony_http_client::internal::curl_client_state::{
    CURL_VERSION_HTTP3, CURL_VERSION_HTTPS_PROXY, curl_version, set_curl_version,
};
use symfony_http_client::response::transport;
use symfony_http_client::{CurlHttpClient, CurlResponse, Exception, HttpClientInterface, Response};

use crate::component_http_client_test_case as own;
use crate::http_client_test_case::{
    self as case, Harness, expect_exception, options, request, set_up, text,
};
use crate::test_logger::TestLogger;

struct Curl;

/// `getHttpClient($testCase)`.
fn get_http_client(test_case: &str) -> CurlHttpClient {
    let mut extra = PhpArray::new();
    extra.insert(
        "use_persistent_connections",
        Value::Bool(test_case.contains("Persistent")),
    );
    CurlHttpClient::new(
        options([
            ("verify_peer", Value::Bool(false)),
            ("verify_host", Value::Bool(false)),
            ("extra", Value::Array(extra)),
        ]),
        6,
        0,
    )
    .unwrap()
}

impl Harness for Curl {
    type Client = CurlHttpClient;

    fn get_http_client(test_case: &str) -> CurlHttpClient {
        get_http_client(test_case)
    }

    fn destruct(response: Response) -> Result<(), Exception> {
        let response: Arc<CurlResponse> = response
            .into_any()
            .downcast()
            .unwrap_or_else(|_| panic!("a CurlResponse"));
        transport::do_destruct(&response)
    }

    fn reset(client: &CurlHttpClient) {
        client.reset();
    }

    fn client_state(client: &CurlHttpClient) -> (usize, usize) {
        let state = client.client_state();
        let multi = state.multi().lock();
        let open: HashSet<i64> = multi.open_handles.clone();
        (multi.handles_activity.len(), open.len())
    }
}

#[test]
fn testIPv6Resolve() {
    let _guard = set_up();
    case::testIPv6Resolve::<Curl>();
}

#[test]
fn testRedirects() {
    let _guard = set_up();
    case::testRedirects::<Curl>(case::redirect_headers(false));
    case::testRedirects::<Curl>(case::redirect_headers(true));
}

#[test]
fn testGetRequest() {
    let _guard = set_up();
    case::testGetRequest::<Curl>();
}

#[test]
fn testHeadRequest() {
    let _guard = set_up();
    case::testHeadRequest::<Curl>();
}

#[test]
fn testNonBufferedGetRequest() {
    let _guard = set_up();
    case::testNonBufferedGetRequest::<Curl>();
}

#[test]
fn testBufferSink() {
    let _guard = set_up();
    case::testBufferSink::<Curl>();
}

#[test]
fn testConditionalBuffering() {
    let _guard = set_up();
    case::testConditionalBuffering::<Curl>();
}

#[test]
fn testReentrantBufferCallback() {
    let _guard = set_up();
    case::testReentrantBufferCallback::<Curl>();
}

#[test]
fn testThrowingBufferCallback() {
    let _guard = set_up();
    case::testThrowingBufferCallback::<Curl>();
}

#[test]
fn testUnsupportedOption() {
    let _guard = set_up();
    case::testUnsupportedOption::<Curl>();
}

#[test]
fn testHttpVersion() {
    let _guard = set_up();
    case::testHttpVersion::<Curl>();
}

#[test]
fn testChunkedEncoding() {
    let _guard = set_up();
    case::testChunkedEncoding::<Curl>();
}

#[test]
fn testClientError() {
    let _guard = set_up();
    case::testClientError::<Curl>();
}

#[test]
fn testIgnoreErrors() {
    let _guard = set_up();
    case::testIgnoreErrors::<Curl>();
}

#[test]
fn testDnsError() {
    let _guard = set_up();
    case::testDnsError::<Curl>();
}

#[test]
fn testInlineAuth() {
    let _guard = set_up();
    case::testInlineAuth::<Curl>();
}

#[test]
fn testBadRequestBody() {
    let _guard = set_up();
    case::testBadRequestBody::<Curl>();
}

#[test]
fn test304() {
    let _guard = set_up();
    case::test304::<Curl>();
}

#[test]
fn testInvalidRedirect() {
    let _guard = set_up();
    case::testInvalidRedirect::<Curl>();
}

#[test]
fn testRelativeRedirects() {
    let _guard = set_up();
    case::testRelativeRedirects::<Curl>();
}

#[test]
fn testRedirect307() {
    let _guard = set_up();
    case::testRedirect307::<Curl>();
}

#[test]
fn testMaxRedirects() {
    let _guard = set_up();
    case::testMaxRedirects::<Curl>();
}

#[test]
fn testStream() {
    let _guard = set_up();
    case::testStream::<Curl>();
}

#[test]
fn testAddToStream() {
    let _guard = set_up();
    case::testAddToStream::<Curl>();
}

#[test]
fn testOnProgress() {
    let _guard = set_up();
    case::testOnProgress::<Curl>();
}

#[test]
fn testPostJson() {
    let _guard = set_up();
    case::testPostJson::<Curl>();
}

#[test]
fn testPostArray() {
    let _guard = set_up();
    case::testPostArray::<Curl>();
}

#[test]
fn testPostResource() {
    let _guard = set_up();
    case::testPostResource::<Curl>();
}

#[test]
fn testPostCallback() {
    let _guard = set_up();
    case::testPostCallback::<Curl>();
}

#[test]
fn testCancel() {
    let _guard = set_up();
    case::testCancel::<Curl>();
}

#[test]
fn testInfoOnCanceledResponse() {
    let _guard = set_up();
    case::testInfoOnCanceledResponse::<Curl>();
}

#[test]
fn testCancelInStream() {
    let _guard = set_up();
    case::testCancelInStream::<Curl>();
}

#[test]
fn testOnProgressCancel() {
    let _guard = set_up();
    case::testOnProgressCancel::<Curl>();
}

#[test]
fn testOnProgressError() {
    let _guard = set_up();
    case::testOnProgressError::<Curl>();
}

#[test]
fn testResolve() {
    let _guard = set_up();
    case::testResolve::<Curl>();
}

#[test]
fn testIdnResolve() {
    let _guard = set_up();
    case::testIdnResolve::<Curl>();
}

#[test]
fn testNotATimeout() {
    let _guard = set_up();
    case::testNotATimeout::<Curl>();
}

#[test]
fn testTimeoutOnAccess() {
    let _guard = set_up();
    case::testTimeoutOnAccess::<Curl>();
}

#[test]
fn testTimeoutIsNotAFatalError() {
    let _guard = set_up();
    case::testTimeoutIsNotAFatalError::<Curl>();
}

#[test]
fn testTimeoutOnStream() {
    let _guard = set_up();
    case::testTimeoutOnStream::<Curl>();
}

#[test]
fn testUncheckedTimeoutThrows() {
    let _guard = set_up();
    case::testUncheckedTimeoutThrows::<Curl>();
}

#[test]
fn testTimeoutWithActiveConcurrentStream() {
    let _guard = set_up();
    case::testTimeoutWithActiveConcurrentStream::<Curl>();
}

#[test]
fn testDestruct() {
    let _guard = set_up();
    case::testDestruct::<Curl>();
}

#[test]
fn testGetContentAfterDestruct() {
    let _guard = set_up();
    case::testGetContentAfterDestruct::<Curl>();
}

#[test]
fn testGetEncodedContentAfterDestruct() {
    let _guard = set_up();
    case::testGetEncodedContentAfterDestruct::<Curl>();
}

#[test]
fn testProxy() {
    let _guard = set_up();
    case::testProxy::<Curl>();
}

#[test]
fn testNoProxy() {
    let _guard = set_up();
    case::testNoProxy::<Curl>();
}

#[test]
fn testAutoEncodingRequest() {
    let _guard = set_up();
    case::testAutoEncodingRequest::<Curl>();
}

#[test]
fn testBaseUri() {
    let _guard = set_up();
    case::testBaseUri::<Curl>();
}

#[test]
fn testQuery() {
    let _guard = set_up();
    case::testQuery::<Curl>();
}

#[test]
fn testInformationalResponse() {
    let _guard = set_up();
    case::testInformationalResponse::<Curl>();
}

#[test]
fn testUserlandEncodingRequest() {
    let _guard = set_up();
    case::testUserlandEncodingRequest::<Curl>();
}

#[test]
fn testGzipBroken() {
    let _guard = set_up();
    case::testGzipBroken::<Curl>();
}

#[test]
fn testMaxDuration() {
    let _guard = set_up();
    case::testMaxDuration::<Curl>();
}

#[test]
fn testMaxConnectDurationInfo() {
    let _guard = set_up();
    case::testMaxConnectDurationInfo::<Curl>();
}

#[test]
fn testMaxConnectDuration() {
    let _guard = set_up();
    case::testMaxConnectDuration::<Curl>();
}

#[test]
fn testWithOptions() {
    let _guard = set_up();
    case::testWithOptions::<Curl>();
}

#[test]
fn testBindToPort() {
    let _guard = set_up();
    case::testBindToPort::<Curl>();
}

#[test]
fn testBindToPortV6() {
    let _guard = set_up();
    case::testBindToPortV6::<Curl>();
}

#[test]
fn testAcceptHeader() {
    let _guard = set_up();
    own::testAcceptHeader::<Curl>();
}

#[test]
fn testStreamYieldsAllResponses() {
    let _guard = set_up();
    own::testStreamYieldsAllResponses::<Curl>();
}

#[test]
fn testPause() {
    let _guard = set_up();
    own::testPause::<Curl>();
}

#[test]
fn testPauseReplace() {
    let _guard = set_up();
    own::testPauseReplace::<Curl>();
}

#[test]
fn testPauseDuringBody() {
    let _guard = set_up();
    own::testPauseDuringBody::<Curl>();
}

#[test]
fn testDnsFailure() {
    let _guard = set_up();
    own::testDnsFailure::<Curl>();
}

#[test]
fn testHandleIsRemovedOnException() {
    let _guard = set_up();
    own::testHandleIsRemovedOnException::<Curl>();
}

#[test]
fn testDebugInfoOnDestruct() {
    let _guard = set_up();
    own::testDebugInfoOnDestruct::<Curl>();
}

#[test]
fn testFixContentLength() {
    let _guard = set_up();
    own::testFixContentLength::<Curl>();
}

#[test]
fn testDropContentRelatedHeadersWhenFollowingRequestIsUsingGet() {
    let _guard = set_up();
    own::testDropContentRelatedHeadersWhenFollowingRequestIsUsingGet::<Curl>();
}

#[test]
fn testNegativeTimeout() {
    let _guard = set_up();
    own::testNegativeTimeout::<Curl>();
}

#[test]
fn testRedirectAfterPost() {
    let _guard = set_up();
    own::testRedirectAfterPost::<Curl>();
}

#[test]
fn testEmptyPut() {
    let _guard = set_up();
    own::testEmptyPut::<Curl>();
}

#[test]
fn testNullBody() {
    let _guard = set_up();
    own::testNullBody::<Curl>();
}

#[test]
fn testMisspelledScheme() {
    let _guard = set_up();
    own::testMisspelledScheme::<Curl>();
}

#[test]
fn testNoPrivateNetwork() {
    let _guard = set_up();
    own::testNoPrivateNetwork::<Curl>();
}

#[test]
fn testNoPrivateNetworkWithResolve() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithResolve::<Curl>();
}

#[test]
fn testNoPrivateNetworkWithResolveAndRedirect() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithResolveAndRedirect::<Curl>();
}

#[test]
fn testNoPrivateNetwork304() {
    let _guard = set_up();
    own::testNoPrivateNetwork304::<Curl>();
}

#[test]
fn testNoPrivateNetwork302() {
    let _guard = set_up();
    own::testNoPrivateNetwork302::<Curl>();
}

#[test]
fn testNoPrivateNetworkStream() {
    let _guard = set_up();
    own::testNoPrivateNetworkStream::<Curl>();
}

#[test]
fn testDoesNotThrowOnDestructIfExceptionCaughtEarlierWithGetStatusCode() {
    let _guard = set_up();
    own::testDoesNotThrowOnDestructIfExceptionCaughtEarlierWithGetStatusCode::<Curl>();
}

#[test]
fn testDoesNotThrowOnDestructIfExceptionCaughtEarlierEvenWithoutGetStatusCode() {
    let _guard = set_up();
    own::testDoesNotThrowOnDestructIfExceptionCaughtEarlierEvenWithoutGetStatusCode::<Curl>();
}

#[test]
fn testNoRedirectWithInvalidLocation() {
    let _guard = set_up();
    own::testNoRedirectWithInvalidLocation::<Curl>();
}

#[test]
fn testDefaultContentType() {
    let _guard = set_up();
    own::testDefaultContentType::<Curl>();
}

#[test]
fn testHeadRequestWithClosureBody() {
    let _guard = set_up();
    own::testHeadRequestWithClosureBody::<Curl>();
}

#[test]
fn testResponseCanBeProcessedAfterClientReset() {
    let _guard = set_up();
    own::testResponseCanBeProcessedAfterClientReset::<Curl>();
}

#[test]
fn testRedirectToADifferentSchemeDropsCredentials() {
    let _guard = set_up();
    own::testRedirectToADifferentSchemeDropsCredentials::<Curl>();
}

#[test]
fn testRedirectWithAuth() {
    let _guard = set_up();
    for (_, url, redirect_with_auth) in own::REDIRECT_WITH_AUTH_TESTS {
        own::testRedirectWithAuth::<Curl>(url, redirect_with_auth);
    }
}

#[test]
fn testRedirectWithHostHeader() {
    let _guard = set_up();
    for (_, url, redirect_with_auth, expected_host) in own::REDIRECT_WITH_HOST_HEADER_TESTS {
        own::testRedirectWithHostHeader::<Curl>(url, redirect_with_auth, expected_host);
    }
}

#[test]
fn testPostToGetRedirect() {
    let _guard = set_up();
    for status in [301, 302, 303] {
        own::testPostToGetRedirect::<Curl>(status);
    }
}

#[test]
fn testToStream() {
    let _guard = set_up();
    own::testToStream::<Curl>();
}

#[test]
fn testStreamCopyToStream() {
    let _guard = set_up();
    own::testStreamCopyToStream::<Curl>();
}

#[test]
fn testToStream404() {
    let _guard = set_up();
    own::testToStream404::<Curl>();
}

#[test]
fn testNonBlockingStream() {
    let _guard = set_up();
    own::testNonBlockingStream::<Curl>();
}

#[test]
fn testSeekAsyncStream() {
    let _guard = set_up();
    own::testSeekAsyncStream::<Curl>();
}

#[test]
fn testResponseStreamRewind() {
    let _guard = set_up();
    own::testResponseStreamRewind::<Curl>();
}

#[test]
fn testStreamWrapperStreamRewind() {
    let _guard = set_up();
    own::testStreamWrapperStreamRewind::<Curl>();
}

#[test]
fn testStreamWrapperWithClientStreamRewind() {
    let _guard = set_up();
    own::testStreamWrapperWithClientStreamRewind::<Curl>();
}

#[test]
fn testInformationalResponseStream() {
    let _guard = set_up();
    case::testInformationalResponseStream::<Curl>();
}

#[test]
fn testTimeoutOnInitialize() {
    let _guard = set_up();
    case::testTimeoutOnInitialize::<Curl>();
}

#[test]
fn testTimeoutOnDestruct() {
    let _guard = set_up();
    case::testTimeoutOnDestruct::<Curl>();
}

/// A Unix socket: no Docker socket on Windows (upstream skips it there
/// for the same reason).
#[cfg(unix)]
#[test]
fn testUnixSocket() {
    let _guard = set_up();
    if !std::path::Path::new("/var/run/docker.sock").exists() {
        eprintln!("skipped: Docker socket not found.");
        return;
    }
    if std::os::unix::net::UnixStream::connect("/run/docker.sock").is_err() {
        eprintln!("skipped: the Docker socket does not answer.");
        return;
    }
    let client = get_http_client("testUnixSocket")
        .with_options(options([
            ("base_uri", Value::from("http://docker")),
            ("bindto", Value::from("/run/docker.sock")),
        ]))
        .unwrap();
    let response = request(&client, "GET", "/info", PhpArray::new());

    assert_eq!(200, response.get_status_code().unwrap());

    let info = response.get_info(None);
    let Value::Array(info) = info else {
        panic!("an info array")
    };
    assert_eq!(
        "/run/docker.sock",
        text(info.get(&Key::from("primary_ip")).unwrap())
    );
}

/// `InvalidArgumentException` of the client.
const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException";
/// `TransportException` of the client.
const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\TransportException";

const HTTPS_PROXY_ERROR: &str = "Cannot use an \"https://\" proxy: the installed curl does not support HTTPS proxies and could connect to it in cleartext; curl 7.52 or higher is required.";

#[test]
fn testHandleIsReinitOnReset() {
    let _guard = set_up();
    let http_client = get_http_client("testHandleIsReinitOnReset");

    let client_state = http_client.client_state();
    let initial_share_id = client_state.share();
    http_client.reset();
    assert_ne!(initial_share_id, client_state.share());
}

#[test]
fn testCurlClientStateIsSharedBetweenClones() {
    let _guard = set_up();
    let client = get_http_client("testCurlClientStateIsSharedBetweenClones");
    let clone_a = client
        .with_options(options([(
            "headers",
            Value::Array(PhpArray::from_iter([(0, Value::from("Foo: bar"))])),
        )]))
        .unwrap();
    let clone_b = client
        .with_options(options([(
            "headers",
            Value::Array(PhpArray::from_iter([(0, Value::from("Foo: baz"))])),
        )]))
        .unwrap();

    let state = client.client_state();

    assert!(Arc::ptr_eq(state, clone_a.client_state()));
    assert!(Arc::ptr_eq(state, clone_b.client_state()));
}

#[test]
fn testCurlClientStateInitializesHandlesLazily() {
    let _guard = set_up();
    let client = get_http_client("testCurlClientStateInitializesHandlesLazily");

    let state = Arc::clone(client.client_state());

    assert!(!state.has_handle());
    assert!(!state.has_share());
    assert!(!state.has_persistent_share());

    request(
        &client,
        "GET",
        "http://127.0.0.1:8057/json",
        PhpArray::new(),
    )
    .get_status_code()
    .unwrap();

    assert!(state.has_handle());
    assert!(state.has_share());
    assert!(!state.has_persistent_share());
}

#[test]
fn testCurlClientPersistentStateInitializesHandlesLazily() {
    let _guard = set_up();
    let client = get_http_client("testCurlClientPersistentStateInitializesHandlesLazily");

    let state = Arc::clone(client.client_state());

    assert!(!state.has_handle());
    assert!(!state.has_share());
    assert!(!state.has_persistent_share());

    request(
        &client,
        "GET",
        "http://127.0.0.1:8057/json",
        PhpArray::new(),
    )
    .get_status_code()
    .unwrap();

    assert!(state.has_handle());

    // The branch of PHP before 8.5, as the port's PHP is 8.4.
    assert!(state.has_share());
    assert!(state.has_persistent_share());
    assert_eq!(state.share(), state.persistent_share());
}

#[test]
fn testProcessAfterReset() {
    let _guard = set_up();
    let client = get_http_client("testProcessAfterReset");

    let response = request(
        &client,
        "GET",
        "http://127.0.0.1:8057/json",
        PhpArray::new(),
    );

    client.reset();

    let headers = response.get_headers(true).unwrap();
    let Some(Value::Array(content_type)) = headers.get(&Key::from("content-type")) else {
        panic!("a content-type header")
    };
    assert_eq!(
        vec!["application/json".to_owned()],
        content_type.values().map(text).collect::<Vec<_>>()
    );
}

/// `['extra' => ['curl' => [$option => $value]]]`.
fn extra_curl(option: i64, value: Value) -> PhpArray {
    let mut curl = PhpArray::new();
    curl.insert(option, value);
    let mut extra = PhpArray::new();
    extra.insert("curl", Value::Array(curl));
    options([("extra", Value::Array(extra))])
}

/// `\CURLOPT_REFERER`, `\CURLOPT_HTTPGET`, `\CURLOPT_PRIVATE` and
/// `\CURLOPT_CONNECTTIMEOUT_MS` (values of PHP 8.4).
const CURLOPT_REFERER: i64 = 10016;
const CURLOPT_HTTPGET: i64 = 80;
const CURLOPT_PRIVATE: i64 = 10103;
const CURLOPT_CONNECTTIMEOUT_MS: i64 = 156;

#[track_caller]
fn assert_invalid_argument(result: Result<Response, Exception>, message: &str) {
    let e = expect_exception(result, INVALID_ARGUMENT);
    assert_eq!(message.as_bytes(), e.message().as_bytes());
}

#[test]
fn testOverridingRefererUsingCurlOptions() {
    let _guard = set_up();
    let http_client = get_http_client("testOverridingRefererUsingCurlOptions");

    assert_invalid_argument(
        http_client.request(
            "GET",
            b"http://localhost:8057/",
            extra_curl(CURLOPT_REFERER, Value::from("Banana")),
        ),
        "Cannot set \"CURLOPT_REFERER\" with \"extra.curl\", use option \"headers\" instead.",
    );
}

#[test]
fn testOverridingHttpMethodUsingCurlOptions() {
    let _guard = set_up();
    let http_client = get_http_client("testOverridingHttpMethodUsingCurlOptions");

    assert_invalid_argument(
        http_client.request(
            "POST",
            b"http://localhost:8057/",
            extra_curl(CURLOPT_HTTPGET, Value::Bool(true)),
        ),
        "The HTTP method cannot be overridden using \"extra.curl\".",
    );
}

#[test]
fn testOverridingInternalAttributesUsingCurlOptions() {
    let _guard = set_up();
    let http_client = get_http_client("testOverridingInternalAttributesUsingCurlOptions");

    assert_invalid_argument(
        http_client.request(
            "POST",
            b"http://localhost:8057/",
            extra_curl(CURLOPT_PRIVATE, Value::from("overridden private")),
        ),
        "Cannot set \"CURLOPT_PRIVATE\" with \"extra.curl\".",
    );
}

#[test]
fn testOverridingMaxConnectDurationUsingCurlOptions() {
    let _guard = set_up();
    let http_client = get_http_client("testOverridingMaxConnectDurationUsingCurlOptions");

    assert_invalid_argument(
        http_client.request(
            "GET",
            b"http://localhost:8057/",
            extra_curl(CURLOPT_CONNECTTIMEOUT_MS, Value::Int(5000)),
        ),
        "Cannot set \"CURLOPT_CONNECTTIMEOUT_MS\" with \"extra.curl\", use option \"max_connect_duration\" instead.",
    );
}

const PROXY_VARS: [&str; 8] = [
    "http_proxy",
    "HTTP_PROXY",
    "https_proxy",
    "HTTPS_PROXY",
    "all_proxy",
    "ALL_PROXY",
    "no_proxy",
    "NO_PROXY",
];

/// `withProxyEnvironment($server, [], $httpsProxySupport, $test)`: runs
/// `test` with a controlled `$_SERVER` and a curl that pretends to
/// support HTTPS proxies or not. The process environment part is in
/// [`testProxyFromProcessEnvIsNotUsed`].
fn with_proxy_environment(server: &[(&str, &str)], https_proxy_support: bool, test: impl FnOnce()) {
    /// Restores what [`with_proxy_environment`] changes (PHP's `finally`).
    struct Restore(symfony_http_client::internal::curl_client_state::CurlVersion);

    impl Drop for Restore {
        fn drop(&mut self) {
            set_curl_version(self.0);
            for name in PROXY_VARS {
                set_server_var(name, None);
            }
        }
    }

    // set_up() leaves the proxy variables unset, so nothing is backed up.
    for name in PROXY_VARS {
        set_server_var(name, None);
    }
    for (name, value) in server {
        set_server_var(name, Some(value));
    }
    let mut version = curl_version();
    let restore = Restore(version);
    version.features = if https_proxy_support {
        version.features | CURL_VERSION_HTTPS_PROXY
    } else {
        version.features & !CURL_VERSION_HTTPS_PROXY
    };
    set_curl_version(version);

    test();
    drop(restore);
}

#[track_caller]
fn assert_https_proxy_error<T: std::fmt::Debug>(result: Result<T, Exception>) {
    let e = expect_exception(result, TRANSPORT_EXCEPTION);
    assert_eq!(HTTPS_PROXY_ERROR.as_bytes(), e.message().as_bytes());
}

#[test]
fn testHttpsProxyIsRejectedWhenCurlLacksSupport() {
    let _guard = set_up();
    let client = get_http_client("testHttpsProxyIsRejectedWhenCurlLacksSupport");

    with_proxy_environment(&[], false, || {
        assert_https_proxy_error(client.request(
            "GET",
            b"http://127.0.0.1:8057/",
            options([("proxy", Value::from("https://127.0.0.1:8057"))]),
        ));
    });
}

#[test]
fn testHttpsProxyFromServerVarsIsRejectedWhenCurlLacksSupport() {
    let _guard = set_up();
    let client = get_http_client("testHttpsProxyFromServerVarsIsRejectedWhenCurlLacksSupport");

    with_proxy_environment(&[("https_proxy", "https://127.0.0.1:8057")], false, || {
        assert_https_proxy_error(client.request(
            "GET",
            b"https://127.0.0.1:8057/",
            PhpArray::new(),
        ));
    });
}

/// The child process of [`testProxyFromProcessEnvIsNotUsed`]: it runs
/// with `http_proxy` set in its environment (PHP's `putenv()`), which
/// edition 2024 Rust cannot change in a running process without
/// `unsafe`.
#[test]
#[ignore = "run by testProxyFromProcessEnvIsNotUsed"]
fn proxy_from_process_env_child() {
    assert_eq!(
        Ok("http://127.0.0.1:9"),
        std::env::var("http_proxy").as_deref()
    );
    let client = get_http_client("testProxyFromProcessEnvIsNotUsed");

    with_proxy_environment(&[], true, || {
        let response = request(&client, "GET", "http://127.0.0.1:8057/", PhpArray::new());

        assert_eq!(200, response.get_status_code().unwrap());
    });
}

#[test]
fn testProxyFromProcessEnvIsNotUsed() {
    // The server on port 8057 of this process answers the child.
    let _guard = set_up();

    // Only curl reads the process environment, and it must not do so behind our back
    let mut child = Command::new(std::env::current_exe().unwrap());
    child.args([
        "--exact",
        "curl_http_client_test::proxy_from_process_env_child",
        "--ignored",
        "--nocapture",
    ]);
    // removed first: Windows reads HTTP_PROXY and http_proxy as one name
    for name in PROXY_VARS {
        child.env_remove(name);
    }
    child.env("http_proxy", "http://127.0.0.1:9");
    let output = child.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn testHttpsProxyIsRejectedOnRedirectWhenCurlLacksSupport() {
    let _guard = set_up();
    let client = get_http_client("testHttpsProxyIsRejectedOnRedirectWhenCurlLacksSupport");

    with_proxy_environment(&[("https_proxy", "https://127.0.0.1:8057")], false, || {
        let response = request(
            &client,
            "GET",
            "http://127.0.0.1:8057/302?location=https://127.0.0.1:8057/",
            PhpArray::new(),
        );

        assert_https_proxy_error(response.get_status_code());
    });
}

#[test]
fn testHttpsProxyIsNotRejectedWhenNoProxyMatches() {
    let _guard = set_up();
    let client = get_http_client("testHttpsProxyIsNotRejectedWhenNoProxyMatches");

    with_proxy_environment(&[], false, || {
        let response = request(
            &client,
            "GET",
            "http://127.0.0.1:8057/",
            options([
                ("proxy", Value::from("https://127.0.0.1:8057")),
                ("no_proxy", Value::from("127.0.0.1")),
            ]),
        );

        assert_eq!(200, response.get_status_code().unwrap());
    });
}

#[test]
fn testHttpsProxyIsNotRejectedWhenCurlSupportsIt() {
    let _guard = set_up();
    let client = get_http_client("testHttpsProxyIsNotRejectedWhenCurlSupportsIt");

    with_proxy_environment(&[], true, || {
        let response = request(
            &client,
            "GET",
            "http://127.0.0.1:8057/",
            options([("proxy", Value::from("https://127.0.0.1:8057"))]),
        );
        response.cancel();
    });
}

/// The cases of `testHttp3IsRequestedWhenItCanBeUsed`: `http_version`,
/// url, a proxy option and whether HTTP/3 is asked for.
const HTTP3_CASES: [(Option<&str>, &str, Option<&str>, bool); 8] = [
    (None, "https://127.0.0.1:8057/", None, false),
    (Some("3.0"), "https://127.0.0.1:8057/", None, true),
    (None, "http://127.0.0.1:8057/", None, false),
    (Some("3.0"), "http://127.0.0.1:8057/", None, false),
    (Some("2.0"), "https://127.0.0.1:8057/", None, false),
    (Some("1.1"), "https://127.0.0.1:8057/", None, false),
    (
        None,
        "https://127.0.0.1:8057/",
        Some("http://127.0.0.1:8057"),
        false,
    ),
    (
        Some("3.0"),
        "https://127.0.0.1:8057/",
        Some("http://127.0.0.1:8057"),
        false,
    ),
];

#[test]
fn testHttp3IsRequestedWhenItCanBeUsed() {
    let _guard = set_up();
    // The test needs curl 7.88 or higher without HTTP/3 support: the
    // bundled libcurl is such a curl.
    assert_eq!(0, CURL_VERSION_HTTP3 & curl_version().features);

    for (http_version, url, proxy, http3) in HTTP3_CASES {
        let client = get_http_client("testHttp3IsRequestedWhenItCanBeUsed");

        with_proxy_environment(&[], true, || {
            // The installed curl rejects HTTP/3, so requesting it fails before any connection is made
            let mut version = curl_version();
            version.features |= CURL_VERSION_HTTP3;
            set_curl_version(version);

            let mut options = options([(
                "http_version",
                http_version.map_or(Value::Null, Value::from),
            )]);
            if let Some(proxy) = proxy {
                options.insert("proxy", Value::from(proxy));
            }
            let result = client.request("GET", url.as_bytes(), options);

            if http3 {
                let e = expect_exception(result, TRANSPORT_EXCEPTION);
                assert_eq!(
                    b"Curl option \"CURLOPT_HTTP_VERSION\" is not supported.".as_slice(),
                    e.message().as_bytes()
                );
            } else {
                result.unwrap().cancel();
            }
        });
    }
}

#[test]
fn testKeepAuthorizationHeaderOnRedirectToSameHostWithConfiguredHostToIpAddressMapping() {
    let _guard = set_up();
    let http_client = get_http_client(
        "testKeepAuthorizationHeaderOnRedirectToSameHostWithConfiguredHostToIpAddressMapping",
    );
    let mut headers = PhpArray::new();
    headers.insert("Authorization", Value::from("Basic Zm9vOmJhcg=="));
    let mut resolve = PhpArray::new();
    resolve.insert("symfony.com", Value::from("10.10.10.10"));
    let response = request(
        &http_client,
        "POST",
        "http://127.0.0.1:8057/301",
        options([
            ("headers", Value::Array(headers)),
            ("resolve", Value::Array(resolve)),
        ]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    let body = response.to_array(true).unwrap();
    assert_eq!(
        "/302",
        body.get(&Key::from("REQUEST_URI"))
            .map_or_else(String::new, text)
    );
}

#[test]
fn testNtlmRequiresFreshConnectionStateIsEmptyByDefault() {
    let _guard = set_up();
    let client = get_http_client("testNtlmRequiresFreshConnectionStateIsEmptyByDefault");

    let state = client.client_state();

    assert_eq!(
        Vec::<String>::new(),
        state.lock().ntlm_requires_fresh_connection
    );
}

#[test]
fn testNtlmStateNotMutatedByNonNtlmRequest() {
    // A plain (non-NTLM) request must not touch the NTLM origin map. This guards against
    // a regression where the detection logic fires on every CURLMSG_DONE event (e.g. an
    // inverted condition guard) — which would silently mark every origin as needing a
    // fresh NTLM connection.
    let _guard = set_up();
    let client = get_http_client("testNtlmStateNotMutatedByNonNtlmRequest");
    request(
        &client,
        "GET",
        "http://127.0.0.1:8057/json",
        PhpArray::new(),
    )
    .get_content(true)
    .unwrap();

    let state = client.client_state();

    assert_eq!(
        Vec::<String>::new(),
        state.lock().ntlm_requires_fresh_connection
    );
}

#[test]
fn testNoNtlmLogMessagesForNonNtlmRequest() {
    // The observable signal for "we discarded a connection" is a specific log line.
    // A plain request must not produce that line — protects against bugs that cause
    // the retry/discovery path to fire unconditionally.
    let _guard = set_up();
    let mut client = get_http_client("testNoNtlmLogMessagesForNonNtlmRequest");
    let logger = Arc::new(TestLogger::default());
    client.set_logger(Arc::clone(&logger) as _);

    request(
        &client,
        "GET",
        "http://127.0.0.1:8057/json",
        PhpArray::new(),
    )
    .get_content(true)
    .unwrap();

    let logs = logger.logs.lock().unwrap();
    let ntlm_logs: Vec<_> = logs.iter().filter(|m| m.contains("NTLM")).collect();
    assert!(ntlm_logs.is_empty(), "{ntlm_logs:?}");
}

/// `$state->ntlmRequiresFreshConnection[$origin] = true`.
fn mark_ntlm_origin(client: &CurlHttpClient, origin: &str) {
    let mut fields = client.client_state().lock();
    if !fields
        .ntlm_requires_fresh_connection
        .iter()
        .any(|o| o == origin)
    {
        fields
            .ntlm_requires_fresh_connection
            .push(origin.to_owned());
    }
}

/// `'http://127.0.0.1:8057/custom?'.http_build_query([...])` of the
/// NTLM tests: a 401 with an NTLM challenge.
const NTLM_401_URL: &str = "http://127.0.0.1:8057/custom?status=401&headers%5B0%5D=WWW-Authenticate%3A+NTLM+TlRMTVNTUAACAAAAAwADADgAAAAGgokCB7m5ksVjjAsAAAAAAAAAAHYAdgA7AAAACgB8TwAAAA9QUkQ%3D&headers%5B1%5D=Content-Length%3A+0";

#[test]
fn testNtlmFreshConnectionForcedWhenOriginKnown() {
    let _guard = set_up();
    let client = get_http_client("testNtlmFreshConnectionForcedWhenOriginKnown");

    request(&client, "GET", "http://127.0.0.1:8057/", PhpArray::new())
        .get_content(true)
        .unwrap();

    mark_ntlm_origin(&client, "http://127.0.0.1:8057");

    let response = request(
        &client,
        "GET",
        "http://127.0.0.1:8057/",
        options([("auth_ntlm", Value::from("user:pass"))]),
    );
    response.get_status_code().unwrap();

    assert!(!text(&response.get_info(Some("debug"))).contains("Re-using existing connection"));
}

#[test]
fn testNtlmStateNotMutatedByFreshConnectionNtlm401() {
    // A 401 + NTLM challenge that arrives on a fresh connection (NUM_CONNECTS != 0) is
    // the legitimate first leg of libcurl's in-request handshake — not the cross-request
    // de-auth case. Detection must NOT fire, and the origin must NOT be marked.
    let _guard = set_up();
    let client = get_http_client("testNtlmStateNotMutatedByFreshConnectionNtlm401");
    request(
        &client,
        "GET",
        NTLM_401_URL,
        options([("auth_ntlm", Value::from("user:pass"))]),
    )
    .get_status_code()
    .unwrap();

    let state = client.client_state();

    assert_eq!(
        Vec::<String>::new(),
        state.lock().ntlm_requires_fresh_connection
    );
}

#[test]
fn testNtlmLoopGuardDoesNotRetryWhenOriginAlreadyKnown() {
    let _guard = set_up();
    let client = get_http_client("testNtlmLoopGuardDoesNotRetryWhenOriginAlreadyKnown");
    mark_ntlm_origin(&client, "http://127.0.0.1:8057");

    let response = request(
        &client,
        "GET",
        NTLM_401_URL,
        options([("auth_ntlm", Value::from("user:pass"))]),
    );

    assert_eq!(401, response.get_status_code().unwrap());
}

#[test]
fn testMaxConnections() {
    let _guard = set_up();
    let ports = [80, 8681, 8682, 8683, 8684];
    for port in ports {
        let address = format!("localhost:{port}");
        let open = std::net::ToSocketAddrs::to_socket_addrs(address.as_str())
            .ok()
            .and_then(|mut a| a.next())
            .is_some_and(|a| TcpStream::connect_timeout(&a, Duration::from_secs(2)).is_ok());
        if !open {
            eprintln!("skipped: FrankenPHP is not running");
            return;
        }
    }

    let http_client = get_http_client("testMaxConnections");

    let expected_results = [
        [false, false, false, false, false],
        [true, true, true, true, true],
        [true, true, true, true, true],
    ];

    for expected_result in expected_results {
        for (i, port) in ports.into_iter().enumerate() {
            let response = request(
                &http_client,
                "GET",
                &format!("http://localhost:{port}/http-client"),
                PhpArray::new(),
            );
            response.get_content(true).unwrap();

            assert_eq!(
                expected_result[i],
                text(&response.get_info(Some("debug"))).contains("Re-using existing connection")
            );
        }
    }
}
