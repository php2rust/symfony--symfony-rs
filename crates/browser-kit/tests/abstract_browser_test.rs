//! Port of Symfony\Component\BrowserKit\Tests\AbstractBrowserTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/AbstractBrowserTest.php
//!
//! `HttpBrowserTest` inherits these tests: symfony-browser-kit-http-browser
//! mounts this file too, where `TestClient` is its `TestHttpClient`.

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_browser_kit::{
    AbstractBrowser, Cookie, CookieJar, Error, History, Request, RequestOptions, Response,
};

use crate::test_client::{SetNextResponse, TestClient};
use crate::{assert_equals, assert_same, at, text};

type Browser = AbstractBrowser<TestClient>;

/// `getBrowser()`.
fn get_browser() -> Browser {
    TestClient::browser(&PhpArray::new(), None, None)
}

fn get(client: &mut Browser, uri: &str) {
    client
        .request("GET", uri, RequestOptions::default())
        .unwrap();
}

fn with_server(server: PhpArray) -> RequestOptions {
    RequestOptions {
        server,
        ..RequestOptions::default()
    }
}

/// `$client->getRequest()`.
fn request(client: &Browser) -> &Request {
    client.get_request().unwrap()
}

fn uri(client: &Browser) -> String {
    request(client).get_uri().to_owned()
}

fn server_text(client: &Browser, key: &str) -> Option<String> {
    text(at(request(client).get_server(), key))
}

fn html(content: &str) -> Response {
    Response::new(content, 200, PhpArray::new())
}

fn redirect(status: i64, location: &str) -> Response {
    Response::new("", status, php_array!["Location" => location])
}

/// The parameters, files, server and content of the POST tests.
fn post_options() -> RequestOptions {
    RequestOptions {
        parameters: php_array!["foo" => "bar"],
        files: php_array!["myfile.foo" => "baz"],
        server: php_array!["X_TEST_FOO" => "bazbar"],
        content: Some("foobarbaz".into()),
        change_history: true,
    }
}

fn assert_keeps_post_options(client: &Browser) {
    let request = request(client);
    assert!(
        request.get_parameters().contains_key(&"foo".into()),
        "keeps parameters"
    );
    assert!(
        request.get_files().contains_key(&"myfile.foo".into()),
        "keeps files"
    );
    assert!(
        request.get_server().contains_key(&"X_TEST_FOO".into()),
        "keeps $_SERVER"
    );
    assert_eq!(
        request.get_content().map(ToString::to_string).as_deref(),
        Some("foobarbaz"),
        "keeps content"
    );
}

#[test]
fn testGetHistory() {
    let mut history = History::new();
    history.add(&Request::get("http://example.com/", "GET"));
    let client = TestClient::browser(&PhpArray::new(), Some(history), None);
    assert_eq!(
        client.get_history().current().unwrap().get_uri(),
        "http://example.com/",
        "->getHistory() returns the History"
    );
}

#[test]
fn testGetCookieJar() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(Cookie::new("foo", Some("bar")));
    let mut client = TestClient::browser(&PhpArray::new(), None, Some(cookie_jar));
    assert!(
        client.get_cookie_jar().get("foo", "/", None).is_some(),
        "->getCookieJar() returns the CookieJar"
    );
}

#[test]
fn testGetRequest() {
    let mut client = get_browser();
    get(&mut client, "http://example.com/");
    assert_eq!(
        uri(&client),
        "http://example.com/",
        "->getCrawler() returns the Request of the last request"
    );
}

#[test]
fn testGetRequestNull() {
    let client = get_browser();
    let error = client.get_request().unwrap_err();
    assert!(matches!(error, Error::BadMethodCall(_)));
    assert_eq!(
        error.message(),
        "The \"request()\" method must be called before \"Symfony\\Component\\BrowserKit\\AbstractBrowser::getRequest()\"."
    );
}

#[test]
fn testXmlHttpRequest() {
    let mut client = get_browser();
    client
        .xml_http_request("GET", "http://example.com/", RequestOptions::default())
        .unwrap();
    assert_eq!(
        server_text(&client, "HTTP_X_REQUESTED_WITH").as_deref(),
        Some("XMLHttpRequest")
    );
    assert!(matches!(
        client.get_server_parameter("HTTP_X_REQUESTED_WITH", Value::Bool(false)),
        Value::Bool(false)
    ));
}

