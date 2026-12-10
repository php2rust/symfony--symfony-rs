//! The tests of NativeHttpClientTest.php at symfony/http-client
//! f892301df77ac25613b19fc2450139c950d1368a: the reference tests of
//! symfony/http-client-contracts' `HttpClientTestCase` run for
//! `NativeHttpClient` (see [`crate::http_client_test_case`]), and the
//! class's own `testIPv6Resolve`, which mocks the DNS.
//!
//! Upstream skips `testInformationalResponseStream`,
//! `testTimeoutOnInitialize`, `testTimeoutOnDestruct`,
//! `testHttp2PushVulcain*` and `testUnixSocket` for this client (n/a in
//! the parity manifest). The tests of symfony/http-client's own
//! `HttpClientTestCase` run too (see
//! [`crate::component_http_client_test_case`]).
//!
//! Upstream: symfony/http-client Tests/NativeHttpClientTest.php

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use php_value::PhpArray;
use symfony_http_client::native_http_client::with_mocked_hosts;
use symfony_http_client::response::transport;
use symfony_http_client::{Exception, NativeHttpClient, NativeResponse, Response};
use symfony_http_client_contracts::test::test_http_server::TestHttpServer;

use crate::component_http_client_test_case as own;
use crate::http_client_test_case::{self as case, Harness, set_up};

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
    let response = symfony_http_client::HttpClientInterface::request(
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
