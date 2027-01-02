//! The tests of NativeHttpClientTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f: the reference tests of
//! symfony/http-client-contracts' `HttpClientTestCase` run for
//! `NativeHttpClient` (see [`crate::http_client_test_case`]), and the
//! class's own `testIPv6Resolve`, which mocks the DNS.
//!
//! Upstream skips `testInformationalResponseStream`,
//! `testTimeoutOnInitialize`, `testTimeoutOnDestruct`,
//! `testHttp2PushVulcain*`, `testHttp2WithPriorKnowledge`,
//! `testBackpressurePreservesAManualPause` and `testUnixSocket` for this
//! client (n/a in the parity manifest). The tests of symfony/http-client's own
//! `HttpClientTestCase` run too (see
//! [`crate::component_http_client_test_case`]).
//!
//! Upstream: symfony/http-client Tests/NativeHttpClientTest.php

use std::collections::{HashMap, HashSet};
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::stream::{CustomStream, Resource};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_http_client::internal::client_state::Multi;
use php2rs_rustfony_http_client::native_http_client::with_mocked_hosts;
use php2rs_rustfony_http_client::response::transport;
use php2rs_rustfony_http_client::{
    Exception, HttpClientInterface, NativeHttpClient, NativeResponse, Response,
};
use rstest::rstest;
use symfony_http_client_contracts::test::test_http_server::TestHttpServer;

use crate::http_client_test_case::{self as case, Harness, expect_exception, set_up};
use crate::php::at;
use crate::respond_and_close::respond_and_close;
use crate::test_logger::TestLogger;
use crate::{component_http_client_test_case as own, test_proxy_server};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\TransportException";

struct Native;

impl Harness for Native {
    type Client = NativeHttpClient;

    fn get_http_client(_test_case: &str) -> NativeHttpClient {
        NativeHttpClient::default_client()
    }

    fn destruct(response: Response) -> Result<(), Exception> {
        let response: Arc<NativeResponse> = response
            .into_any()
            .downcast()
            .unwrap_or_else(|_| panic!("a NativeResponse"));
        transport::do_destruct(&response)
    }

    fn reset(client: &NativeHttpClient) {
        client.reset();
    }

    fn client_state(client: &NativeHttpClient) -> (usize, usize) {
        let state = client.client_state();
        let multi = state.multi.lock();
        let mut open: HashSet<i64> = multi.open_handles.clone();
        open.extend(state.lock().open_handles.iter().map(|(id, _)| *id));
        (multi.handles_activity.len(), open.len())
    }
}

impl own::Transport for Native {
    fn with_one_connection() -> NativeHttpClient {
        NativeHttpClient::new(PhpArray::new(), 1).unwrap()
    }

    fn multi(client: &NativeHttpClient) -> Multi {
        client.client_state().multi.clone()
    }

    fn has_paused_handles(_client: &NativeHttpClient) -> Option<bool> {
        None
    }
}

#[test]
fn testBackpressureDuringInterleavedRequests() {
    let _guard = set_up();
    for (path, cancel) in [("/body", false), ("/chunked", false), ("/body", true)] {
        backpressure_during_interleaved_requests(path, cancel);
    }
}

fn backpressure_during_interleaved_requests(path: &str, cancel: bool) {
    let client = <Native as own::Transport>::with_one_connection();
    let multi = <Native as own::Transport>::multi(&client);
    let _server = own::BackpressureServer::start(8067);
    let _driver_server = own::BackpressureServer::start(8068);

    let unbuffered = php_array!["buffer" => false];
    let url = format!("http://127.0.0.1:8067{path}");
    let response = case::request(&client, "GET", &url, unbuffered.clone());
    assert_eq!(200, response.get_status_code().unwrap());
    thread::sleep(Duration::from_millis(100));

    let mut actual = Vec::new();

    for _ in 0..200 {
        let driver = case::request(&client, "GET", "http://localhost:8068/", unbuffered.clone());
        let mut received = false;

        for item in client.stream(vec![Arc::clone(&response), Arc::clone(&driver)], None) {
            let (current, chunk) = item.unwrap();
            assert!(case::same(&response, &current));
            let data = chunk.get_content().unwrap();
            if data.as_bytes().is_empty() {
                continue;
            }

            actual.extend(data.as_bytes());
            received = true;
            break;
        }

        driver.cancel();
        assert!(received);
        own::assert_pending_data_is_bounded(&multi);
        thread::sleep(Duration::from_millis(1));
    }

    if cancel {
        response.cancel();

        assert_eq!((0, 0), Native::client_state(&client));
        let next = case::request(&client, "GET", "http://localhost:8057/", PhpArray::new());
        assert_eq!(200, next.get_status_code().unwrap());

        return;
    }

    let next = case::request(
        &client,
        "GET",
        "http://127.0.0.1:8067/",
        php_array!["timeout" => 2],
    );
    assert_eq!("Success", next.get_content(true).unwrap().to_string());

    let mut stream = Arc::clone(&response)
        .to_stream(false)
        .expect("the response is streamable")
        .unwrap();
    actual.extend(stream.stream_get_contents().unwrap().as_bytes());
    own::assert_backpressure_body(&actual);
}