#[test]
fn testJsonRequest() {
    let mut client = get_browser();
    client
        .json_request(
            "GET",
            "http://example.com/",
            &php_array!["param" => 1_i64, "float" => 10.0],
            PhpArray::new(),
            true,
        )
        .unwrap();
    assert_eq!(
        server_text(&client, "CONTENT_TYPE").as_deref(),
        Some("application/json")
    );
    assert_eq!(
        server_text(&client, "HTTP_ACCEPT").as_deref(),
        Some("application/json")
    );
    assert!(matches!(
        client.get_server_parameter("CONTENT_TYPE", Value::Bool(false)),
        Value::Bool(false)
    ));
    assert!(matches!(
        client.get_server_parameter("HTTP_ACCEPT", Value::Bool(false)),
        Value::Bool(false)
    ));
    assert_eq!(
        request(&client)
            .get_content()
            .map(ToString::to_string)
            .as_deref(),
        Some(r#"{"param":1,"float":10.0}"#)
    );
}

#[test]
fn testGetRequestWithIpAsHttpHost() {
    let mut client = get_browser();
    client
        .request(
            "GET",
            "https://example.com/foo",
            with_server(php_array!["HTTP_HOST" => "127.0.0.1"]),
        )
        .unwrap();
    assert_eq!(uri(&client), "https://example.com/foo");
    assert_eq!(
        server_text(&client, "HTTP_HOST").as_deref(),
        Some("127.0.0.1")
    );
}

#[test]
fn testGetResponse() {
    let mut client = get_browser();
    client.set_next_response(html("foo"));
    get(&mut client, "http://example.com/");
    assert_eq!(
        *client.get_response().unwrap().get_content(),
        "foo",
        "->getCrawler() returns the Response of the last request"
    );
}

#[test]
fn testGetResponseNull() {
    let client = get_browser();
    let error = client.get_response().unwrap_err();
    assert!(matches!(error, Error::BadMethodCall(_)));
    assert_eq!(
        error.message(),
        "The \"request()\" method must be called before \"Symfony\\Component\\BrowserKit\\AbstractBrowser::getResponse()\"."
    );
}

#[test]
fn testGetResponseWithWrappedContent() {
    let mut client = get_browser();
    client.set_next_response(html("<tr><td>Cell content</td></tr>"));
    client.wrap_content(Some("<table>%s</table>"));
    let crawler = client
        .request("GET", "http://example.com/", RequestOptions::default())
        .unwrap();
    assert!(
        crawler
            .html(None)
            .unwrap()
            .contains("<tr><td>Cell content</td></tr>")
    );
}

#[test]
fn testGetInternalResponseNull() {
    let client = get_browser();
    let error = client.get_internal_response().unwrap_err();
    assert!(matches!(error, Error::BadMethodCall(_)));
    assert_eq!(
        error.message(),
        "The \"request()\" method must be called before \"Symfony\\Component\\BrowserKit\\AbstractBrowser::getInternalResponse()\"."
    );
}

#[test]
fn testGetContent() {
    let json = r#"{"jsonrpc":"2.0","method":"echo","id":7,"params":["Hello World"]}"#;
    let mut client = get_browser();
    client
        .request(
            "POST",
            "http://example.com/jsonrpc",
            RequestOptions {
                content: Some(json.into()),
                ..RequestOptions::default()
            },
        )
        .unwrap();
    assert_eq!(
        request(&client)
            .get_content()
            .map(ToString::to_string)
            .as_deref(),
        Some(json)
    );
}

#[test]
fn testGetCrawler() {
    let mut client = get_browser();
    client.set_next_response(html("foo"));
    let crawler = client
        .request("GET", "http://example.com/", RequestOptions::default())
        .unwrap();
    assert_eq!(
        client.get_crawler().unwrap().html(None).unwrap(),
        crawler.html(None).unwrap(),
        "->getCrawler() returns the Crawler of the last request"
    );
}

#[test]
fn testGetCrawlerNull() {
    let client = get_browser();
    let error = client.get_crawler().unwrap_err();
    assert!(matches!(error, Error::BadMethodCall(_)));
    assert_eq!(
        error.message(),
        "The \"request()\" method must be called before \"Symfony\\Component\\BrowserKit\\AbstractBrowser::getCrawler()\"."
    );
}

#[test]
fn testRequestHttpHeaders() {
    let mut client = get_browser();
    get(&mut client, "/");
    assert_eq!(
        server_text(&client, "HTTP_HOST").as_deref(),
        Some("localhost"),
        "->request() sets the HTTP_HOST header"
    );

    let mut client = get_browser();
    get(&mut client, "http://www.example.com");
    assert_eq!(
        server_text(&client, "HTTP_HOST").as_deref(),
        Some("www.example.com"),
        "->request() sets the HTTP_HOST header"
    );

    get(&mut client, "https://www.example.com");
    assert!(
        matches!(
            at(request(&client).get_server(), "HTTPS"),
            Value::Bool(true)
        ),
        "->request() sets the HTTPS header"
    );

    let mut client = get_browser();
    get(&mut client, "http://www.example.com:8080");
    assert_eq!(
        server_text(&client, "HTTP_HOST").as_deref(),
        Some("www.example.com:8080"),
        "->request() sets the HTTP_HOST header with port"
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "one test, as upstream's")]
fn testRequestURIConversion() {
    let mut client = get_browser();
    get(&mut client, "/foo");
    assert_eq!(
        uri(&client),
        "http://localhost/foo",
        "->request() converts the URI to an absolute one"
    );

    let mut client = get_browser();
    get(&mut client, "http://www.example.com");
    assert_eq!(
        uri(&client),
        "http://www.example.com",
        "->request() does not change absolute URIs"
    );

    let mut client = get_browser();
    get(&mut client, "http://www.example.com/");
    get(&mut client, "/foo");
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo",
        "->request() uses the previous request for relative URLs"
    );

    let mut client = get_browser();
    get(&mut client, "http://www.example.com/foo");
    get(&mut client, "#");
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo#",
        "->request() uses the previous request for #"
    );
    get(&mut client, "#");
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo#",
        "->request() uses the previous request for #"
    );
    get(&mut client, "#foo");
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo#foo",
        "->request() uses the previous request for #"
    );

    let mut client = get_browser();
    get(&mut client, "http://www.example.com/foo?bar=baz#qux");
    get(&mut client, "");
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo?bar=baz",
        "->request() uses the previous request without its fragment for an empty URI"
    );

    for (first, second, expected) in [
        (
            "http://www.example.com/foo/",
            "bar",
            "http://www.example.com/foo/bar",
        ),
        (
            "http://www.example.com/foo/foobar",
            "bar",
            "http://www.example.com/foo/bar",
        ),
        (
            "http://www.example.com/foo/bar:123/baz",
            "qux",
            "http://www.example.com/foo/bar:123/qux",
        ),
        (
            "http://www.example.com/foo/",
            "http",
            "http://www.example.com/foo/http",
        ),
        (
            "http://www.example.com/foo",
            "http/bar",
            "http://www.example.com/http/bar",
        ),
        (
            "http://www.example.com/",
            "http",
            "http://www.example.com/http",
        ),
    ] {
        let mut client = get_browser();
        get(&mut client, first);
        get(&mut client, second);
        assert_eq!(
            uri(&client),
            expected,
            "->request() uses the previous request for relative URLs"
        );
    }

    let mut client = get_browser();
    get(&mut client, "http://www.example.com/foo");
    get(&mut client, "?");
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo?",
        "->request() uses the previous request for ?"
    );
    get(&mut client, "?");
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo?",
        "->request() uses the previous request for ?"
    );
    get(&mut client, "?foo=bar");
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo?foo=bar",
        "->request() uses the previous request for ?"
    );

    for (first, second, expected, message) in [
        (
            "http://www.example.com",
            "bar",
            "http://www.example.com/bar",
            "->request() uses the previous request without path for relative URLs",
        ),
        (
            "http://www.example.com:8080?foo=bar",
            "bar",
            "http://www.example.com:8080/bar",
            "->request() uses the previous request without path for relative URLs",
        ),
        (
            "http://www.example.com#foo",
            "/bar",
            "http://www.example.com/bar",
            "->request() uses the previous request without path for absolute paths",
        ),
        (
            "http://www.example.com/foo/",
            "HTTPS://www.example.org/bar",
            "https://www.example.org/bar",
            "->request() lowercases the scheme of absolute URIs",
        ),
    ] {
        let mut client = get_browser();
        get(&mut client, first);
        get(&mut client, second);
        assert_eq!(uri(&client), expected, "{message}");
    }
}

#[test]
fn testRequestReferer() {
    let mut client = get_browser();
    get(&mut client, "http://www.example.com/foo/foobar");
    get(&mut client, "bar");
    assert_eq!(
        server_text(&client, "HTTP_REFERER").as_deref(),
        Some("http://www.example.com/foo/foobar"),
        "->request() sets the referer"
    );
}

#[test]
fn testRequestRefererCanBeOverridden() {
    let mut client = get_browser();
    get(&mut client, "http://www.example.com/foo/foobar");
    client
        .request(
            "GET",
            "bar",
            with_server(php_array!["HTTP_REFERER" => "xyz"]),
        )
        .unwrap();
    assert_eq!(
        server_text(&client, "HTTP_REFERER").as_deref(),
        Some("xyz"),
        "->request() allows referer to be overridden"
    );
}

