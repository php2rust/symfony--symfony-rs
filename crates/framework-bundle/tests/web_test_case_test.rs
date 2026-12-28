//! Port of WebTestCaseTest.php at symfony/framework-bundle: the assertions
//! of `WebTestAssertionsTrait` on a stubbed client. Names and assertions
//! are PHPUnit's. PHPUnit's `createStub(KernelBrowser::class)` is
//! [`StubClient`]; a stubbed `History` is a real one in that state.
//!
//! Upstream: symfony/framework-bundle Tests/Test/WebTestCaseTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_framework_bundle::test::phpunit::{AssertionError, ErrorException};
use php2rs_rustfony_framework_bundle::test::web_test_assertions::{self as tester, WebClient};
use rstest::rstest;
use symfony_browser_kit::test::constraint::Browser;
use symfony_browser_kit::{Cookie, CookieJar, History, Request as BrowserKitRequest};
use symfony_dom_crawler::crawler::{Crawler, CrawlerInput};
use symfony_http_foundation::cookie::{Cookie as HttpFoundationCookie, Options};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::response::Response;

/// `$this->createStub(KernelBrowser::class)` with the stubbed methods.
#[derive(Default)]
struct StubClient {
    response: Option<Response>,
    request: Option<Request>,
    crawler: Option<Crawler>,
    jar: CookieJar,
    history: History,
}

impl WebClient for StubClient {
    fn get_response(&self) -> Result<Option<Response>, AssertionError> {
        Ok(self.response.clone())
    }

    fn get_request(&self) -> Result<Option<Request>, AssertionError> {
        Ok(self.request.clone())
    }

    fn get_crawler(&self) -> Result<Option<Crawler>, AssertionError> {
        Ok(self.crawler.clone())
    }