#[test]
fn testIPv6Resolve() {
    let _guard = set_up();
    if !case::ipv6_loopback() {
        return;
    }
    TestHttpServer::start(-8087).unwrap();

    with_mocked_hosts(HashMap::from([(
        "symfony.com".to_owned(),
        vec!["::1".parse().unwrap()],
    )]));

    let client = NativeHttpClient::default_client();
    let response = php2rs_rustfony_http_client::HttpClientInterface::request(
        &client,
        "GET",
        b"http://symfony.com:8087/",
        PhpArray::new(),
    )
    .unwrap();

    let status = response.get_status_code();

    with_mocked_hosts(HashMap::new());
    assert_eq!(200, status.unwrap());
}

#[test]
fn testRedirects() {
    let _guard = set_up();
    case::testRedirects::<Native>(case::redirect_headers(false));
    case::testRedirects::<Native>(case::redirect_headers(true));
}

#[test]
fn testGetRequest() {
    let _guard = set_up();
    case::testGetRequest::<Native>();
}

#[test]
fn testHeadRequest() {
    let _guard = set_up();
    case::testHeadRequest::<Native>();
}

#[test]
fn testNonBufferedGetRequest() {
    let _guard = set_up();
    case::testNonBufferedGetRequest::<Native>();
}

#[test]
fn testBufferSink() {
    let _guard = set_up();
    case::testBufferSink::<Native>();
}

#[test]
fn testConditionalBuffering() {
    let _guard = set_up();
    case::testConditionalBuffering::<Native>();
}

#[test]
fn testReentrantBufferCallback() {
    let _guard = set_up();
    case::testReentrantBufferCallback::<Native>();
}

#[test]
fn testThrowingBufferCallback() {
    let _guard = set_up();
    case::testThrowingBufferCallback::<Native>();
}

#[test]
fn testUnsupportedOption() {
    let _guard = set_up();
    case::testUnsupportedOption::<Native>();
}

#[test]
fn testHttpVersion() {
    let _guard = set_up();
    case::testHttpVersion::<Native>();
}

#[test]
fn testChunkedEncoding() {
    let _guard = set_up();
    case::testChunkedEncoding::<Native>();
}

#[test]
fn testClientError() {
    let _guard = set_up();
    case::testClientError::<Native>();
}

#[test]
fn testIgnoreErrors() {
    let _guard = set_up();
    case::testIgnoreErrors::<Native>();
}

#[test]
fn testDnsError() {
    let _guard = set_up();
    case::testDnsError::<Native>();
}

#[test]
fn testInlineAuth() {
    let _guard = set_up();
    case::testInlineAuth::<Native>();
}

#[test]
fn testBadRequestBody() {
    let _guard = set_up();
    case::testBadRequestBody::<Native>();
}

#[test]
fn test304() {
    let _guard = set_up();
    case::test304::<Native>();
}

#[test]
fn testInvalidRedirect() {
    let _guard = set_up();
    case::testInvalidRedirect::<Native>();
}

#[test]
fn testRelativeRedirects() {
    let _guard = set_up();
    case::testRelativeRedirects::<Native>();
}

#[test]
fn testRedirect307() {
    let _guard = set_up();
    case::testRedirect307::<Native>();
}

#[test]
fn testMaxRedirects() {
    let _guard = set_up();
    case::testMaxRedirects::<Native>();
}

#[test]
fn testStream() {
    let _guard = set_up();
    case::testStream::<Native>();
}

#[test]
fn testAddToStream() {
    let _guard = set_up();
    case::testAddToStream::<Native>();
}

#[test]
fn testOnProgress() {
    let _guard = set_up();
    case::testOnProgress::<Native>();
}

#[test]
fn testPostJson() {
    let _guard = set_up();
    case::testPostJson::<Native>();
}

#[test]
fn testPostArray() {
    let _guard = set_up();
    case::testPostArray::<Native>();
}

#[test]
fn testPostResource() {
    let _guard = set_up();
    case::testPostResource::<Native>();
}

#[test]
fn testPostCallback() {
    let _guard = set_up();
    case::testPostCallback::<Native>();
}

#[test]
fn testCancel() {
    let _guard = set_up();
    case::testCancel::<Native>();
}

#[test]
fn testInfoOnCanceledResponse() {
    let _guard = set_up();
    case::testInfoOnCanceledResponse::<Native>();
}

#[test]
fn testCancelInStream() {
    let _guard = set_up();
    case::testCancelInStream::<Native>();
}

#[test]
fn testOnProgressCancel() {
    let _guard = set_up();
    case::testOnProgressCancel::<Native>();
}

#[test]
fn testOnProgressError() {
    let _guard = set_up();
    case::testOnProgressError::<Native>();
}

#[test]
fn testResolve() {
    let _guard = set_up();
    case::testResolve::<Native>();
}

#[test]
fn testIdnResolve() {
    let _guard = set_up();
    case::testIdnResolve::<Native>();
}

#[test]
fn testNotATimeout() {
    let _guard = set_up();
    case::testNotATimeout::<Native>();
}

#[test]
fn testTimeoutOnAccess() {
    let _guard = set_up();
    case::testTimeoutOnAccess::<Native>();
}