/// `provideRefererUris()`.
#[test]
fn testRequestRefererHasNoUserinfoOrFragment() {
    for (name, first, referer) in [
        (
            "user and password",
            "http://user:pass@www.example.com/foo",
            "http://www.example.com/foo",
        ),
        (
            "user",
            "http://user@www.example.com/foo",
            "http://www.example.com/foo",
        ),
        (
            "@ in the password",
            "http://user:p@ss@www.example.com/foo",
            "http://www.example.com/foo",
        ),
        (
            "fragment",
            "http://www.example.com/foo?bar#baz",
            "http://www.example.com/foo?bar",
        ),
        (
            "@ in the path and the query",
            "http://www.example.com/@foo?bar@baz",
            "http://www.example.com/@foo?bar@baz",
        ),
    ] {
        let mut client = get_browser();
        get(&mut client, first);
        get(&mut client, "http://www.example.org/");
        assert_eq!(
            server_text(&client, "HTTP_REFERER").as_deref(),
            Some(referer),
            "{name}"
        );
    }
}

#[test]
fn testFollowRedirectRefererHasNoUserinfo() {
    let mut client = get_browser();
    client.set_next_response(redirect(302, "http://www.example.com/bar"));
    get(&mut client, "http://user:pass@www.example.com/foo");
    assert_eq!(
        server_text(&client, "HTTP_REFERER").as_deref(),
        Some("http://www.example.com/foo")
    );
}

#[test]
fn testHistoryRefererHasNoUserinfo() {
    let mut client = get_browser();
    get(&mut client, "http://user:pass@www.example.com/foo");
    get(&mut client, "http://www.example.org/");
    get(&mut client, "http://www.example.org/bar");

    client.back().unwrap();
    assert_eq!(
        server_text(&client, "HTTP_REFERER").as_deref(),
        Some("http://www.example.com/foo")
    );

    client.reload().unwrap();
    assert_eq!(
        server_text(&client, "HTTP_REFERER").as_deref(),
        Some("http://www.example.com/foo")
    );
}

#[test]
fn testRequestHistory() {
    let mut client = get_browser();
    get(&mut client, "http://www.example.com/foo/foobar");
    get(&mut client, "bar");
    assert_eq!(
        client.get_history().current().unwrap().get_uri(),
        "http://www.example.com/foo/bar",
        "->request() updates the History"
    );
    assert_eq!(
        client.get_history_mut().back().unwrap().get_uri(),
        "http://www.example.com/foo/foobar",
        "->request() updates the History"
    );
}

#[test]
fn testRequestCookies() {
    let mut client = get_browser();
    client.set_next_response(Response::new(
        "<html><a href=\"/foo\">foo</a></html>",
        200,
        php_array!["Set-Cookie" => "foo=bar"],
    ));
    get(&mut client, "http://www.example.com/foo/foobar");
    assert_same(
        &php_array!["foo" => "bar"],
        &client
            .get_cookie_jar()
            .all_values("http://www.example.com/foo/foobar"),
    );
    get(&mut client, "bar");
    assert_same(
        &php_array!["foo" => "bar"],
        &client
            .get_cookie_jar()
            .all_values("http://www.example.com/foo/foobar"),
    );
}

#[test]
fn testRequestSecureCookies() {
    let mut client = get_browser();
    client.set_next_response(Response::new(
        "<html><a href=\"/foo\">foo</a></html>",
        200,
        php_array!["Set-Cookie" => "foo=bar; path=/; secure"],
    ));
    get(&mut client, "https://www.example.com/foo/foobar");
    assert!(
        client
            .get_cookie_jar()
            .get("foo", "/", Some("www.example.com"))
            .unwrap()
            .is_secure()
    );
}

#[test]
fn testClick() {
    let mut client = get_browser();
    client.set_next_response(html("<html><a href=\"/foo\">foo</a></html>"));
    let crawler = client
        .request(
            "GET",
            "http://www.example.com/foo/foobar",
            RequestOptions::default(),
        )
        .unwrap();
    client
        .click(
            crawler.filter("a").unwrap().link("GET").unwrap(),
            PhpArray::new(),
        )
        .unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo",
        "->click() clicks on links"
    );
}

#[test]
fn testClickPreserveHeaders() {
    let mut client = get_browser();
    client.set_next_response(html("<html><a href=\"/foo\">foo</a></html>"));
    let crawler = client
        .request(
            "GET",
            "http://www.example.com/foo/foobar",
            RequestOptions::default(),
        )
        .unwrap();
    client
        .click(
            crawler.filter("a").unwrap().link("GET").unwrap(),
            php_array!["X-Special-Header" => "Special Header Value"],
        )
        .unwrap();
    assert_eq!(
        server_text(&client, "X-Special-Header").as_deref(),
        Some("Special Header Value")
    );
}

#[test]
fn testClickLink() {
    let mut client = get_browser();
    client.set_next_response(html("<html><a href=\"/foo\">foo</a></html>"));
    get(&mut client, "http://www.example.com/foo/foobar");
    client.click_link("foo", PhpArray::new()).unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo",
        "->click() clicks on links"
    );
}

#[test]
fn testClickLinkNotFound() {
    let mut client = get_browser();
    client.set_next_response(html("<html><a href=\"/foo\">foobar</a></html>"));
    get(&mut client, "http://www.example.com/foo/foobar");
    let error = client.click_link("foo", PhpArray::new()).unwrap_err();
    assert_eq!(error.class(), "InvalidArgumentException");
}

#[test]
fn testClickLinkPreserveHeaders() {
    let mut client = get_browser();
    client.set_next_response(html("<html><a href=\"/foo\">foo</a></html>"));
    get(&mut client, "http://www.example.com/foo/foobar");
    client
        .click_link(
            "foo",
            php_array!["X-Special-Header" => "Special Header Value"],
        )
        .unwrap();
    assert_eq!(
        server_text(&client, "X-Special-Header").as_deref(),
        Some("Special Header Value")
    );
}

const FORM: &str = "<html><form action=\"/foo\"><input type=\"submit\" /></form></html>";

#[test]
fn testClickForm() {
    let mut client = get_browser();
    client.set_next_response(html(FORM));
    let crawler = client
        .request(
            "GET",
            "http://www.example.com/foo/foobar",
            RequestOptions::default(),
        )
        .unwrap();
    client
        .click(
            crawler.filter("input").unwrap().form(None, None).unwrap(),
            PhpArray::new(),
        )
        .unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo",
        "->click() Form submit forms"
    );
}

