//! Port of Symfony\Component\BrowserKit\Tests\TestClient.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/TestClient.php
//!
//! `setNextScript()` and `getScript()` have no counterpart: requests are
//! not insulated here.

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_browser_kit::{
    AbstractBrowser, Client, CookieJar, Error, History, Request, Response,
};

/// `TestClient`: answers with the next response, or an empty `200`.
#[derive(Debug, Default)]
pub struct TestClient {
    next_response: Option<Response>,
}

impl TestClient {
    /// `new TestClient($server, $history, $cookieJar)`.
    pub fn browser(
        server: &PhpArray,
        history: Option<History>,
        cookie_jar: Option<CookieJar>,
    ) -> AbstractBrowser<Self> {
        AbstractBrowser::new(Self::default(), server, history, cookie_jar)
    }
}

/// `setNextResponse($response)` on the browser.
pub trait SetNextResponse {
    fn set_next_response(&mut self, response: Response);
}

impl SetNextResponse for AbstractBrowser<TestClient> {
    fn set_next_response(&mut self, response: Response) {
        self.client_mut().next_response = Some(response);
    }
}

impl Client for TestClient {
    type Request = Request;
    type Response = Response;

    fn do_request(&mut self, _request: &Request) -> Result<Response, Error> {
        Ok(self.next_response.take().unwrap_or_default())
    }

    fn filter_request(&mut self, request: &Request) -> Result<Request, Error> {
        Ok(request.clone())
    }

    fn filter_response(&mut self, response: &Response) -> Result<Response, Error> {
        Ok(response.clone())
    }
}