#[test]
fn testTimeoutIsNotAFatalError() {
    let _guard = set_up();
    case::testTimeoutIsNotAFatalError::<Native>();
}

#[test]
fn testTimeoutOnStream() {
    let _guard = set_up();
    case::testTimeoutOnStream::<Native>();
}

#[test]
fn testUncheckedTimeoutThrows() {
    let _guard = set_up();
    case::testUncheckedTimeoutThrows::<Native>();
}

#[test]
fn testTimeoutWithActiveConcurrentStream() {
    let _guard = set_up();
    case::testTimeoutWithActiveConcurrentStream::<Native>();
}

#[test]
fn testDestruct() {
    let _guard = set_up();
    case::testDestruct::<Native>();
}

#[test]
fn testGetContentAfterDestruct() {
    let _guard = set_up();
    case::testGetContentAfterDestruct::<Native>();
}

#[test]
fn testGetEncodedContentAfterDestruct() {
    let _guard = set_up();
    case::testGetEncodedContentAfterDestruct::<Native>();
}

#[test]
fn testProxy() {
    let _guard = set_up();
    case::testProxy::<Native>();
}

#[test]
fn testNoProxy() {
    let _guard = set_up();
    case::testNoProxy::<Native>();
}

#[test]
fn testAutoEncodingRequest() {
    let _guard = set_up();
    case::testAutoEncodingRequest::<Native>();
}

#[test]
fn testBaseUri() {
    let _guard = set_up();
    case::testBaseUri::<Native>();
}

#[test]
fn testQuery() {
    let _guard = set_up();
    case::testQuery::<Native>();
}

#[test]
fn testInformationalResponse() {
    let _guard = set_up();
    case::testInformationalResponse::<Native>();
}

#[test]
fn testUserlandEncodingRequest() {
    let _guard = set_up();
    case::testUserlandEncodingRequest::<Native>();
}

#[test]
fn testGzipBroken() {
    let _guard = set_up();
    case::testGzipBroken::<Native>();
}

#[test]
fn testMaxDuration() {
    let _guard = set_up();
    case::testMaxDuration::<Native>();
}

#[test]
fn testMaxConnectDurationInfo() {
    let _guard = set_up();
    case::testMaxConnectDurationInfo::<Native>();
}

#[test]
fn testMaxConnectDuration() {
    let _guard = set_up();
    case::testMaxConnectDuration::<Native>();
}

#[test]
fn testWithOptions() {
    let _guard = set_up();
    case::testWithOptions::<Native>();
}

#[test]
fn testBindToPort() {
    let _guard = set_up();
    case::testBindToPort::<Native>();
}

#[test]
fn testBindToPortV6() {
    let _guard = set_up();
    case::testBindToPortV6::<Native>();
}

#[test]
fn testAcceptHeader() {
    let _guard = set_up();
    own::testAcceptHeader::<Native>();
}

#[test]
fn testStreamYieldsAllResponses() {
    let _guard = set_up();
    own::testStreamYieldsAllResponses::<Native>();
}

#[test]
fn testPause() {
    let _guard = set_up();
    own::testPause::<Native>();
}

#[test]
fn testPauseReplace() {
    let _guard = set_up();
    own::testPauseReplace::<Native>();
}

#[test]
fn testPauseDuringBody() {
    let _guard = set_up();
    own::testPauseDuringBody::<Native>();
}

#[test]
fn testDnsFailure() {
    let _guard = set_up();
    own::testDnsFailure::<Native>();
}

#[test]
fn testHandleIsRemovedOnException() {
    let _guard = set_up();
    own::testHandleIsRemovedOnException::<Native>();
}

#[test]
fn testDebugInfoOnDestruct() {
    let _guard = set_up();
    own::testDebugInfoOnDestruct::<Native>();
}

#[test]
fn testFixContentLength() {
    let _guard = set_up();
    own::testFixContentLength::<Native>();
}

#[test]
fn testDropContentRelatedHeadersWhenFollowingRequestIsUsingGet() {
    let _guard = set_up();
    own::testDropContentRelatedHeadersWhenFollowingRequestIsUsingGet::<Native>();
}

#[test]
fn testNegativeTimeout() {
    let _guard = set_up();
    own::testNegativeTimeout::<Native>();
}

#[test]
fn testRedirectAfterPost() {
    let _guard = set_up();
    own::testRedirectAfterPost::<Native>();
}

#[test]
fn testEmptyPut() {
    let _guard = set_up();
    own::testEmptyPut::<Native>();
}

#[test]
fn testNullBody() {
    let _guard = set_up();
    own::testNullBody::<Native>();
}

#[test]
fn testMisspelledScheme() {
    let _guard = set_up();
    own::testMisspelledScheme::<Native>();
}

#[test]
fn testNoPrivateNetwork() {
    let _guard = set_up();
    own::testNoPrivateNetwork::<Native>();
}

#[test]
fn testNoPrivateNetworkWithResolve() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithResolve::<Native>();
}

#[test]
fn testNoPrivateNetworkWithResolveAndRedirect() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithResolveAndRedirect::<Native>();
}

#[test]
fn testNoPrivateNetwork304() {
    let _guard = set_up();
    own::testNoPrivateNetwork304::<Native>();
}