#[test]
fn testClickFormPreserveHeaders() {
    let mut client = get_browser();
    client.set_next_response(html(FORM));
    let crawler = client
        .request(
            "GET",
            "http://www.example.com/foo/foobar",
            RequestOptions::default(),
        )
        .unwrap();
    client
        .click(
            crawler.filter("input").unwrap().form(None, None).unwrap(),
            php_array!["X-Special-Header" => "Special Header Value"],
        )
        .unwrap();
    assert_eq!(
        server_text(&client, "X-Special-Header").as_deref(),
        Some("Special Header Value")
    );
}

#[test]
fn testSubmit() {
    let mut client = get_browser();
    client.set_next_response(html(FORM));
    let crawler = client
        .request(
            "GET",
            "http://www.example.com/foo/foobar",
            RequestOptions::default(),
        )
        .unwrap();
    client
        .submit(
            crawler.filter("input").unwrap().form(None, None).unwrap(),
            &PhpArray::new(),
            PhpArray::new(),
        )
        .unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo",
        "->submit() submit forms"
    );
}

#[test]
fn testSubmitForm() {
    let mut client = get_browser();
    client.set_next_response(html("<html><form name=\"signup\" action=\"/foo\"><input type=\"text\" name=\"username\" value=\"the username\" /><input type=\"password\" name=\"password\" value=\"the password\" /><input type=\"submit\" value=\"Register\" /></form></html>"));
    get(&mut client, "http://www.example.com/foo/foobar");
    client
        .submit_form(
            "Register",
            &php_array!["username" => "new username", "password" => "new password"],
            "PUT",
            php_array!["HTTP_USER_AGENT" => "Symfony User Agent"],
        )
        .unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo",
        "->submitForm() submit forms"
    );
    assert_eq!(
        request(&client).get_method(),
        "PUT",
        "->submitForm() allows to change the method"
    );
    assert_eq!(
        text(at(request(&client).get_parameters(), "username")).as_deref(),
        Some("new username")
    );
    assert_eq!(
        text(at(request(&client).get_parameters(), "password")).as_deref(),
        Some("new password")
    );
    assert_eq!(
        server_text(&client, "HTTP_USER_AGENT").as_deref(),
        Some("Symfony User Agent")
    );
}

#[test]
fn testSubmitFormNotFound() {
    let mut client = get_browser();
    client.set_next_response(html(FORM));
    get(&mut client, "http://www.example.com/foo/foobar");
    let error = client
        .submit_form(
            "Register",
            &php_array!["username" => "username", "password" => "password"],
            "POST",
            PhpArray::new(),
        )
        .unwrap_err();
    assert_eq!(
        error,
        Error::InvalidArgument(
            "There is no button with \"Register\" as its content, id, value or name.".to_owned()
        )
    );
}

#[test]
fn testSubmitPreserveAuth() {
    let mut client = TestClient::browser(
        &php_array!["PHP_AUTH_USER" => "foo", "PHP_AUTH_PW" => "bar"],
        None,
        None,
    );
    client.set_next_response(html(FORM));
    let crawler = client
        .request(
            "GET",
            "http://www.example.com/foo/foobar",
            RequestOptions::default(),
        )
        .unwrap();
    assert_eq!(
        server_text(&client, "PHP_AUTH_USER").as_deref(),
        Some("foo")
    );
    assert_eq!(server_text(&client, "PHP_AUTH_PW").as_deref(), Some("bar"));

    client
        .submit(
            crawler.filter("input").unwrap().form(None, None).unwrap(),
            &PhpArray::new(),
            PhpArray::new(),
        )
        .unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo",
        "->submit() submit forms"
    );
    assert_eq!(
        server_text(&client, "PHP_AUTH_USER").as_deref(),
        Some("foo")
    );
    assert_eq!(server_text(&client, "PHP_AUTH_PW").as_deref(), Some("bar"));
}

#[test]
fn testSubmitPassthroughHeaders() {
    let mut client = get_browser();
    client.set_next_response(html(FORM));
    let crawler = client
        .request(
            "GET",
            "http://www.example.com/foo/foobar",
            RequestOptions::default(),
        )
        .unwrap();
    client
        .submit(
            crawler.filter("input").unwrap().form(None, None).unwrap(),
            &PhpArray::new(),
            php_array!["Accept-Language" => "de"],
        )
        .unwrap();
    assert_eq!(
        server_text(&client, "Accept-Language").as_deref(),
        Some("de")
    );
}

#[test]
fn testFollowRedirect() {
    let mut client = get_browser();
    client.follow_redirects(false);
    get(&mut client, "http://www.example.com/foo/foobar");
    assert!(
        matches!(client.follow_redirect(), Err(Error::Logic(_))),
        "->followRedirect() throws a \\LogicException if the request was not redirected"
    );

    client.set_next_response(redirect(302, "http://www.example.com/redirected"));
    get(&mut client, "http://www.example.com/foo/foobar");
    client.follow_redirect().unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/redirected",
        "->followRedirect() follows a redirect if any"
    );

    let mut client = get_browser();
    client.set_next_response(redirect(302, "http://www.example.com/redirected"));
    get(&mut client, "http://www.example.com/foo/foobar");
    assert_eq!(
        uri(&client),
        "http://www.example.com/redirected",
        "->followRedirect() automatically follows redirects if followRedirects is true"
    );

    let mut client = get_browser();
    client.set_next_response(redirect(201, "http://www.example.com/redirected"));
    get(&mut client, "http://www.example.com/foo/foobar");
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo/foobar",
        "->followRedirect() does not follow redirect if HTTP Code is not 30x"
    );

    let mut client = get_browser();
    client.set_next_response(redirect(201, "http://www.example.com/redirected"));
    client.follow_redirects(false);
    get(&mut client, "http://www.example.com/foo/foobar");
    assert!(
        matches!(client.follow_redirect(), Err(Error::Logic(_))),
        "->followRedirect() throws a \\LogicException if the request did not respond with 30x HTTP Code"
    );
}

#[test]
fn testFollowRelativeRedirect() {
    let mut client = get_browser();
    client.set_next_response(redirect(302, "/redirected"));
    get(&mut client, "http://www.example.com/foo/foobar");
    assert_eq!(
        uri(&client),
        "http://www.example.com/redirected",
        "->followRedirect() follows a redirect if any"
    );

    let mut client = get_browser();
    client.set_next_response(redirect(302, "/redirected:1234"));
    get(&mut client, "http://www.example.com/foo/foobar");
    assert_eq!(
        uri(&client),
        "http://www.example.com/redirected:1234",
        "->followRedirect() follows relative urls"
    );
}