    fn with_browser(&mut self, f: &mut dyn FnMut(&mut (dyn Browser + 'static))) {
        f(self);
    }
}

impl Browser for StubClient {
    fn history(&self) -> &History {
        &self.history
    }

    fn cookie_jar(&mut self) -> &mut CookieJar {
        &mut self.jar
    }
}

/// `getTester($client)`.
fn get_tester(client: StubClient) {
    tester::get_client(Some(Box::new(client)));
}

/// `new Response($content, $status, $headers)`.
pub fn response(content: &str, status: i64, headers: &[(&str, &str)]) -> Response {
    Response::new(
        Some(content),
        status,
        ResponseHeaderBag::new(headers.iter().copied()).unwrap(),
    )
    .unwrap()
}

/// `getResponseTester($response)`.
pub fn get_response_tester(response: Response) {
    let mut server = PhpArray::new();
    server.insert("HTTPS", Value::string("on"));
    server.insert("SERVER_PORT", Value::Int(443));
    server.insert("SERVER_NAME", Value::string("example.com"));
    let request = Request::new(Parameters {
        server,
        ..Parameters::default()
    })
    .unwrap();
    request.set_format("custom", ["application/vnd.myformat"]);
    get_tester(StubClient {
        response: Some(response),
        request: Some(request),
        ..StubClient::default()
    });
}

/// `getCrawlerTester($crawler)`.
fn get_crawler_tester(content: &str, uri: Option<&str>) {
    let crawler = Crawler::new(Some(CrawlerInput::Content(content.into())), uri, None).unwrap();
    get_tester(StubClient {
        crawler: Some(crawler),
        ..StubClient::default()
    });
}

/// `getClientTester()`.
fn get_client_tester() {
    let mut jar = CookieJar::new();
    jar.set(
        Cookie::with(
            "foo",
            Some("bar"),
            None,
            Some("/path"),
            "example.com",
            false,
            true,
            false,
            None,
        )
        .unwrap(),
    );
    get_tester(StubClient {
        jar,
        ..StubClient::default()
    });
}

/// `getRequestTester()`.
fn get_request_tester() {
    let mut request = Request::default();
    request.attributes_mut().set("foo", Value::string("bar"));
    request
        .attributes_mut()
        .set("_route", Value::string("homepage"));
    get_tester(StubClient {
        request: Some(request),
        ..StubClient::default()
    });
}

/// `createHistoryTester($method, $returnValue)`: a history whose
/// `isFirstPage()` or `isLastPage()` gives `return_value`.
fn create_history_tester(method: &str, return_value: bool) {
    let mut history = History::new();
    if !return_value {
        let request = BrowserKitRequest::new(
            "http://localhost/",
            "GET",
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            None,
        );
        history.add(&request);
        history.add(&request);
        if method == "isLastPage" {
            history.back().unwrap();
        }
    }
    get_tester(StubClient {
        history,
        ..StubClient::default()
    });
}

/// `expectException(AssertionFailedError::class)`: the failure's message.
pub fn failure(result: Result<(), AssertionError>) -> String {
    match result {
        Err(error) if error.is_assertion_failed() => error.message(),
        other => panic!("AssertionFailedError expected, got {other:?}"),
    }
}

/// `expectExceptionMessage($text)`.
fn expect_message(result: Result<(), AssertionError>, text: &str) {
    let message = failure(result);
    assert!(
        message.contains(text),
        "{message:?} does not contain {text:?}"
    );
}

#[test]
fn testAssertResponseIsSuccessful() {
    get_response_tester(response("", 200, &[]));
    tester::assert_response_is_successful("", None).unwrap();

    get_response_tester(response("", 404, &[]));
    expect_message(
        tester::assert_response_is_successful("", None),
        "Failed asserting that the Response is successful.\nHTTP/1.0 404 Not Found",
    );
}

#[test]
fn testAssertResponseStatusCodeSame() {
    get_response_tester(response("", 200, &[]));
    tester::assert_response_status_code_same(200, "", None).unwrap();
    get_response_tester(response("", 404, &[]));
    tester::assert_response_status_code_same(404, "", None).unwrap();

    get_response_tester(response("", 404, &[]));
    expect_message(
        tester::assert_response_status_code_same(200, "", None),
        "Failed asserting that the Response status code is 200.\nHTTP/1.0 404 Not Found",
    );
}

#[test]
fn testAssertResponseRedirects() {
    get_response_tester(response("", 301, &[]));
    tester::assert_response_redirects(None, None, "", None).unwrap();

    get_response_tester(response("", 200, &[]));
    expect_message(
        tester::assert_response_redirects(None, None, "", None),
        "Failed asserting that the Response is redirected.\nHTTP/1.0 200 OK",
    );
}

#[test]
fn testAssertResponseRedirectsWithLocation() {
    get_response_tester(response("", 301, &[("Location", "https://example.com/")]));
    tester::assert_response_redirects(Some("https://example.com/"), None, "", None).unwrap();

    get_response_tester(response("", 301, &[]));
    expect_message(
        tester::assert_response_redirects(Some("https://example.com/"), None, "", None),
        "Response has header \"Location\" matching \"https://example.com/\".",
    );
}

#[test]
fn testAssertResponseRedirectsWithLocationOmitsBodyWhenNotVerbose() {
    get_response_tester(response("the response body", 301, &[]));
    let error = failure(tester::assert_response_redirects(
        Some("https://example.com/"),
        None,
        "",
        Some(false),
    ));

    assert!(!error.contains("the response body"));
}

#[test]
fn testAssertResponseRedirectsWithStatusCodeOmitsBodyWhenNotVerbose() {
    get_response_tester(response("the response body", 302, &[]));
    let error = failure(tester::assert_response_redirects(
        None,
        Some(301),
        "",
        Some(false),
    ));

    assert!(!error.contains("the response body"));
}

#[test]
fn testAssertResponseRedirectsWithLocationWithoutHost() {
    get_response_tester(response("", 301, &[("Location", "https://example.com/")]));
    tester::assert_response_redirects(Some("/"), None, "", None).unwrap();

    get_response_tester(response("", 301, &[]));
    expect_message(
        tester::assert_response_redirects(Some("/"), None, "", None),
        "Failed asserting that the Response has header \"Location\" matching \"/\".",
    );
}

#[test]
fn testAssertResponseRedirectsWithLocationWithoutScheme() {
    get_response_tester(response("", 301, &[("Location", "https://example.com/")]));
    tester::assert_response_redirects(Some("//example.com/"), None, "", None).unwrap();

    get_response_tester(response("", 301, &[]));
    expect_message(
        tester::assert_response_redirects(Some("//example.com/"), None, "", None),
        "Failed asserting that the Response has header \"Location\" matching \"//example.com/\".",
    );
}

#[test]
fn testAssertResponseRedirectsWithStatusCode() {
    get_response_tester(response("", 302, &[]));
    tester::assert_response_redirects(None, Some(302), "", None).unwrap();

    get_response_tester(response("", 302, &[]));
    expect_message(
        tester::assert_response_redirects(None, Some(301), "", None),
        "Failed asserting that the Response status code is 301.",
    );
}

#[test]
fn testAssertResponseRedirectsWithLocationAndStatusCode() {
    get_response_tester(response("", 302, &[("Location", "https://example.com/")]));
    tester::assert_response_redirects(Some("https://example.com/"), Some(302), "", None).unwrap();

    get_response_tester(response("", 302, &[]));
    expect_message(
        tester::assert_response_redirects(Some("https://example.com/"), Some(301), "", None),
        "Response has header \"Location\" matching \"https://example.com/\".",
    );
}

#[test]
fn testAssertResponseFormat() {
    get_response_tester(response(
        "",
        200,
        &[("Content-Type", "application/vnd.myformat")],
    ));
    tester::assert_response_format_same(Some("custom"), "", None).unwrap();
    get_response_tester(response(
        "",
        200,
        &[("Content-Type", "application/ld+json")],
    ));
    tester::assert_response_format_same(Some("jsonld"), "", None).unwrap();
    get_response_tester(response("", 200, &[]));
    tester::assert_response_format_same(None, "", None).unwrap();

    get_response_tester(response("", 200, &[]));
    expect_message(
        tester::assert_response_format_same(Some("jsonld"), "", None),
        "Failed asserting that the Response format is jsonld.\nHTTP/1.0 200 OK",
    );
}

#[test]
fn testAssertResponseHasHeader() {
    get_response_tester(response("", 200, &[]));
    tester::assert_response_has_header("Date", "").unwrap();

    expect_message(
        tester::assert_response_has_header("X-Date", ""),
        "Failed asserting that the Response has header \"X-Date\".",
    );
}

#[test]
fn testAssertResponseNotHasHeader() {
    get_response_tester(response("", 200, &[]));
    tester::assert_response_not_has_header("X-Date", "").unwrap();

    expect_message(
        tester::assert_response_not_has_header("Date", ""),
        "Failed asserting that the Response does not have header \"Date\".",
    );
}

#[test]
fn testAssertResponseHeaderSame() {
    get_response_tester(response("", 200, &[]));
    tester::assert_response_header_same("Cache-Control", "no-cache, private", "").unwrap();

    expect_message(
        tester::assert_response_header_same("Cache-Control", "public", ""),
        "Failed asserting that the Response has header \"Cache-Control\" with value \"public\"",
    );
}

#[test]
fn testAssertResponseHeaderNotSame() {
    get_response_tester(response("", 200, &[]));
    tester::assert_response_header_not_same("Cache-Control", "public", "").unwrap();

    expect_message(
        tester::assert_response_header_not_same("Cache-Control", "no-cache, private", ""),
        "Failed asserting that the Response does not have header \"Cache-Control\" with value \"no-cache, private\".",
    );
}

/// `new Response()` with `HttpFoundationCookie::create('foo', 'bar')`.
fn response_with_cookie() -> Response {
    let mut response = response("", 200, &[]);
    response.headers_mut().set_cookie(
        HttpFoundationCookie::create(
            "foo",
            Options {
                value: Some(PhpString::from("bar")),
                ..Options::default()
            },
        )
        .unwrap(),
    );
    response
}

#[test]
fn testAssertResponseHasCookie() {
    get_response_tester(response_with_cookie());
    tester::assert_response_has_cookie("foo", "/", None, "").unwrap();

    expect_message(
        tester::assert_response_has_cookie("bar", "/", None, ""),
        "Failed asserting that the Response has cookie \"bar\".",
    );
}

#[test]
fn testAssertResponseNotHasCookie() {
    get_response_tester(response_with_cookie());
    tester::assert_response_not_has_cookie("bar", "/", None, "").unwrap();

    expect_message(
        tester::assert_response_not_has_cookie("foo", "/", None, ""),
        "Failed asserting that the Response does not have cookie \"foo\".",
    );
}

#[test]
fn testAssertResponseCookieValueSame() {
    get_response_tester(response_with_cookie());
    tester::assert_response_cookie_value_same("foo", "bar", "/", None, "").unwrap();

    expect_message(
        tester::assert_response_cookie_value_same("bar", "bar", "/", None, ""),
        "Failed asserting that the Response has cookie \"bar\".",
    );
}

#[test]
fn testAssertBrowserHasCookie() {
    get_client_tester();
    tester::assert_browser_has_cookie("foo", "/path", None, "").unwrap();

    expect_message(
        tester::assert_browser_has_cookie("bar", "/", None, ""),
        "Failed asserting that the Browser has cookie \"bar\".",
    );
}

#[test]
fn testAssertBrowserNotHasCookie() {
    get_client_tester();
    tester::assert_browser_not_has_cookie("bar", "/", None, "").unwrap();

    expect_message(
        tester::assert_browser_not_has_cookie("foo", "/path", None, ""),
        "Failed asserting that the Browser does not have cookie \"foo\" with path \"/path\".",
    );
}

#[test]
fn testAssertBrowserCookieValueSame() {
    get_client_tester();
    tester::assert_browser_cookie_value_same("foo", "bar", false, "/path", None, "").unwrap();

    expect_message(
        tester::assert_browser_cookie_value_same("foo", "babar", false, "/path", None, ""),
        "Failed asserting that the Browser has cookie \"foo\" with path \"/path\" with value \"babar\".",
    );
}

#[test]
fn testAssertBrowserHistoryIsOnFirstPage() {
    create_history_tester("isFirstPage", true);
    tester::assert_browser_history_is_on_first_page("").unwrap();

    create_history_tester("isFirstPage", false);
    expect_message(
        tester::assert_browser_history_is_on_first_page(""),
        "Failed asserting that the Browser history is on the first page.",
    );
}

#[test]
fn testAssertBrowserHistoryIsNotOnFirstPage() {
    create_history_tester("isFirstPage", false);
    tester::assert_browser_history_is_not_on_first_page("").unwrap();

    create_history_tester("isFirstPage", true);
    expect_message(
        tester::assert_browser_history_is_not_on_first_page(""),
        "Failed asserting that the Browser history is not on the first page.",
    );
}

#[test]
fn testAssertBrowserHistoryIsOnLastPage() {
    create_history_tester("isLastPage", true);
    tester::assert_browser_history_is_on_last_page("").unwrap();

    create_history_tester("isLastPage", false);
    expect_message(
        tester::assert_browser_history_is_on_last_page(""),
        "Failed asserting that the Browser history is on the last page.",
    );
}

#[test]
fn testAssertBrowserHistoryIsNotOnLastPage() {
    create_history_tester("isLastPage", false);
    tester::assert_browser_history_is_not_on_last_page("").unwrap();

    create_history_tester("isLastPage", true);
    expect_message(
        tester::assert_browser_history_is_not_on_last_page(""),
        "Failed asserting that the Browser history is not on the last page.",
    );
}

#[test]
fn testAssertSelectorExists() {
    get_crawler_tester("<html><body><h1>", None);
    tester::assert_selector_exists("body > h1", "").unwrap();

    get_crawler_tester("<html><head><title>Foo", None);
    expect_message(
        tester::assert_selector_exists("body > h1", ""),
        "Failed asserting that the Crawler matches selector \"body > h1\".",
    );
}

#[test]
fn testAssertSelectorNotExists() {
    get_crawler_tester("<html><head><title>Foo", None);
    tester::assert_selector_not_exists("body > h1", "").unwrap();

    get_crawler_tester("<html><body><h1>", None);
    expect_message(
        tester::assert_selector_not_exists("body > h1", ""),
        "Failed asserting that the Crawler does not match selector \"body > h1\".",
    );
}

#[test]
fn testAssertSelectorCount() {
    get_crawler_tester("<html><body><p>Hello</p></body></html>", None);
    tester::assert_selector_count(1, "p", "").unwrap();
    get_crawler_tester("<html><body><p>Hello</p><p>Foo</p></body></html>", None);
    tester::assert_selector_count(2, "p", "").unwrap();
    get_crawler_tester(
        "<html><body><h1>This is not a paragraph.</h1></body></html>",
        None,
    );
    tester::assert_selector_count(0, "p", "").unwrap();

    get_crawler_tester("<html><body><p>Hello</p></body></html>", None);
    expect_message(
        tester::assert_selector_count(0, "p", ""),
        "Failed asserting that the Crawler selector \"p\" was expected to be found 0 time(s) but was found 1 time(s).",
    );
}

#[test]
fn testAssertSelectorTextNotContains() {
    get_crawler_tester("<html><body><h1>Foo", None);
    tester::assert_selector_text_not_contains("body > h1", "Bar", "").unwrap();

    expect_message(
        tester::assert_selector_text_not_contains("body > h1", "Foo", ""),
        "Failed asserting that the text \"Foo\" of the node matching selector \"body > h1\" does not contain \"Foo\".",
    );
}

#[test]
fn testAssertAnySelectorTextContains() {
    get_crawler_tester("<ul><li>Bar</li><li>Foo Baz", None);
    tester::assert_any_selector_text_contains("ul li", "Foo", "").unwrap();

    get_crawler_tester("<ul><li>Bar</li><li>Baz", None);
    expect_message(
        tester::assert_any_selector_text_contains("ul li", "Foo", ""),
        "Failed asserting that the text of any node matching selector \"ul li\" contains \"Foo\".",
    );
}

#[test]
fn testAssertAnySelectorTextSame() {
    get_crawler_tester("<ul><li>Bar</li><li>Foo", None);
    tester::assert_any_selector_text_same("ul li", "Foo", "").unwrap();

    get_crawler_tester("<ul><li>Bar</li><li>Baz", None);
    expect_message(
        tester::assert_any_selector_text_same("ul li", "Foo", ""),
        "Failed asserting that the Crawler has at least a node matching selector \"ul li\" with content \"Foo\".",
    );
}

#[test]
fn testAssertAnySelectorTextNotContains() {
    get_crawler_tester("<ul><li>Bar</li><li>Baz", None);
    tester::assert_any_selector_text_not_contains("ul li", "Foo", "").unwrap();

    get_crawler_tester("<ul><li>Bar</li><li>Foo", None);
    expect_message(
        tester::assert_any_selector_text_not_contains("ul li", "Foo", ""),
        "Failed asserting that the text of any node matching selector \"ul li\" does not contain \"Foo\".",
    );
}

#[test]
fn testAssertPageTitleSame() {
    get_crawler_tester("<html><head><title>Foo", None);
    tester::assert_page_title_same("Foo", "").unwrap();

    get_crawler_tester("<html><head><title>Foo", None);
    expect_message(
        tester::assert_page_title_same("Bar", ""),
        "Failed asserting that the Crawler has a node matching selector \"title\" with content \"Bar\".",
    );
}

#[test]
fn testAssertPageTitleContains() {
    get_crawler_tester("<html><head><title>Foobar", None);
    tester::assert_page_title_contains("Foo", "").unwrap();

    get_crawler_tester("<html><head><title>Foo", None);
    expect_message(
        tester::assert_page_title_contains("Bar", ""),
        "Failed asserting that the text \"Foo\" of the node matching selector \"title\" contains \"Bar\".",
    );
}

#[test]
fn testAssertInputValueSame() {
    get_crawler_tester(
        "<html><body><form><input type=\"text\" name=\"username\" value=\"Fabien\">",
        None,
    );
    tester::assert_input_value_same("username", "Fabien", "").unwrap();

    get_crawler_tester(
        "<html><body><form><input type=\"text\" name=\"password\" value=\"secret\">",
        None,
    );
    expect_message(
        tester::assert_input_value_same("password", "pa$$", ""),
        "Failed asserting that the Crawler has a node matching selector \"input[name=\"password\"]\" with attribute \"value\" of value \"pa$$\".",
    );
}

#[test]
fn testAssertInputValueNotSame() {
    get_crawler_tester(
        "<html><body><input type=\"text\" name=\"username\" value=\"Helene\">",
        None,
    );
    tester::assert_input_value_not_same("username", "Fabien", "").unwrap();

    get_crawler_tester(
        "<html><body><form><input type=\"text\" name=\"password\" value=\"pa$$\">",
        None,
    );
    expect_message(
        tester::assert_input_value_not_same("password", "pa$$", ""),
        "Failed asserting that the Crawler does not have a node matching selector \"input[name=\"password\"]\" with attribute \"value\" of value \"pa$$\".",
    );
}

#[test]
fn testAssertCheckboxChecked() {
    get_crawler_tester(
        "<html><body><form><input type=\"checkbox\" name=\"rememberMe\" checked>",
        None,
    );
    tester::assert_checkbox_checked("rememberMe", "").unwrap();
    get_crawler_tester(
        "<!DOCTYPE html><body><form><input type=\"checkbox\" name=\"rememberMe\" checked>",
        None,
    );
    tester::assert_checkbox_checked("rememberMe", "").unwrap();

    get_crawler_tester(
        "<html><body><form><input type=\"checkbox\" name=\"rememberMe\">",
        None,
    );
    expect_message(
        tester::assert_checkbox_checked("rememberMe", ""),
        "Failed asserting that the Crawler matches selector \"input[name=\"rememberMe\"]:checked\".",
    );
}

#[test]
fn testAssertCheckboxNotChecked() {
    get_crawler_tester(
        "<html><body><form><input type=\"checkbox\" name=\"rememberMe\">",
        None,
    );
    tester::assert_checkbox_not_checked("rememberMe", "").unwrap();
    get_crawler_tester(
        "<!DOCTYPE html><body><form><input type=\"checkbox\" name=\"rememberMe\">",
        None,
    );
    tester::assert_checkbox_not_checked("rememberMe", "").unwrap();

    get_crawler_tester(
        "<html><body><form><input type=\"checkbox\" name=\"rememberMe\" checked>",
        None,
    );
    expect_message(
        tester::assert_checkbox_not_checked("rememberMe", ""),
        "Failed asserting that the Crawler does not match selector \"input[name=\"rememberMe\"]:checked\".",
    );
}

#[test]
fn testAssertFormValue() {
    let form =
        "<html><body><form id=\"form\"><input type=\"text\" name=\"username\" value=\"Fabien\">";
    get_crawler_tester(form, Some("http://localhost"));
    tester::assert_form_value("#form", "username", "Fabien", "").unwrap();

    get_crawler_tester(form, Some("http://localhost"));
    expect_message(
        tester::assert_form_value("#form", "username", "Jane", ""),
        "Failed asserting that two strings are identical.",
    );
}

#[test]
fn testAssertNoFormValue() {
    get_crawler_tester(
        "<html><body><form id=\"form\"><input type=\"checkbox\" name=\"rememberMe\">",
        Some("http://localhost"),
    );
    tester::assert_no_form_value("#form", "rememberMe", "").unwrap();

    get_crawler_tester(
        "<html><body><form id=\"form\"><input type=\"checkbox\" name=\"rememberMe\" checked>",
        Some("http://localhost"),
    );
    expect_message(
        tester::assert_no_form_value("#form", "rememberMe", ""),
        "Field \"rememberMe\" has a value in form \"#form\".",
    );
}

#[test]
fn testAssertRequestAttributeValueSame() {
    get_request_tester();
    tester::assert_request_attribute_value_same("foo", "bar", "").unwrap();

    get_request_tester();
    expect_message(
        tester::assert_request_attribute_value_same("foo", "baz", ""),
        "Failed asserting that the Request has attribute \"foo\" with value \"baz\".",
    );
}

#[test]
fn testAssertRouteSame() {
    get_request_tester();
    tester::assert_route_same("homepage", &[("foo", "bar")], "").unwrap();

    get_request_tester();
    expect_message(
        tester::assert_route_same("articles", &[], ""),
        "Failed asserting that the Request has attribute \"_route\" with value \"articles\".",
    );
}

#[test]
fn testExceptionOnServerError() {
    get_response_tester(response(
        "",
        500,
        &[
            ("X-Debug-Exception", "An exception has occurred"),
            ("X-Debug-Exception-File", "%2Fsrv%2Ftest.php:12"),
        ],
    ));
    let Err(AssertionError::ExpectationFailed { previous, .. }) =
        tester::assert_response_is_successful("", None)
    else {
        panic!("ExpectationFailedException expected");
    };
    assert_eq!(
        Some(ErrorException {
            message: "An exception has occurred".to_owned(),
            file: "/srv/test.php".to_owned(),
            line: 12,
        }),
        previous
    );
}

#[test]
fn testAssertResponseCookieValueSameWithAnotherValue() {
    get_response_tester(response_with_cookie());
    expect_message(
        tester::assert_response_cookie_value_same("foo", "baz", "/", None, ""),
        "Failed asserting that the Response has cookie \"foo\" with value \"baz\".",
    );
}

#[test]
fn testAssertBrowserCookieValueSameWithoutCookie() {
    get_client_tester();
    expect_message(
        tester::assert_browser_cookie_value_same("bar", "bar", false, "/", None, ""),
        "Failed asserting that the Browser has cookie \"bar\".",
    );
}

#[test]
fn testAssertSelectorTextContains() {
    get_crawler_tester("<html><body><h1>Foobar", None);
    tester::assert_selector_text_contains("body > h1", "Foo", "").unwrap();

    get_crawler_tester("<html><body><h1>Foo", None);
    expect_message(
        tester::assert_selector_text_contains("body > h1", "Bar", ""),
        "Failed asserting that the text \"Foo\" of the node matching selector \"body > h1\" contains \"Bar\".",
    );
}

#[test]
fn testAssertSelectorTextSame() {
    get_crawler_tester("<html><body><h1>Foo", None);
    tester::assert_selector_text_same("body > h1", "Foo", "").unwrap();

    get_crawler_tester("<html><body><h1>Foo", None);
    expect_message(
        tester::assert_selector_text_same("body > h1", "Bar", ""),
        "Failed asserting that the Crawler has a node matching selector \"body > h1\" with content \"Bar\".",
    );
}

/// An assertion on a selector (or a field name) and a text.
type CrawlerAssertion = fn(&str, &str, &str) -> Result<(), AssertionError>;

#[rstest]
#[case::text_contains(tester::assert_selector_text_contains, ["h1", "Foo"], "h1")]
#[case::any_text_contains(tester::assert_any_selector_text_contains, ["h1", "Foo"], "h1")]
#[case::text_same(tester::assert_selector_text_same, ["h1", "Foo"], "h1")]
#[case::any_text_same(tester::assert_any_selector_text_same, ["h1", "Foo"], "h1")]
#[case::text_not_contains(tester::assert_selector_text_not_contains, ["h1", "Foo"], "h1")]
#[case::any_text_not_contains(tester::assert_any_selector_text_not_contains, ["h1", "Foo"], "h1")]
#[case::input_value_same(tester::assert_input_value_same, ["password", "pa$$"], "input[name=\"password\"]")]
#[case::input_value_not_same(tester::assert_input_value_not_same, ["password", "pa$$"], "input[name=\"password\"]")]
fn testCrawlerAssertionOnMissingNode(
    #[case] assertion: CrawlerAssertion,
    #[case] arguments: [&str; 2],
    #[case] selector: &str,
) {
    get_crawler_tester("<html><body><p>Foo", None);
    expect_message(
        assertion(arguments[0], arguments[1], ""),
        &format!("Failed asserting that the Crawler matches selector \"{selector}\"."),
    );
}

#[test]
fn testAssertRouteSameWithParameters() {
    get_request_tester();
    expect_message(
        tester::assert_route_same("homepage", &[("foo", "baz")], ""),
        "Failed asserting that the Request has attribute \"foo\" with value \"baz\".",
    );
}