#[test]
fn testNoPrivateNetwork302() {
    let _guard = set_up();
    own::testNoPrivateNetwork302::<Native>();
}

#[test]
fn testNoPrivateNetworkStream() {
    let _guard = set_up();
    own::testNoPrivateNetworkStream::<Native>();
}

#[test]
fn testDoesNotThrowOnDestructIfExceptionCaughtEarlierWithGetStatusCode() {
    let _guard = set_up();
    own::testDoesNotThrowOnDestructIfExceptionCaughtEarlierWithGetStatusCode::<Native>();
}

#[test]
fn testDoesNotThrowOnDestructIfExceptionCaughtEarlierEvenWithoutGetStatusCode() {
    let _guard = set_up();
    own::testDoesNotThrowOnDestructIfExceptionCaughtEarlierEvenWithoutGetStatusCode::<Native>();
}

#[test]
fn testNoRedirectWithInvalidLocation() {
    let _guard = set_up();
    own::testNoRedirectWithInvalidLocation::<Native>();
}

#[test]
fn testDefaultContentType() {
    let _guard = set_up();
    own::testDefaultContentType::<Native>();
}

#[test]
fn testHeadRequestWithClosureBody() {
    let _guard = set_up();
    own::testHeadRequestWithClosureBody::<Native>();
}

#[test]
fn testResponseCanBeProcessedAfterClientReset() {
    let _guard = set_up();
    own::testResponseCanBeProcessedAfterClientReset::<Native>();
}

#[test]
fn testQueryPairs() {
    let _guard = set_up();
    own::testQueryPairs::<Native>();
}

#[test]
fn testTrailersAreExposedOnceTheResponseIsComplete() {
    let _guard = set_up();
    own::testTrailersAreExposedOnceTheResponseIsComplete::<Native>();
}

#[test]
fn testTrailersAreEmptyWhenTheServerSentNone() {
    let _guard = set_up();
    own::testTrailersAreEmptyWhenTheServerSentNone::<Native>();
}

#[test]
fn testTrailersAreEmptyWhenNoContentIsExpected() {
    let _guard = set_up();
    own::testTrailersAreEmptyWhenNoContentIsExpected::<Native>();
}

#[test]
fn testTrailersOfAnErrorResponse() {
    let _guard = set_up();
    own::testTrailersOfAnErrorResponse::<Native>();
}

#[test]
fn testTrailersOfARedirectAreNotKept() {
    let _guard = set_up();
    own::testTrailersOfARedirectAreNotKept::<Native>();
}

#[test]
fn testRedirectFromHttpsToHttpIsNotFollowed() {
    let _guard = set_up();
    own::testRedirectFromHttpsToHttpIsNotFollowed::<Native>();
}

#[test]
fn testWithOptionsKeepsTheQueryPairsOfPreviousCalls() {
    let _guard = set_up();
    own::testWithOptionsKeepsTheQueryPairsOfPreviousCalls::<Native>();
}

#[test]
fn testTrailersAreNullBeforeTheResponseCompletes() {
    let _guard = set_up();
    own::testTrailersAreNullBeforeTheResponseCompletes::<Native>();
}

#[test]
fn testTrailersOfAnIncompleteTransferAreNull() {
    let _guard = set_up();
    own::testTrailersOfAnIncompleteTransferAreNull::<Native>();
}

#[test]
fn testBackpressureLimitsUnreadResponseData() {
    let _guard = set_up();
    own::testBackpressureLimitsUnreadResponseData::<Native>();
}

#[test]
fn testBackpressureLimitsUnreadChunkedResponseData() {
    let _guard = set_up();
    own::testBackpressureLimitsUnreadChunkedResponseData::<Native>();
}

#[test]
fn testBackpressureRemainsAfterReleasingAManualPause() {
    let _guard = set_up();
    own::testBackpressureRemainsAfterReleasingAManualPause::<Native>();
}

#[test]
fn testBackpressureCanBeCanceled() {
    let _guard = set_up();
    own::testBackpressureCanBeCanceled::<Native>();
}

#[test]
fn testBackpressureAllowsOutOfOrderResponseConsumption() {
    let _guard = set_up();
    own::testBackpressureAllowsOutOfOrderResponseConsumption::<Native>();
}

#[test]
fn testTrailersOfAnIncompleteTrailerSectionAreNull() {
    let _guard = set_up();
    for path in [
        "/unterminated-trailers",
        "/truncated-trailers",
        "/oversized-trailers",
    ] {
        own::testTrailersOfAnIncompleteTrailerSectionAreNull::<Native>(path);
    }
}

#[test]
fn testRedirectToADifferentSchemeDropsCredentials() {
    let _guard = set_up();
    own::testRedirectToADifferentSchemeDropsCredentials::<Native>();
}

#[test]
fn testRedirectWithAuth() {
    let _guard = set_up();
    for (_, url, redirect_with_auth) in own::REDIRECT_WITH_AUTH_TESTS {
        own::testRedirectWithAuth::<Native>(url, redirect_with_auth);
    }
}

#[test]
fn testRedirectWithHostHeader() {
    let _guard = set_up();
    for (_, url, redirect_with_auth, expected_host) in own::REDIRECT_WITH_HOST_HEADER_TESTS {
        own::testRedirectWithHostHeader::<Native>(url, redirect_with_auth, expected_host);
    }
}