#[test]
fn testFollowRedirectWithMaxRedirects() {
    let mut client = get_browser();
    client.set_max_redirects(1);
    client.set_next_response(redirect(302, "http://www.example.com/redirected"));
    get(&mut client, "http://www.example.com/foo/foobar");
    assert_eq!(
        uri(&client),
        "http://www.example.com/redirected",
        "->followRedirect() follows a redirect if any"
    );

    client.set_next_response(redirect(302, "http://www.example.com/redirected2"));
    assert!(
        matches!(client.follow_redirect(), Err(Error::Logic(_))),
        "->followRedirect() throws a \\LogicException if the request was redirected and limit of redirections was reached"
    );

    client.set_next_response(redirect(302, "http://www.example.com/redirected"));
    get(&mut client, "http://www.example.com/foo/foobar");
    assert_eq!(
        uri(&client),
        "http://www.example.com/redirected",
        "->followRedirect() follows a redirect if any"
    );

    client.set_next_response(redirect(302, "/redirected"));
    get(&mut client, "http://www.example.com/foo/foobar");
    assert_eq!(
        uri(&client),
        "http://www.example.com/redirected",
        "->followRedirect() follows relative URLs"
    );

    let mut client = get_browser();
    client.set_next_response(redirect(302, "//www.example.org/"));
    get(&mut client, "https://www.example.com/");
    assert_eq!(
        uri(&client),
        "https://www.example.org/",
        "->followRedirect() follows protocol-relative URLs"
    );

    let mut client = get_browser();
    client.set_next_response(redirect(302, "http://www.example.com/redirected"));
    client
        .request(
            "POST",
            "http://www.example.com/foo/foobar",
            RequestOptions {
                parameters: php_array!["name" => "bar"],
                ..RequestOptions::default()
            },
        )
        .unwrap();
    assert_eq!(
        request(&client).get_method(),
        "GET",
        "->followRedirect() uses a GET for 302"
    );
    assert_same(&PhpArray::new(), request(&client).get_parameters());
}

#[test]
fn testFollowRedirectWithCookies() {
    let mut client = get_browser();
    client.follow_redirects(false);
    client.set_next_response(Response::new(
        "",
        302,
        php_array!["Location" => "http://www.example.com/redirected", "Set-Cookie" => "foo=bar"],
    ));
    get(&mut client, "http://www.example.com/");
    assert_same(&PhpArray::new(), request(&client).get_cookies());
    client.follow_redirect().unwrap();
    assert_same(&php_array!["foo" => "bar"], request(&client).get_cookies());
}

#[test]
fn testFollowRedirectWithHeaders() {
    let mut headers = php_array![
        "HTTP_HOST" => "www.example.com",
        "HTTP_USER_AGENT" => "Symfony BrowserKit",
        "CONTENT_TYPE" => "application/vnd.custom+xml",
        "HTTPS" => false,
    ];
    let mut client = get_browser();
    client.follow_redirects(false);
    client.set_next_response(redirect(302, "http://www.example.com/redirected"));
    client
        .request(
            "GET",
            "http://www.example.com/",
            with_server(php_array!["CONTENT_TYPE" => "application/vnd.custom+xml"]),
        )
        .unwrap();
    assert_equals(&headers, request(&client).get_server());

    client.follow_redirect().unwrap();
    headers.insert("HTTP_REFERER", "http://www.example.com/".into());
    assert_equals(&headers, request(&client).get_server());
}

#[test]
fn testFollowRedirectWithPort() {
    let headers = php_array![
        "HTTP_HOST" => "www.example.com:8080",
        "HTTP_USER_AGENT" => "Symfony BrowserKit",
        "HTTPS" => false,
        "HTTP_REFERER" => "http://www.example.com:8080/",
    ];
    let mut client = get_browser();
    client.set_next_response(redirect(302, "http://www.example.com:8080/redirected"));
    get(&mut client, "http://www.example.com:8080/");
    assert_equals(&headers, request(&client).get_server());
}

#[test]
fn testIsFollowingRedirects() {
    let mut client = get_browser();
    assert!(
        client.is_following_redirects(),
        "->getFollowRedirects() returns default value"
    );
    client.follow_redirects(false);
    assert!(
        !client.is_following_redirects(),
        "->getFollowRedirects() returns assigned value"
    );
}

#[test]
fn testGetMaxRedirects() {
    let mut client = get_browser();
    assert_eq!(
        client.get_max_redirects(),
        -1,
        "->getMaxRedirects() returns default value"
    );
    client.set_max_redirects(3);
    assert_eq!(
        client.get_max_redirects(),
        3,
        "->getMaxRedirects() returns assigned value"
    );
}

#[test]
fn testFollowRedirectWithPostMethod() {
    let mut client = get_browser();
    client.set_next_response(redirect(307, "http://www.example.com/redirected"));
    client
        .request("POST", "http://www.example.com/foo/foobar", post_options())
        .unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/redirected",
        "->followRedirect() follows a redirect with POST method"
    );
    assert_keeps_post_options(&client);
    assert_eq!(
        request(&client).get_method(),
        "POST",
        "->followRedirect() keeps request method"
    );
}

#[test]
fn testFollowRedirectDropPostMethod() {
    let mut client = get_browser();
    for code in [301, 302, 303] {
        client.set_next_response(redirect(code, "http://www.example.com/redirected"));
        client
            .request("POST", "http://www.example.com/foo/foobar", post_options())
            .unwrap();
        assert_eq!(uri(&client), "http://www.example.com/redirected", "{code}");
        assert_same(&PhpArray::new(), request(&client).get_parameters());
        assert_same(&PhpArray::new(), request(&client).get_files());
        assert!(
            request(&client)
                .get_server()
                .contains_key(&"X_TEST_FOO".into()),
            "{code}"
        );
        assert!(request(&client).get_content().is_none(), "{code}");
        assert_eq!(request(&client).get_method(), "GET", "{code}");
    }
}

#[test]
fn testFollowRedirectWithMixedCaseScheme() {
    let mut client = get_browser();
    client.set_next_response(redirect(301, "Https://www.example.org/"));
    get(&mut client, "http://www.example.com/");
    assert_eq!(uri(&client), "https://www.example.org/");
    assert_eq!(
        request(&client).get_server().get(&"HTTPS".into()),
        Some(&Value::Bool(true))
    );
}

