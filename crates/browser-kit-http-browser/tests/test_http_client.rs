//! Port of Symfony\Component\BrowserKit\Tests\TestHttpClient.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/TestHttpClient.php
//!
//! `setNextScript()` and `getScript()` have no counterpart: requests are
//! not insulated here.

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_browser_kit_http_browser::HttpBrowser;
use symfony_browser_kit::{AbstractBrowser, Client, CookieJar, Error, History, Request, Response};
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};

/// `TestHttpClient`: an `HttpBrowser` over a `MockHttpClient` that
/// answers with the next response, or sends the request to the mock
/// client, which answers with an empty `200`.
pub struct TestHttpClient {
    http: HttpBrowser<MockHttpClient>,
    next_response: Option<Response>,
}

impl std::fmt::Debug for TestHttpClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestHttpClient")
            .field("next_response", &self.next_response)
            .finish_non_exhaustive()
    }
}

impl TestHttpClient {
    /// `new TestHttpClient($server, $history, $cookieJar)`.
    pub fn browser(
        server: &PhpArray,
        history: Option<History>,
        cookie_jar: Option<CookieJar>,
    ) -> AbstractBrowser<Self> {
        // The callback runs only when there is no next response
        // (`doRequest()` answers with it before): `new MockResponse()`.
        let client = MockHttpClient::new(
            ResponseFactory::callback(|_, _, _| Ok(MockResponse::new("", PhpArray::new()).into())),
            None,
        );
        let test = Self {
            http: HttpBrowser::new(client),
            next_response: None,
        };
        AbstractBrowser::new(test, server, history, cookie_jar)
    }
}

/// `setNextResponse($response)` on the browser.
pub trait SetNextResponse {
    fn set_next_response(&mut self, response: Response);
}

impl SetNextResponse for AbstractBrowser<TestHttpClient> {
    fn set_next_response(&mut self, response: Response) {
        self.client_mut().next_response = Some(response);
    }
}

impl Client for TestHttpClient {
    type Request = Request;
    type Response = Response;

    fn do_request(&mut self, request: &Request) -> Result<Response, Error> {
        self.do_request_with_cookie_jar(request, &mut CookieJar::new())
    }

    fn do_request_with_cookie_jar(
        &mut self,
        request: &Request,
        cookie_jar: &mut CookieJar,
    ) -> Result<Response, Error> {
        match self.next_response.take() {
            Some(response) => Ok(response),
            None => self.http.do_request_with_cookie_jar(request, cookie_jar),
        }
    }

    fn set_cross_origin_redirect(&mut self, is_cross_origin_redirect: bool) {
        self.http
            .set_cross_origin_redirect(is_cross_origin_redirect);
    }

    fn filter_request(&mut self, request: &Request) -> Result<Request, Error> {
        self.http.filter_request(request)
    }

    fn filter_response(&mut self, response: &Response) -> Result<Response, Error> {
        self.http.filter_response(response)
    }
}