#[test]
fn testPostToGetRedirect() {
    let _guard = set_up();
    for status in [301, 302, 303] {
        own::testPostToGetRedirect::<Native>(status);
    }
}

#[test]
fn testToStream() {
    let _guard = set_up();
    own::testToStream::<Native>();
}

#[test]
fn testStreamCopyToStream() {
    let _guard = set_up();
    own::testStreamCopyToStream::<Native>();
}

#[test]
fn testToStream404() {
    let _guard = set_up();
    own::testToStream404::<Native>();
}

#[test]
fn testNonBlockingStream() {
    let _guard = set_up();
    own::testNonBlockingStream::<Native>();
}

#[test]
fn testSeekAsyncStream() {
    let _guard = set_up();
    own::testSeekAsyncStream::<Native>();
}

#[test]
fn testResponseStreamRewind() {
    let _guard = set_up();
    own::testResponseStreamRewind::<Native>();
}

#[test]
fn testStreamWrapperStreamRewind() {
    let _guard = set_up();
    own::testStreamWrapperStreamRewind::<Native>();
}

#[test]
fn testStreamWrapperWithClientStreamRewind() {
    let _guard = set_up();
    own::testStreamWrapperWithClientStreamRewind::<Native>();
}

#[test]
fn testPauseBeforeTheRequestIsSent() {
    let _guard = set_up();
    own::testPauseBeforeTheRequestIsSent::<Native>();
}

#[test]
fn testPauseLongerThanTimeout() {
    let _guard = set_up();
    own::testPauseLongerThanTimeout::<Native>();
}

#[test]
fn testPauseDuringBodyLongerThanTimeout() {
    let _guard = set_up();
    own::testPauseDuringBodyLongerThanTimeout::<Native>();
}

#[test]
fn testPauseCountsTowardMaxDuration() {
    let _guard = set_up();
    own::testPauseCountsTowardMaxDuration::<Native>();
}

#[test]
fn testTransferAfterPauseCountsTowardMaxDuration() {
    let _guard = set_up();
    own::testTransferAfterPauseCountsTowardMaxDuration::<Native>();
}

#[test]
fn testPauseDoesNotDelayTheTimeoutOfOtherResponses() {
    let _guard = set_up();
    own::testPauseDoesNotDelayTheTimeoutOfOtherResponses::<Native>();
}

#[test]
fn testGetContentThrowsWhenCanceledBeforeTheHeaders() {
    let _guard = set_up();
    own::testGetContentThrowsWhenCanceledBeforeTheHeaders::<Native>();
}

#[test]
fn testGetContentThrowsWhenCanceledDuringTheBody() {
    let _guard = set_up();
    own::testGetContentThrowsWhenCanceledDuringTheBody::<Native>();
}

#[test]
fn testCancelingAResponseWhileStreamingKeepsStreamingTheOthers() {
    let _guard = set_up();
    own::testCancelingAResponseWhileStreamingKeepsStreamingTheOthers::<Native>();
}

#[test]
fn testPipeBody() {
    let _guard = set_up();
    own::testPipeBody::<Native>();
}

#[test]
fn testNoPrivateNetworkWithUserinfoAndRedirect() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithUserinfoAndRedirect::<Native>();
}

#[test]
fn testUserinfoFollowsRedirectsToTheSameOriginOnly() {
    let _guard = set_up();
    own::testUserinfoFollowsRedirectsToTheSameOriginOnly::<Native>();
}

#[test]
fn testProxyDoesNotReceiveTheFragment() {
    let _guard = set_up();
    own::testProxyDoesNotReceiveTheFragment::<Native>();
}

#[test]
fn testRedirectToTheFirstLocation() {
    let _guard = set_up();
    own::testRedirectToTheFirstLocation::<Native>();
}

#[test]
fn testWithOptionsKeepsTheQueryOfPreviousCalls() {
    let _guard = set_up();
    own::testWithOptionsKeepsTheQueryOfPreviousCalls::<Native>();
}

#[test]
fn testDestructingATracedResponseKeepsTheResolveOptionOfPendingRequests() {
    let _guard = set_up();
    own::testDestructingATracedResponseKeepsTheResolveOptionOfPendingRequests::<Native>();
}

#[test]
fn testUserinfoIsNotReported() {
    let _guard = set_up();
    let client = Native::get_http_client("testUserinfoIsNotReported");
    own::testUserinfoIsNotReported::<Native>(&client, &TestLogger::default());
}

/// A client's request to the server of [`respond_and_close()`], with the
/// body `foo=bar` for `POST`, and the server's address.
fn request_and_close<H: Harness>(
    method: &str,
    reply: &'static str,
    delay: u64,
    mut options: PhpArray,
) -> (Response, SocketAddr) {
    let address = respond_and_close(reply, Duration::from_secs(delay));
    options.insert(
        "body",
        Value::from(if "POST" == method { "foo=bar" } else { "" }),
    );
    let client = H::get_http_client("");
    let response = case::request(&client, method, &format!("http://{address}/"), options);
    (response, address)
}