/// `provideRedirectsAndCredentials()`.
#[test]
fn testFollowRedirectDropsCredentialsWhenTheOriginChanges() {
    for (name, location, keeps_credentials) in [
        ("same origin", "http://www.example.com/redirected", true),
        ("relative path", "redirected", true),
        ("absolute path", "/redirected", true),
        ("other host", "http://www.example.org/redirected", false),
        ("other scheme", "https://www.example.com/redirected", false),
        (
            "other port",
            "http://www.example.com:8080/redirected",
            false,
        ),
        ("protocol-relative", "//www.example.org/redirected", false),
    ] {
        let mut client = get_browser();
        client.set_next_response(redirect(302, location));
        client
            .request(
                "GET",
                "http://www.example.com/foo/",
                with_server(
                    php_array!["HTTP_Authorization" => "Bearer foo", "HTTP_COOKIE" => "foo=bar"],
                ),
            )
            .unwrap();
        for (key, value) in [
            ("HTTP_Authorization", "Bearer foo"),
            ("HTTP_COOKIE", "foo=bar"),
        ] {
            assert_eq!(
                server_text(&client, key).as_deref(),
                keeps_credentials.then_some(value),
                "{name}: {key}"
            );
        }
    }
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's provider rows")]
fn testFollowMetaRefresh() {
    for (content, expected_ending_url, follow_meta_refresh) in [
        (
            "<html><head><meta http-equiv=\"Refresh\" content=\"4\" /><meta http-equiv=\"refresh\" content=\"0; URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL='http://www.example.com/redirected'\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content='0;URL=\"http://www.example.com/redirected\"'/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0; URL = http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL= http://www.example.com/redirected  \"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;url=http://www.example.com/redirected  \"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><noscript><meta http-equiv=\"refresh\" content=\"0;URL=http://www.example.com/redirected\"/></noscript></head></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        // Non-zero timeout should not result in a redirect.
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"4; URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/foo/foobar",
            true,
        ),
        (
            "<html><body></body></html>",
            "http://www.example.com/foo/foobar",
            true,
        ),
        // Invalid meta tag placement should not result in a redirect.
        (
            "<html><body><meta http-equiv=\"refresh\" content=\"0;url=http://www.example.com/redirected\"/></body></html>",
            "http://www.example.com/foo/foobar",
            true,
        ),
        // Valid meta refresh should not be followed if disabled.
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/foo/foobar",
            false,
        ),
        // The URL parser removes tabs and newlines, and trims C0 controls and spaces.
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL=http://www.example.com/redi\trected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL=http://www.example.com/redi\nrected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL='http://www.example.com/redi\nrected'\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL='http://www.example.com/\r\n\tredirected'\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL=' http://www.example.com/redirected'\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL=http://www.example.com/redirected\x0C\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0,URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0 URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;'http://www.example.com/redirected'\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"00;URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0.5;URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\".5;URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        // A javascript: URL is never followed.
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL=JavaScript:alert(1)\"/></head></html>",
            "http://www.example.com/foo/foobar",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL=javascript:alert(1)\"/><meta http-equiv=\"refresh\" content=\"0;URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/redirected",
            true,
        ),
        // Vertical tabs are not ASCII whitespace.
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"\x0B0;URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/foo/foobar",
            true,
        ),
        // A refresh without URL reloads the page, which is not followed.
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0\"/></head></html>",
            "http://www.example.com/foo/foobar",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"0; URL=\"/></head></html>",
            "http://www.example.com/foo/foobar",
            true,
        ),
        (
            "<html><head><meta http-equiv=\"refresh\" content=\"4; URL=http://www.example.com/foo\"/><meta http-equiv=\"refresh\" content=\"0; URL=http://www.example.com/redirected\"/></head></html>",
            "http://www.example.com/foo/foobar",
            true,
        ),
    ] {
        let mut client = get_browser();
        client.follow_meta_refresh(follow_meta_refresh);
        client.set_next_response(html(content));
        get(&mut client, "http://www.example.com/foo/foobar");
        assert_eq!(uri(&client), expected_ending_url, "{content}");
    }
}

#[test]
fn testBack() {
    let mut client = get_browser();
    client
        .request("GET", "http://www.example.com/foo/foobar", post_options())
        .unwrap();
    get(&mut client, "http://www.example.com/foo");
    client.back().unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo/foobar",
        "->back() goes back in the history"
    );
    assert_keeps_post_options(&client);
    assert!(client.get_history().is_first_page());
    assert!(!client.get_history().is_last_page());
}

#[test]
fn testForward() {
    let mut client = get_browser();
    get(&mut client, "http://www.example.com/foo/foobar");
    client
        .request("GET", "http://www.example.com/foo", post_options())
        .unwrap();
    client.back().unwrap();
    client.forward().unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo",
        "->forward() goes forward in the history"
    );
    assert_keeps_post_options(&client);
}

#[test]
fn testBackAndFrowardWithRedirects() {
    let mut client = get_browser();
    get(&mut client, "http://www.example.com/foo");
    client.set_next_response(redirect(301, "http://www.example.com/redirected"));
    get(&mut client, "http://www.example.com/bar");
    assert_eq!(
        uri(&client),
        "http://www.example.com/redirected",
        "client followed redirect"
    );

    client.back().unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo",
        "->back() goes back in the history skipping redirects"
    );

    client.forward().unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/redirected",
        "->forward() goes forward in the history skipping redirects"
    );

    assert!(client.get_history().is_last_page());
    assert!(!client.get_history().is_first_page());
}

#[test]
fn testReload() {
    let mut client = get_browser();
    client
        .request("GET", "http://www.example.com/foo/foobar", post_options())
        .unwrap();
    client.reload().unwrap();
    assert_eq!(
        uri(&client),
        "http://www.example.com/foo/foobar",
        "->reload() reloads the current page"
    );
    assert_keeps_post_options(&client);
}

#[test]
fn testRestart() {
    let mut client = get_browser();
    get(&mut client, "http://www.example.com/foo/foobar");
    client.restart();
    assert!(
        client.get_history().is_empty(),
        "->restart() clears the history"
    );
    assert!(
        client.get_cookie_jar().all().is_empty(),
        "->restart() clears the cookies"
    );
}

#[test]
fn testGetServerParameter() {
    let client = get_browser();
    assert_eq!(
        text(&client.get_server_parameter("HTTP_HOST", "".into())).as_deref(),
        Some("")
    );
    assert_eq!(
        text(&client.get_server_parameter("HTTP_USER_AGENT", "".into())).as_deref(),
        Some("Symfony BrowserKit")
    );
    assert_eq!(
        text(&client.get_server_parameter("testkey", "testvalue".into())).as_deref(),
        Some("testvalue")
    );
}

#[test]
fn testSetServerParameter() {
    let mut client = get_browser();
    assert_eq!(
        text(&client.get_server_parameter("HTTP_HOST", "".into())).as_deref(),
        Some("")
    );
    assert_eq!(
        text(&client.get_server_parameter("HTTP_USER_AGENT", "".into())).as_deref(),
        Some("Symfony BrowserKit")
    );

    client.set_server_parameter("HTTP_HOST", "testhost");
    assert_eq!(
        text(&client.get_server_parameter("HTTP_HOST", "".into())).as_deref(),
        Some("testhost")
    );

    client.set_server_parameter("HTTP_USER_AGENT", "testua");
    assert_eq!(
        text(&client.get_server_parameter("HTTP_USER_AGENT", "".into())).as_deref(),
        Some("testua")
    );
}

#[test]
fn testSetServerParameterInRequest() {
    let mut client = get_browser();
    assert_eq!(
        text(&client.get_server_parameter("HTTP_HOST", "".into())).as_deref(),
        Some("")
    );
    assert_eq!(
        text(&client.get_server_parameter("HTTP_USER_AGENT", "".into())).as_deref(),
        Some("Symfony BrowserKit")
    );

    client
        .request(
            "GET",
            "https://www.example.com/https/www.example.com",
            with_server(php_array![
                "HTTP_HOST" => "testhost",
                "HTTP_USER_AGENT" => "testua",
                "HTTPS" => false,
                "NEW_SERVER_KEY" => "new-server-key-value",
            ]),
        )
        .unwrap();

    assert_eq!(
        text(&client.get_server_parameter("HTTP_HOST", "".into())).as_deref(),
        Some("")
    );
    assert_eq!(
        text(&client.get_server_parameter("HTTP_USER_AGENT", "".into())).as_deref(),
        Some("Symfony BrowserKit")
    );

    assert_eq!(
        uri(&client),
        "https://www.example.com/https/www.example.com"
    );

    assert_eq!(
        server_text(&client, "HTTP_USER_AGENT").as_deref(),
        Some("testua")
    );
    assert_eq!(
        server_text(&client, "HTTP_HOST").as_deref(),
        Some("testhost")
    );
    assert_eq!(
        server_text(&client, "NEW_SERVER_KEY").as_deref(),
        Some("new-server-key-value")
    );
    assert!(matches!(
        at(request(&client).get_server(), "HTTPS"),
        Value::Bool(true)
    ));
}

#[test]
fn testRequestWithRelativeUri() {
    let mut client = get_browser();
    client
        .request(
            "GET",
            "/",
            with_server(php_array!["HTTP_HOST" => "testhost", "HTTPS" => true]),
        )
        .unwrap();
    assert_eq!(uri(&client), "https://testhost/");

    client
        .request(
            "GET",
            "https://www.example.com/",
            with_server(php_array!["HTTP_HOST" => "testhost", "HTTPS" => false]),
        )
        .unwrap();
    assert_eq!(uri(&client), "https://www.example.com/");
}

#[test]
fn testInternalRequest() {
    let mut client = get_browser();
    client
        .request(
            "GET",
            "https://www.example.com/https/www.example.com",
            with_server(php_array![
                "HTTP_HOST" => "testhost",
                "HTTP_USER_AGENT" => "testua",
                "HTTPS" => false,
                "NEW_SERVER_KEY" => "new-server-key-value",
            ]),
        )
        .unwrap();
    assert!(client.get_internal_request().is_ok());
}

#[test]
fn testInternalRequestNull() {
    let client = get_browser();
    let error = client.get_internal_request().unwrap_err();
    assert!(matches!(error, Error::BadMethodCall(_)));
    assert_eq!(
        error.message(),
        "The \"request()\" method must be called before \"Symfony\\Component\\BrowserKit\\AbstractBrowser::getInternalRequest()\"."
    );
}

#[test]
fn testHistoryWithParametersAndNoSlash() {
    let mut client = get_browser();
    get(&mut client, "https://www.example.com?the=value");
    get(&mut client, "/path/?parameter=value");
    assert_eq!(
        uri(&client),
        "https://www.example.com/path/?parameter=value",
        "->request() history provides proper base."
    );
}

#[test]
fn testFollowRedirectWithoutRequest() {
    let mut browser = get_browser();
    let error = browser.follow_redirect().unwrap_err();
    assert!(matches!(error, Error::Logic(_)));
    assert_eq!(error.message(), "The request was not redirected.");
}

#[test]
fn testXmlHttpRequestKeepsTheServerParameters() {
    let mut client = TestClient::browser(&php_array!["HTTP_X_REQUESTED_WITH" => "foo"], None, None);
    client
        .xml_http_request("GET", "http://example.com/", RequestOptions::default())
        .unwrap();
    assert_eq!(
        server_text(&client, "HTTP_X_REQUESTED_WITH").as_deref(),
        Some("XMLHttpRequest")
    );

    get(&mut client, "http://example.com/");
    assert_eq!(
        server_text(&client, "HTTP_X_REQUESTED_WITH").as_deref(),
        Some("foo")
    );
}

#[test]
fn testJsonRequestKeepsTheServerParameters() {
    let mut client = TestClient::browser(
        &php_array!["CONTENT_TYPE" => "application/ld+json", "HTTP_ACCEPT" => "application/ld+json"],
        None,
        None,
    );
    client
        .json_request(
            "POST",
            "http://example.com/",
            &PhpArray::new(),
            PhpArray::new(),
            true,
        )
        .unwrap();
    for key in ["CONTENT_TYPE", "HTTP_ACCEPT"] {
        assert_eq!(
            server_text(&client, key).as_deref(),
            Some("application/json"),
            "{key}"
        );
    }

    client
        .request("POST", "http://example.com/", RequestOptions::default())
        .unwrap();
    for key in ["CONTENT_TYPE", "HTTP_ACCEPT"] {
        assert_eq!(
            server_text(&client, key).as_deref(),
            Some("application/ld+json"),
            "{key}"
        );
    }
}

/// `provideRelativeUris()`.
const RELATIVE_URIS: [(&str, &str); 21] = [
    ("file:name", "http://www.example.com/foo/bar/file:name"),
    ("../qux", "http://www.example.com/foo/qux"),
    ("../../qux?c=2#d", "http://www.example.com/qux?c=2#d"),
    ("../../../../qux", "http://www.example.com/qux"),
    ("./qux", "http://www.example.com/foo/bar/qux"),
    ("qux/../quux", "http://www.example.com/foo/bar/quux"),
    (".", "http://www.example.com/foo/bar/"),
    ("..", "http://www.example.com/foo/"),
    ("../", "http://www.example.com/foo/"),
    ("qux/..?c=2", "http://www.example.com/foo/bar/?c=2"),
    ("qux.", "http://www.example.com/foo/bar/qux."),
    (
        "qux?c=/../d#/./e",
        "http://www.example.com/foo/bar/qux?c=/../d#/./e",
    ),
    ("0", "http://www.example.com/foo/bar/0"),
    ("#c", "http://www.example.com/foo/bar/baz?a=1#c"),
    ("/qux/../quux", "http://www.example.com/quux"),
    ("/../qux/./", "http://www.example.com/qux/"),
    ("//", "http://www.example.com//"),
    ("/foo/bar:123/baz", "http://www.example.com/foo/bar:123/baz"),
    ("/foo:65536/x", "http://www.example.com/foo:65536/x"),
    (
        "qux/quux:65536/corge",
        "http://www.example.com/foo/bar/qux/quux:65536/corge",
    ),
    (
        "qux%3Aquux:corge",
        "http://www.example.com/foo/bar/qux%3Aquux:corge",
    ),
];