#[track_caller]
fn assert_transport_error(response: &Response, message: &str) {
    let e = expect_exception(response.get_status_code(), TRANSPORT_EXCEPTION);
    assert!(e.message().to_string().contains(message), "{e}");
}

pub fn connection_closed_before_the_end_of_the_headers<H: Harness>() {
    for (method, reply) in CLOSED_BEFORE_THE_END_OF_THE_HEADERS {
        let (response, _) = request_and_close::<H>(method, reply, 0, PhpArray::new());
        assert_transport_error(
            &response,
            "Connection closed before the end of the response headers",
        );
    }
}

/// `[$method, $reply]` of `CurlHttpClientTest`.
pub const CLOSED_BEFORE_THE_END_OF_THE_HEADERS: [(&str, &str); 5] = [
    ("GET", "HTTP/1.1 200 OK\r\n"),
    ("POST", "HTTP/1.1 200 OK\r\nContent-Ty"),
    ("POST", "HTTP/1.1 201 Created\r\nContent-Length: 0\r\n"),
    (
        "GET",
        "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\n",
    ),
    ("POST", "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\n"),
];

/// The cases that only `NativeHttpClientTest` has.
pub fn connection_closed_after_early_hints<H: Harness>() {
    for reply in [
        "HTTP/1.1 103 Early Hints\r\n\r\nHTTP/1.1 103 Early Hints\r\n\r\n",
        "HTTP/1.1 103 Early Hints\r\n\r\nHTTP/1.1 103 Early Hints\r\n\r\nHTTP/1.1 200 OK\r\n",
    ] {
        let (response, _) = request_and_close::<H>("GET", reply, 0, PhpArray::new());
        assert_transport_error(
            &response,
            "Connection closed before the end of the response headers",
        );
    }
}