#[test]
fn testRequestURIConversionResolvesRelativeUris() {
    for (relative, expected) in RELATIVE_URIS {
        let mut client = get_browser();
        get(&mut client, "http://www.example.com/foo/bar/baz?a=1#b");
        get(&mut client, relative);
        assert_eq!(uri(&client), expected, "{relative}");
    }
}

#[test]
fn testFollowRedirectResolvesRelativeUris() {
    for (relative, expected) in RELATIVE_URIS {
        let mut client = get_browser();
        client.follow_redirects(true);
        client.set_next_response(redirect(302, relative));
        get(&mut client, "http://www.example.com/foo/bar/baz?a=1#b");
        assert_eq!(uri(&client), expected, "{relative}");
    }
}

#[test]
fn testRedirectToGetDropsRequestBodyHeaders() {
    let mut client = TestClient::browser(
        &php_array!["CONTENT_TYPE" => "application/json"],
        None,
        None,
    );
    client.follow_redirects(false);
    client.set_next_response(redirect(303, "/target"));
    client
        .json_request(
            "POST",
            "/start",
            &php_array!["id" => 1_i64],
            php_array!["CONTENT_LENGTH" => "8", "HTTP_CONTENT_ENCODING" => "identity"],
            true,
        )
        .unwrap();

    client.set_next_response(redirect(302, "/end"));
    client.follow_redirect().unwrap();
    let server = request(&client).get_server();
    for key in ["CONTENT_TYPE", "CONTENT_LENGTH", "HTTP_CONTENT_ENCODING"] {
        assert!(!server.contains_key(&key.into()), "{key}");
    }
    assert_eq!(
        server_text(&client, "HTTP_ACCEPT").as_deref(),
        Some("application/json")
    );

    client.follow_redirect().unwrap();
    assert!(
        !request(&client)
            .get_server()
            .contains_key(&"CONTENT_TYPE".into())
    );
}

/// `provideRedirectsAndReferers()`.
#[test]
fn testFollowRedirectTrimsTheRefererWhenTheOriginChanges() {
    for (name, location, referer) in [
        (
            "same origin",
            "/redirected",
            Some("https://www.example.com/foo?token=bar"),
        ),
        (
            "other host",
            "https://www.example.org/redirected",
            Some("https://www.example.com/"),
        ),
        (
            "other port",
            "https://www.example.com:8443/redirected",
            Some("https://www.example.com/"),
        ),
        ("https to http", "http://www.example.com/redirected", None),
    ] {
        let mut client = get_browser();
        get(&mut client, "https://www.example.com/foo?token=bar");
        client.set_next_response(redirect(302, location));
        get(&mut client, "https://www.example.com/foo/");
        assert_eq!(
            server_text(&client, "HTTP_REFERER").as_deref(),
            referer,
            "{name}"
        );
    }
}

#[test]
fn testFollowRedirectTrimsTheRefererOfTheRedirectingUrl() {
    let mut client = get_browser();
    client.set_next_response(redirect(302, "https://www.example.org/redirected"));
    get(&mut client, "https://www.example.com/foo?token=bar");
    assert_eq!(
        server_text(&client, "HTTP_REFERER").as_deref(),
        Some("https://www.example.com/")
    );
}

#[test]
fn testFollowRedirectKeepsTheRefererSetByTheUser() {
    let mut client = get_browser();
    client.set_next_response(redirect(302, "http://www.example.org/redirected"));
    client
        .request(
            "GET",
            "https://www.example.com/foo/",
            with_server(php_array!["HTTP_REFERER" => "https://www.example.com/foo?token=bar"]),
        )
        .unwrap();
    assert_eq!(
        server_text(&client, "HTTP_REFERER").as_deref(),
        Some("https://www.example.com/foo?token=bar")
    );
}

#[test]
fn testFollowRedirectPreservesHead() {
    let mut client = get_browser();
    for code in [301, 302, 303] {
        client.set_next_response(redirect(code, "/target"));
        client
            .request("HEAD", "/start", RequestOptions::default())
            .unwrap();
        assert_eq!(request(&client).get_method(), "HEAD", "{code}");
    }
}

#[test]
fn testFollowRedirectWithPutMethod() {
    let mut client = get_browser();
    for (code, method, content) in [
        (301, "PUT", Some("payload")),
        (302, "PUT", Some("payload")),
        (303, "GET", None),
    ] {
        client.set_next_response(redirect(code, "/target"));
        client
            .request(
                "PUT",
                "/start",
                RequestOptions {
                    content: Some("payload".into()),
                    ..RequestOptions::default()
                },
            )
            .unwrap();
        let request = request(&client);
        assert_eq!(request.get_method(), method, "{code}");
        assert_eq!(
            request.get_content().map(ToString::to_string).as_deref(),
            content,
            "{code}"
        );
    }
}

/// `provideStatusCodesForMetaRefresh()`.
#[test]
fn testFollowMetaRefreshDropsPostMethod() {
    for status_code in [200, 307] {
        let mut client = get_browser();
        client.follow_meta_refresh(true);
        client.set_next_response(Response::new(
            "<html><head><meta http-equiv=\"refresh\" content=\"0;URL=http://www.example.org/redirected\"/></head></html>",
            status_code,
            PhpArray::new(),
        ));
        client
            .request(
                "POST",
                "http://www.example.com/foo/foobar",
                RequestOptions {
                    server: PhpArray::new(),
                    ..post_options()
                },
            )
            .unwrap();

        assert_eq!(uri(&client), "http://www.example.org/redirected");
        let request = request(&client);
        assert_eq!(request.get_method(), "GET", "{status_code}");
        assert!(request.get_parameters().is_empty(), "{status_code}");
        assert!(request.get_files().is_empty(), "{status_code}");
        assert!(
            request
                .get_content()
                .is_none_or(|content| content.as_bytes().is_empty()),
            "{status_code}"
        );
    }
}

#[test]
fn testFollowMetaRefreshTrimsTheRefererWhenTheOriginChanges() {
    let mut client = get_browser();
    client.follow_meta_refresh(true);
    get(&mut client, "https://www.example.com/foo?token=bar");
    client.set_next_response(html(
        "<html><head><meta http-equiv=\"refresh\" content=\"0;URL=https://www.example.org/redirected\"/></head></html>",
    ));
    get(&mut client, "https://www.example.com/foo/");

    assert_eq!(uri(&client), "https://www.example.org/redirected");
    assert_eq!(
        server_text(&client, "HTTP_REFERER").as_deref(),
        Some("https://www.example.com/")
    );
}