/// `[$method, $reply, $statusCode, $content]`.
pub type ClosedAfterTheHeaders = (&'static str, &'static str, i64, &'static str);

pub fn connection_closed_after_the_end_of_the_headers<H: Harness>(cases: &[ClosedAfterTheHeaders]) {
    for &(method, reply, status_code, content) in cases {
        let (response, _) = request_and_close::<H>(method, reply, 0, PhpArray::new());

        assert_eq!(status_code, response.get_status_code().unwrap());
        assert_eq!(content, response.get_content(false).unwrap().to_string());
    }
}

pub const CLOSED_AFTER_THE_HEADERS: [ClosedAfterTheHeaders; 3] = [
    ("POST", "HTTP/1.1 204 No Content\r\n\r\n", 204, ""),
    (
        "GET",
        "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n",
        200,
        "",
    ),
    (
        "GET",
        "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nfoo",
        200,
        "foo",
    ),
];

pub fn idle_timeout_before_the_end_of_the_headers<H: Harness>() {
    for (method, reply) in [
        ("GET", "HTTP/1.1 200 OK\r\n"),
        ("POST", "HTTP/1.1 200 OK\r\nContent-Ty"),
        ("GET", "HTTP/1.1 302 Found\r\nLocation: /foo\r\n"),
        ("POST", "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\n"),
    ] {
        let timeout = php_array!["timeout" => 0.5];
        let (response, address) = request_and_close::<H>(method, reply, 5, timeout);
        assert_transport_error(
            &response,
            &format!("Idle timeout reached for \"http://{address}/\"."),
        );
    }
}

/// Upstream gives the server's certificate as `cafile`; rustls accepts no
/// X.509 v1 certificate, so the peer is not verified here.
pub fn proxy_authorization_is_not_sent_through_the_tunnel<H: Harness>() {
    if !test_proxy_server::start() {
        return;
    }
    // provideProxyAuthorizationIsNotSentThroughTheTunnel()
    for (proxy_auth, headers) in [
        ("user:pass", PhpArray::new()),
        (
            "user:pass",
            php_array!["Cookie" => "foo=proxy-authorization:"],
        ),
        ("user:pass", php_array!["X-Proxy-Authorization" => "foo"]),
        (
            "foo:bar",
            php_array!["Proxy-Authorization" => "Basic dXNlcjpwYXNz"],
        ),
    ] {
        let port = test_proxy_server::PORT;
        let options = php_array![
            "proxy" => format!("http://{proxy_auth}@127.0.0.1:{port}"),
            "headers" => headers,
            "verify_peer" => false,
            "verify_host" => false,
        ];
        let client = H::get_http_client("testProxyAuthorizationIsNotSentThroughTheTunnel");
        let response = case::request(&client, "GET", "https://localhost/", options);

        assert_eq!(200, response.get_status_code().unwrap());
        let headers = response.to_array(true).unwrap();
        assert!(!headers.contains_key(&"proxy-authorization".into()));
    }
}

#[test]
fn testConnectionClosedBeforeTheEndOfTheHeadersIsATransportError() {
    let _guard = set_up();
    connection_closed_before_the_end_of_the_headers::<Native>();
    connection_closed_after_early_hints::<Native>();
}

#[test]
fn testConnectionClosedAfterTheEndOfTheHeadersIsNotAnError() {
    let _guard = set_up();
    connection_closed_after_the_end_of_the_headers::<Native>(&CLOSED_AFTER_THE_HEADERS);
}

#[test]
fn testIdleTimeoutBeforeTheEndOfTheHeadersIsATransportError() {
    let _guard = set_up();
    idle_timeout_before_the_end_of_the_headers::<Native>();
}

#[test]
fn testProxyAuthorizationIsNotSentThroughTheTunnel() {
    let _guard = set_up();
    proxy_authorization_is_not_sent_through_the_tunnel::<Native>();
}

/// The message of PHP has the address and not its parts.
#[test]
fn to_array_error_has_the_address() {
    let _guard = set_up();
    let client = Native::get_http_client("to_array_error_has_the_address");
    let url = "http://localhost:8057/chunked";
    let response = client
        .request("GET", url.as_bytes(), PhpArray::new())
        .unwrap();
    let error = response.to_array(true).unwrap_err();
    assert_eq!(
        format!("Syntax error for \"{url}\"."),
        error.message().to_string_lossy()
    );
}

#[test]
fn testNoPrivateNetworkLetsTheClientDropCredentialsOnRedirects() {
    let _guard = set_up();
    own::testNoPrivateNetworkLetsTheClientDropCredentialsOnRedirects::<Native>();
}

#[test]
fn testNoPrivateNetworkSendsStreamBodiesAgainOnRedirects() {
    let _guard = set_up();
    own::testNoPrivateNetworkSendsStreamBodiesAgainOnRedirects::<Native>();
}

#[test]
fn testNoPrivateNetworkBlocksRedirectsBeforeConnecting() {
    let _guard = set_up();
    own::testNoPrivateNetworkBlocksRedirectsBeforeConnecting::<Native>();
}

#[test]
fn testNoPrivateNetworkChecksHostNamesBehindAProxy() {
    let _guard = set_up();
    own::testNoPrivateNetworkChecksHostNamesBehindAProxy::<Native>();
}

#[test]
fn testBodyIsKeptWhenRedirectingNonPostRequests() {
    let _guard = set_up();
    own::testBodyIsKeptWhenRedirectingNonPostRequests::<Native>();
}

#[test]
fn testPreConnect() {
    let _guard = set_up();
    own::testPreConnect::<Native>();
}

#[test]
fn testPreConnectPreventsTheConnection() {
    let _guard = set_up();
    own::testPreConnectPreventsTheConnection::<Native>();
}

#[test]
fn testPreConnectWithProxy() {
    let _guard = set_up();
    own::testPreConnectWithProxy::<Native>();
}

#[test]
fn testPreConnectMaxRedirects() {
    let _guard = set_up();
    own::testPreConnectMaxRedirects::<Native>();
}

#[test]
fn testPreConnectIsNotCalledForRedirectsThatAreNotFollowed() {
    let _guard = set_up();
    own::testPreConnectIsNotCalledForRedirectsThatAreNotFollowed::<Native>();
}

/// A stream whose reads give what `read` gives, and never its end.
struct FailingStream {
    data: Option<Vec<u8>>,
    /// What the reads after the data give: `false`, or an empty string.
    then: Option<Vec<u8>>,
}

impl CustomStream for FailingStream {
    fn read(&mut self, _length: usize) -> Result<Option<Vec<u8>>, Thrown> {
        Ok(self.data.take().or_else(|| self.then.clone()))
    }

    fn write(&mut self, _data: &[u8]) -> Result<Option<i64>, Thrown> {
        Ok(None)
    }

    fn eof(&mut self) -> Result<bool, Thrown> {
        Ok(false)
    }

    fn tell(&mut self) -> Option<i64> {
        None
    }

    fn seek(&mut self, _offset: i64, _whence: i64) -> Result<i64, Thrown> {
        Ok(-1)
    }

    fn contents(&mut self, _length: Option<usize>) -> Result<Option<Vec<u8>>, Thrown> {
        self.read(0)
    }

    fn meta_data(&mut self) -> PhpArray {
        php_array!["stream_type" => "generic_socket", "mode" => "r+", "seekable" => false]
    }

    fn stat(&mut self) -> Result<Option<PhpArray>, Thrown> {
        Ok(None)
    }
}

/// The end of a `stream_socket_pair()` that does not block, after
/// `partial` is written to the other end.
pub fn stalled_stream() -> Value {
    Value::Resource(Resource::custom(FailingStream {
        data: Some(b"partial".to_vec()),
        then: Some(Vec::new()),
    }))
}

/// A stream with a filter that returns `PSFS_ERR_FATAL`: `fread()` gives
/// `false`.
pub fn unreadable_stream() -> Value {
    Value::Resource(Resource::custom(FailingStream {
        data: None,
        then: None,
    }))
}

/// `testStalledStreamAbortsUpload()` and `testFailedBodyReadAbortsUpload()`.
pub fn aborted_upload<H: Harness>(body: Value) {
    let client = H::get_http_client("testFailedBodyReadAbortsUpload");
    let result = client
        .request(
            "POST",
            b"http://localhost:8057/post",
            php_array!["body" => body],
        )
        .and_then(|response| response.get_status_code());

    let error = expect_exception(result, TRANSPORT_EXCEPTION);
    assert_eq!(
        "Failed to read the request body stream.",
        error.message().to_string()
    );
}

pub fn several_informational_responses<H: Harness>() {
    let reply = concat!(
        "HTTP/1.1 100 Continue\r\n\r\n",
        "HTTP/1.1 103 Early Hints\r\nLink: </style.css>; rel=preload\r\n\r\n",
        "HTTP/1.1 103 Early Hints\r\nLink: </style.css>; rel=preload\r\n\r\n",
        "HTTP/1.1 201 Created\r\nContent-Length: 3\r\n\r\nfoo",
    );
    let (response, _) = request_and_close::<H>("GET", reply, 0, PhpArray::new());

    assert_eq!(201, response.get_status_code().unwrap());
    assert_eq!(
        php_array!["content-length" => php_array!["3"]],
        response.get_headers(true).unwrap()
    );
    assert_eq!("foo", response.get_content(true).unwrap().to_string());
}

/// The replies of `testChunkedBody()`.
pub const CHUNKED_BODIES: [&str; 2] = [
    "HTTP/1.1 200 OK\r\nTransfer-Encoding: Chunked\r\n\r\n3\r\nfoo\r\n3\r\nbar\r\n0\r\n\r\n",
    "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 3\r\n\r\n3\r\nfoo\r\n3\r\nbar\r\n0\r\n\r\n",
];

pub fn chunked_body<H: Harness>(reply: &'static str) {
    let (response, _) = request_and_close::<H>("GET", reply, 0, PhpArray::new());

    assert_eq!("foobar", response.get_content(true).unwrap().to_string());
}

/// `[$method, $reply, $statusCode]` of
/// `testOnProgressIsCalledOnCompletionWhenNoBodyIsExpected()`.
pub const NO_BODY: [(&str, &str, i64); 3] = [
    ("HEAD", "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n", 200),
    (
        "GET",
        "HTTP/1.1 204 No Content\r\nContent-Length: 3\r\n\r\n",
        204,
    ),
    (
        "GET",
        "HTTP/1.1 304 Not Modified\r\nContent-Length: 3\r\n\r\n",
        304,
    ),
];

pub fn on_progress_without_a_body<H: Harness>(
    (method, reply, status_code): (&str, &'static str, i64),
) {
    let last = Arc::new(Mutex::new(None));
    let called = Arc::clone(&last);
    let on_progress = case::closure(move |arguments| {
        let Value::Array(info) = &arguments[2] else {
            panic!("the info is an array");
        };
        *called.lock().unwrap() = Some((arguments[0].clone(), info.clone()));
        Ok(Value::Null)
    });
    let options = php_array!["on_progress" => on_progress];
    let (response, _) = request_and_close::<H>(method, reply, 0, options);

    assert_eq!("", response.get_content(false).unwrap().to_string());
    let (last_dl_now, last_info) = last.lock().unwrap().take().unwrap();
    assert_eq!(Value::Int(0), last_dl_now);
    assert_eq!(&Value::Int(status_code), at(&last_info, "http_code"));
    assert_eq!(
        &response.get_info(Some("response_headers")),
        at(&last_info, "response_headers")
    );
}

#[test]
fn testNoticeWhileSendingTheRequestIsATransportError() {
    let _guard = set_up();
    notice_while_sending_the_request();
}

/// The server accepts the connection and closes it before the request is
/// sent.
pub fn notice_while_sending_the_request() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", server.local_addr().unwrap());
    let on_progress = case::closure(move |arguments| {
        let Value::Array(info) = &arguments[2] else {
            panic!("the info is an array");
        };
        if at(info, "connect_time").is_truthy() {
            drop(server.accept().unwrap());
        }
        Ok(Value::Null)
    });
    let client = NativeHttpClient::default_client();
    let response = case::request(
        &client,
        "POST",
        &url,
        php_array!["body" => "a".repeat(8 << 20), "on_progress" => on_progress],
    );

    let error = expect_exception(response.get_status_code(), TRANSPORT_EXCEPTION);
    let message = error.message().to_string();
    let bytes = message
        .strip_prefix("fopen(): Send of ")
        .and_then(|rest| rest.split_once(" bytes failed with errno="))
        .unwrap_or_else(|| panic!("{message}"))
        .0;
    assert!(bytes.bytes().all(|b| b.is_ascii_digit()), "{message}");
}

#[test]
fn testStalledStreamAbortsUpload() {
    let _guard = set_up();
    aborted_upload::<Native>(stalled_stream());
}

#[test]
fn testFailedBodyReadAbortsUpload() {
    let _guard = set_up();
    aborted_upload::<Native>(unreadable_stream());
}

#[test]
fn testSeveralInformationalResponses() {
    let _guard = set_up();
    several_informational_responses::<Native>();
}

#[rstest]
#[case(CHUNKED_BODIES[0])]
#[case(CHUNKED_BODIES[1])]
fn testChunkedBody(#[case] reply: &'static str) {
    let _guard = set_up();
    chunked_body::<Native>(reply);
}

#[rstest]
#[case(NO_BODY[0])]
#[case(NO_BODY[1])]
#[case(NO_BODY[2])]
fn testOnProgressIsCalledOnCompletionWhenNoBodyIsExpected(
    #[case] reply: (&str, &'static str, i64),
) {
    let _guard = set_up();
    on_progress_without_a_body::<Native>(reply);
}
