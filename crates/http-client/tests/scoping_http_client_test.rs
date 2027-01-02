//! Port of Symfony\Component\HttpClient\Tests\ScopingHttpClientTest.php.
//!
//! Upstream: symfony/http-client Tests/ScopingHttpClientTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_client::retry::GenericRetryStrategy;
use php2rs_rustfony_http_client::retry::generic_retry_strategy::default_retry_status_codes;
use php2rs_rustfony_http_client::scoping_http_client::ScopingHttpClient;
use php2rs_rustfony_http_client::{
    FactoryItem, HttpClientInterface, MockHttpClient, MockResponse, Response, ResponseFactory,
    RetryableHttpClient,
};
use rstest::rstest;

use crate::php::{assoc, at, s, strings};
use crate::recorder::{header, plus, recorder, sent_header};
use crate::shutdown_clients::client_forwards_the_shutdown_flag;

fn mock() -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::None)
}

fn requested(response: Response) -> PhpArray {
    let mock: Arc<MockResponse> = response
        .into_any()
        .downcast()
        .unwrap_or_else(|_| panic!("a MockResponse"));
    mock.get_request_options()
}

fn text(value: &Value) -> String {
    value
        .as_string()
        .map_or_else(String::new, ToString::to_string)
}

#[test]
fn testRelativeUrl() {
    let client = ScopingHttpClient::new(mock(), Vec::new(), None).unwrap();

    let e = client.request("GET", b"/foo", PhpArray::new()).unwrap_err();
    assert!(e.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException"));
}

#[test]
fn testRelativeUrlWithDefaultRegexp() {
    let options = assoc([
        ("base_uri", s("http://example.com")),
        ("query", Value::Array(assoc([("a", s("b"))]))),
    ]);
    let client = ScopingHttpClient::new(
        mock(),
        vec![(".*".to_owned(), options)],
        Some(".*".to_owned()),
    )
    .unwrap();

    let response = client.request("GET", b"/foo?f=g", PhpArray::new()).unwrap();
    assert_eq!(
        "http://example.com/foo?f=g&a=b",
        text(&response.get_info(Some("url")))
    );
}

fn matching_options() -> Vec<(String, PhpArray)> {
    vec![
        (".*/foo-bar".to_owned(), assoc([("case", Value::Int(1))])),
        (".*".to_owned(), assoc([("case", Value::Int(2))])),
    ]
}

fn matching_url(regexp: &str, url: &str) {
    let options = matching_options();
    let expected = options
        .iter()
        .find(|(r, _)| r == regexp)
        .map(|(_, o)| at(o, "case").clone())
        .unwrap();
    let client = ScopingHttpClient::new(mock(), options, None).unwrap();

    let response = client
        .request("GET", url.as_bytes(), PhpArray::new())
        .unwrap();
    let requested = requested(response);

    assert!(expected.identical(at(&requested, "case")));
}

#[test]
fn testMatchingUrls() {
    matching_url(".*/foo-bar", "http://example.com/foo-bar");
    matching_url(".*", "http://example.com/bar-foo");
    matching_url(".*", "http://example.com/foobar");
}

fn header_at(options: &PhpArray, i: usize) -> String {
    at(options, "headers")
        .as_array()
        .and_then(|h| h.values().nth(i))
        .map_or_else(String::new, text)
}

#[test]
fn testMatchingUrlsAndOptions() {
    let default_options = vec![
        (
            ".*/foo-bar".to_owned(),
            assoc([(
                "headers",
                Value::Array(assoc([("X-FooBar", s("unit-test-foo-bar"))])),
            )]),
        ),
        (
            ".*".to_owned(),
            assoc([(
                "headers",
                Value::Array(assoc([("Content-Type", s("text/html"))])),
            )]),
        ),
    ];

    let client = ScopingHttpClient::new(mock(), default_options, None).unwrap();

    let response = client
        .request(
            "GET",
            b"http://example.com/foo-bar",
            assoc([(
                "json",
                Value::Array(assoc([("url", s("http://example.com"))])),
            )]),
        )
        .unwrap();
    let request_options = requested(response);
    assert_eq!(
        "Content-Type: application/json",
        header_at(&request_options, 1)
    );
    let json = php2rs_compatibility_tools::value::json::decode_assoc(
        at(&request_options, "body").as_string().unwrap().as_bytes(),
        512,
        true,
    )
    .unwrap();
    assert_eq!(
        "http://example.com",
        text(at(json.as_array().unwrap(), "url"))
    );
    assert_eq!(
        "X-FooBar: unit-test-foo-bar",
        header_at(&request_options, 0)
    );

    let response = client
        .request(
            "GET",
            b"http://example.com/bar-foo",
            assoc([(
                "headers",
                Value::Array(assoc([("X-FooBar", s("unit-test"))])),
            )]),
        )
        .unwrap();
    let request_options = requested(response);
    assert_eq!("X-FooBar: unit-test", header_at(&request_options, 0));
    assert_eq!("Content-Type: text/html", header_at(&request_options, 1));

    let response = client
        .request(
            "GET",
            b"http://example.com/foobar-foo",
            assoc([(
                "headers",
                Value::Array(assoc([("X-FooBar", s("unit-test"))])),
            )]),
        )
        .unwrap();
    let request_options = requested(response);
    assert_eq!("X-FooBar: unit-test", header_at(&request_options, 0));
    assert_eq!("Content-Type: text/html", header_at(&request_options, 1));
}

#[test]
fn testForBaseUri() {
    let client = ScopingHttpClient::for_base_uri(
        MockHttpClient::new(ResponseFactory::None, None),
        "http://example.com/foo",
        PhpArray::new(),
        None,
    )
    .unwrap();

    let response = client.request("GET", b"/bar", PhpArray::new()).unwrap();
    assert_eq!(
        "http://example.com/bar",
        text(&response.get_info(Some("url")))
    );

    let response = client
        .request("GET", b"http://foo.bar/", PhpArray::new())
        .unwrap();
    assert_eq!("http://foo.bar/", text(&response.get_info(Some("url"))));
}

#[test]
fn testRetryableHttpClientIntegration() {
    let responses = vec![
        FactoryItem::from(MockResponse::new(
            "",
            assoc([("http_code", Value::Int(503))]),
        )),
        FactoryItem::from(MockResponse::new(
            "",
            assoc([("http_code", Value::Int(503))]),
        )),
        FactoryItem::from(MockResponse::new(
            "",
            assoc([("http_code", Value::Int(503))]),
        )),
        FactoryItem::from(MockResponse::new("", PhpArray::new())),
    ];

    let client = ScopingHttpClient::for_base_uri(
        RetryableHttpClient::new(
            MockHttpClient::with_factory(ResponseFactory::sequence(responses)),
            Some(Arc::new(
                GenericRetryStrategy::with_codes(default_retry_status_codes(), 0).unwrap(),
            )),
            3,
            None,
        ),
        "https://foo.example.com/app/",
        PhpArray::new(),
        None,
    )
    .unwrap();

    let response = client
        .request("GET", b"santysisi", PhpArray::new())
        .unwrap();
    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(
        "https://foo.example.com/app/santysisi",
        text(&response.get_info(Some("url")))
    );
}

/// `ScopingHttpClient::forBaseUri(new MockHttpClient(), $baseUri, $options)`.
fn for_base_uri(base_uri: &str, options: PhpArray) -> ScopingHttpClient<MockHttpClient> {
    ScopingHttpClient::for_base_uri(mock(), base_uri, options, None).unwrap()
}

/// `new ScopingHttpClient(new MockHttpClient(), $scopes, $defaultRegexp)`.
fn scopes<const N: usize>(
    scopes: [(&str, PhpArray); N],
    default_regexp: Option<&str>,
) -> ScopingHttpClient<MockHttpClient> {
    let scopes = scopes.map(|(regexp, options)| (regexp.to_owned(), options));
    ScopingHttpClient::new(mock(), scopes.into(), default_regexp.map(str::to_owned)).unwrap()
}

/// The URL and the options of `$client->request('GET', $url, $options)`.
fn get<C: HttpClientInterface>(client: &C, url: &str, options: PhpArray) -> (String, PhpArray) {
    let response = client.request("GET", url.as_bytes(), options).unwrap();
    (text(&response.get_info(Some("url"))), requested(response))
}

/// `$client->request('GET', $url)->getInfo('url')`.
fn url_of<C: HttpClientInterface>(client: &C, url: &str, options: PhpArray) -> String {
    get(client, url, options).0
}

/// `$requestOptions['headers']`.
fn headers_of(options: &PhpArray) -> Vec<String> {
    strings(at(options, "headers"))
}

/// `$client->withOptions($options)`.
fn with<C: HttpClientInterface>(client: &C, options: PhpArray) -> C {
    client.with_options(options).unwrap()
}

fn has(headers: &[String], line: &str) -> bool {
    headers.iter().any(|header| header == line)
}

const SCOPE_SECRET: &str = "Authorization: Bearer scope-secret";

fn safe_example() -> ScopingHttpClient<MockHttpClient> {
    for_base_uri(
        "https://safe.example/api/",
        php_array![
            "auth_bearer" => "scope-secret",
            "headers" => php_array!["X-Api-Key" => "scope-secret"],
            "local_cert" => "/scope/client.pem",
        ],
    )
}

#[rstest]
#[case::relative_path("users/1", "https://safe.example/api/users/1")]
#[case::absolute_path_outside_the_base_path("/outside-scope", "https://safe.example/outside-scope")]
#[case::dot_segments_outside_the_base_path("../escape", "https://safe.example/escape")]
#[case::network_path_reference("//safe.example/api/users/1", "https://safe.example/api/users/1")]
#[case::with_the_default_port("//safe.example:443/api/users/1", "https://safe.example/api/users/1")]
#[case::with_an_uppercase_host("//SAFE.Example/api/users/1", "https://safe.example/api/users/1")]
#[case::with_userinfo("//user@safe.example/api/users/1", "https://safe.example/api/users/1")]
#[case::absolute_url("https://safe.example/api/users/1", "https://safe.example/api/users/1")]
fn testForBaseUriAppliesOptionsOnTheBaseUriOrigin(#[case] url: &str, #[case] expected_url: &str) {
    let (url, options) = get(&safe_example(), url, PhpArray::new());

    assert_eq!(expected_url, url);
    let headers = headers_of(&options);
    assert!(has(&headers, SCOPE_SECRET));
    assert!(has(&headers, "X-Api-Key: scope-secret"));
    assert_eq!("/scope/client.pem", text(at(&options, "local_cert")));
}

#[rstest]
#[case::absolute_url("https://evil.example/steal", "https://evil.example/steal")]
#[case::network_path_reference("//evil.example/steal", "https://evil.example/steal")]
#[case::userinfo_naming_the_base_host(
    "//safe.example@evil.example/steal",
    "https://evil.example/steal"
)]
#[case::another_port(
    "//safe.example:8443/api/users/1",
    "https://safe.example:8443/api/users/1"
)]
#[case::default_port_of_another_scheme(
    "//safe.example:80/api/users/1",
    "https://safe.example:80/api/users/1"
)]
fn testForBaseUriDoesNotApplyOptionsOutsideTheBaseUriOrigin(
    #[case] url: &str,
    #[case] expected_url: &str,
) {
    let (url, options) = get(&safe_example(), url, PhpArray::new());

    assert_eq!(expected_url, url);
    let headers = headers_of(&options);
    assert!(!has(&headers, SCOPE_SECRET));
    assert!(!has(&headers, "X-Api-Key: scope-secret"));
    assert!(options.get(&"local_cert".into()).is_none_or(Value::is_null));
}

#[rstest]
#[case::relative_path("users/1", true)]
#[case::absolute_url("https://safe.example/api/users/1", false)]
#[case::absolute_url_with_the_userinfo_of_the_base_uri(
    "https://user:pass@safe.example/api/users/1",
    true
)]
fn testForBaseUriWithUserinfoAppliesOptionsOnItsHost(
    #[case] url: &str,
    #[case] with_userinfo: bool,
) {
    let client = for_base_uri(
        "https://user:pass@safe.example/api/",
        php_array!["headers" => php_array!["X-Api-Key" => "scope-secret"]],
    );

    let (url, options) = get(&client, url, PhpArray::new());

    assert_eq!("https://safe.example/api/users/1", url);
    let headers = headers_of(&options);
    // base64_encode('user:pass')
    assert_eq!(
        with_userinfo,
        has(&headers, "Authorization: Basic dXNlcjpwYXNz")
    );
    assert!(has(&headers, "X-Api-Key: scope-secret"));
}

#[rstest]
#[case::userinfo_naming_the_host_of_the_scope("https://api.github.com@evil.example/", false)]
#[case::and_a_port("https://api.github.com:443@evil.example/", false)]
#[case::after_an_at("https://user@api.github.com@evil.example/", false)]
#[case::userinfo_on_the_host_of_the_scope("https://user:pass@api.github.com/", true)]
#[case::with_an_at("https://user@evil.example@api.github.com/", true)]
fn testScopesAreMatchedAgainstTheUrlWithoutItsUserinfo(#[case] url: &str, #[case] in_scope: bool) {
    let options = php_array!["auth_bearer" => "scope-secret"];
    let client = scopes([(r"https://api\.github\.com", options)], None);

    let (url, options) = get(&client, url, PhpArray::new());

    let expected = if in_scope {
        "https://api.github.com/"
    } else {
        "https://evil.example/"
    };
    assert_eq!(expected, url);
    assert_eq!(in_scope, has(&headers_of(&options), SCOPE_SECRET));
}

#[test]
fn testNetworkPathReferenceGetsTheOptionsOfTheScopeItResolvesTo() {
    let client = scopes(
        [
            (
                r"https://safe\.example/",
                php_array![
                    "base_uri" => "https://safe.example/api/",
                    "auth_bearer" => "safe-secret",
                    "headers" => php_array!["X-Api-Key" => "safe-secret"],
                ],
            ),
            (
                r"https://other\.example/",
                php_array!["auth_bearer" => "other-secret"],
            ),
        ],
        Some(r"https://safe\.example/"),
    );

    let (url, options) = get(&client, "//other.example/users/1", PhpArray::new());

    assert_eq!("https://other.example/users/1", url);
    let headers = headers_of(&options);
    assert!(has(&headers, "Authorization: Bearer other-secret"));
    assert!(!has(&headers, "X-Api-Key: safe-secret"));
}

#[test]
fn testNetworkPathReferenceGetsTheDefaultOptionsWhenTheDefaultRegexpMatches() {
    let regexp = r"https://(safe|mirror)\.example/";
    let options = php_array![
        "base_uri" => "https://safe.example/api/",
        "auth_bearer" => "safe-secret",
    ];
    let client = scopes([(regexp, options)], Some(regexp));

    let (url, options) = get(&client, "//mirror.example/api/users/1", PhpArray::new());

    assert_eq!("https://mirror.example/api/users/1", url);
    assert!(has(
        &headers_of(&options),
        "Authorization: Bearer safe-secret"
    ));
}

#[test]
fn testHeadersRemovedByTheRequestOrTheScopeAreNotAddedBackByTheDecoratedClient() {
    let mock_client = mock()
        .with_options(php_array![
            "headers" => php_array!["Authorization" => "Bearer foo", "Cookie" => "a=b"],
        ])
        .unwrap();
    let scope = (
        r"https://example\.com/".to_owned(),
        header("Cookie", PhpArray::new()),
    );
    let client = ScopingHttpClient::new(mock_client, vec![scope], None).unwrap();

    let no_authorization = header("Authorization", PhpArray::new());
    let (_, options) = get(&client, "https://example.com/", no_authorization);
    assert_eq!(vec!["Accept: */*"], headers_of(&options));

    let client = with(&client, header("X-Foo", "bar"));
    let no_authorization = header("Authorization", Value::Null);
    let (_, options) = get(&client, "https://example.com/", no_authorization);
    assert_eq!(vec!["X-Foo: bar", "Accept: */*"], headers_of(&options));
}

#[test]
fn testHeadersWithSeveralValues() {
    let scope = header("X-Scope", php_array!["a", "b"]);
    let client = scopes([(r"https://example\.com/", scope)], None);
    let client = with(&client, header("X-Foo", php_array!["c", "d"]));

    let (_, options) = get(
        &client,
        "https://example.com/",
        header("X-Bar", php_array!["e", "f"]),
    );
    assert_eq!(
        vec![
            "X-Bar: e",
            "X-Bar: f",
            "X-Foo: c",
            "X-Foo: d",
            "X-Scope: a",
            "X-Scope: b",
            "Accept: */*"
        ],
        headers_of(&options)
    );
}

#[test]
fn testWithOptionsTakesPrecedenceOverTheScope() {
    let client = for_base_uri(
        "https://safe.example/",
        php_array![
            "auth_bearer" => "scope-secret",
            "headers" => php_array!["X-Api-Key" => "scope-key", "X-Scope" => "scope"],
        ],
    );
    let headers = |client: &ScopingHttpClient<MockHttpClient>, options| {
        headers_of(&get(client, "foo", options).1)
    };
    let user_token = || php_array!["auth_bearer" => "user-token"];

    let user = plus(user_token(), &header("X-Api-Key", "user-key"));
    let lines = headers(&with(&client, user), PhpArray::new());
    assert!(has(&lines, "Authorization: Bearer user-token"));
    assert!(has(&lines, "X-Api-Key: user-key"));
    assert!(has(&lines, "X-Scope: scope"));
    assert!(!has(&lines, "X-Api-Key: scope-key"));

    let cleared = plus(
        php_array!["auth_bearer" => Value::Null],
        &header("X-Api-Key", PhpArray::new()),
    );
    let lines = headers(&with(&client, cleared), PhpArray::new());
    assert_eq!(vec!["X-Scope: scope", "Accept: */*"], lines);

    let user = with(&client, user_token());
    let lines = headers(
        &with(&user, header("X-Api-Key", "user-key")),
        PhpArray::new(),
    );
    assert!(has(&lines, "Authorization: Bearer user-token"));
    assert!(has(&lines, "X-Api-Key: user-key"));

    let lines = headers(&user, php_array!["auth_bearer" => "request-token"]);
    assert!(has(&lines, "Authorization: Bearer request-token"));

    assert!(has(&headers(&client, PhpArray::new()), SCOPE_SECRET));
}

#[test]
fn testWithOptionsBaseUriTakesPrecedenceOverTheDefaultScope() {
    let client = for_base_uri(
        "https://safe.example/",
        php_array!["auth_bearer" => "scope-secret"],
    );
    let other = || php_array!["base_uri" => "https://other.example/"];

    let mut options = other();
    options.insert("auth_bearer", s("other-token"));
    let (url, options) = get(&with(&client, options), "foo", PhpArray::new());
    assert_eq!("https://other.example/foo", url);
    assert!(has(
        &headers_of(&options),
        "Authorization: Bearer other-token"
    ));

    let other = with(&client, other());
    let (url, options) = get(&other, "foo", PhpArray::new());
    assert_eq!("https://other.example/foo", url);
    assert!(!has(&headers_of(&options), SCOPE_SECRET));

    let (url, options) = get(&other, "https://safe.example/foo", PhpArray::new());
    assert_eq!("https://safe.example/foo", url);
    assert!(has(&headers_of(&options), SCOPE_SECRET));

    let reset = with(&other, php_array!["base_uri" => Value::Null]);
    let (url, options) = get(&reset, "foo", PhpArray::new());
    assert_eq!("https://safe.example/foo", url);
    assert!(has(&headers_of(&options), SCOPE_SECRET));
}

#[test]
fn testWithOptionsQueryTakesPrecedenceOverTheDefaultScope() {
    let query = |query: PhpArray| php_array!["query" => query];
    let client = for_base_uri(
        "https://safe.example/",
        query(php_array!["api_key" => "scope-key", "scope" => "scope"]),
    );
    let user = with(&client, query(php_array!["api_key" => "user-key"]));
    let foo = |client: &ScopingHttpClient<MockHttpClient>| url_of(client, "foo", PhpArray::new());

    assert_eq!(
        "https://safe.example/foo?api_key=user-key&scope=scope",
        foo(&user)
    );
    assert_eq!(
        "https://safe.example/foo?scope=scope",
        foo(&with(&client, query(php_array!["api_key" => Value::Null])))
    );
    assert_eq!(
        "https://safe.example/foo?page=2&api_key=user-key&scope=scope",
        foo(&with(&user, query(php_array!["page" => 2])))
    );
    assert_eq!(
        "https://safe.example/foo?api_key=user-key&scope=scope",
        foo(&with(&user, php_array!["timeout" => 1]))
    );
    assert_eq!(
        "https://safe.example/foo?api_key=request-key&scope=scope",
        url_of(&user, "foo", query(php_array!["api_key" => "request-key"]))
    );
    let mut other = query(php_array!["page" => 2]);
    other.insert("base_uri", s("https://other.example/"));
    assert_eq!(
        "https://other.example/foo?page=2",
        foo(&with(&client, other))
    );
    assert_eq!(
        "https://safe.example/foo?api_key=scope-key&scope=scope",
        foo(&client)
    );
}

#[rstest]
#[case::dot_segments("public/../admin", "admin", false)]
#[case::encoded_dot_segments("public/%2e%2E/admin", "admin", false)]
#[case::dots_encoded_twice("public/%252e%252e/admin", "public/%252e%252e/admin", true)]
#[case::encoded_dots_after_a_literal_percent(
    "public/%%32%65%%32%65/admin",
    "public/%%32e%%32e/admin",
    true
)]
#[case::encoded_digit_inside_a_triplet("public/%2%65%2%65/admin", "public/%2%65%2%65/admin", true)]
#[case::encoded_digit_after_a_literal_percent(
    "public/%%32e%%32e/admin",
    "public/%%32e%%32e/admin",
    true
)]
#[case::nested_literal_percent(
    "public/%%%33%32%%36%35%%%33%32%%36%35/admin",
    "public/%%%332%%365%%%332%%365/admin",
    true
)]
fn testScopesAreMatchedAgainstTheRequestedPath(
    #[case] path: &str,
    #[case] expected_path: &str,
    #[case] in_scope: bool,
) {
    let options = php_array!["auth_bearer" => "scope-secret"];
    let client = scopes([(r"https://safe\.example/public/", options)], None);

    let url = format!("https://safe.example/{path}");
    let (url, options) = get(&client, &url, PhpArray::new());

    assert_eq!(format!("https://safe.example/{expected_path}"), url);
    assert_eq!(in_scope, has(&headers_of(&options), SCOPE_SECRET));
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly() {
    client_forwards_the_shutdown_flag(|inner| {
        ScopingHttpClient::new(inner, Vec::new(), None).unwrap()
    });
}

#[test]
fn testQueryPairs() {
    let client = scopes(
        [(
            ".*",
            php_array!["base_uri" => "http://example.com", "query" => php_array!["a" => "b"]],
        )],
        Some(".*"),
    );

    let query = php_array![php_array!["tag" => "c"], php_array!["tag" => "d"]];
    assert_eq!(
        "http://example.com/foo?tag=c&tag=d&a=b",
        url_of(&client, "/foo", php_array!["query" => query])
    );
}

fn for_base_uris(
    base_uris: &[&str],
    options: PhpArray,
) -> php2rs_rustfony_http_client::Result<ScopingHttpClient<MockHttpClient>> {
    let client = MockHttpClient::new(ResponseFactory::None, None);
    ScopingHttpClient::for_base_uris(client, base_uris, options, None)
}

#[test]
fn testForBaseUris() {
    let client = for_base_uris(
        &["http://a.example.com/foo", "http://b.example.com/"],
        PhpArray::new(),
    )
    .unwrap();

    assert_eq!(
        "http://a.example.com/bar",
        url_of(&client, "/bar", PhpArray::new()),
        "the first URI is the default one"
    );
    assert_eq!(
        "http://b.example.com/bar",
        url_of(
            &client,
            "/bar",
            php_array!["base_uri" => "http://b.example.com/"]
        )
    );
}

#[test]
fn testForBaseUrisScopesEveryUri() {
    let base_uris = ["http://a.example.com/", "http://b.example.com/"];
    let options = php_array!["headers" => php_array!["X-Scoped" => "yes"]];
    let client = for_base_uris(&base_uris, options).unwrap();

    for base_uri in base_uris {
        let (_, options) = get(&client, "/bar", php_array!["base_uri" => base_uri]);
        assert!(
            has(&headers_of(&options), "X-Scoped: yes"),
            "{base_uri} is in scope"
        );
    }

    let (_, options) = get(&client, "http://c.example.com/bar", PhpArray::new());
    assert!(
        !has(&headers_of(&options), "X-Scoped: yes"),
        "an unlisted host is out of scope"
    );
}

#[test]
fn testForBaseUrisRejectsAnEmptyList() {
    let Err(e) = for_base_uris(&[], PhpArray::new()) else {
        panic!("an empty list is refused");
    };
    assert!(e.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "At least one base URI must be provided.",
        e.message().to_string()
    );
}

#[test]
fn testWithOptionsQueryPairs() {
    let query = |pairs: PhpArray| php_array!["query" => pairs];
    let client = for_base_uri(
        "https://safe.example/",
        query(php_array![
            php_array!["tag" => "a"],
            php_array!["tag" => "b"],
            php_array!["scope" => "scope"],
        ]),
    );

    let two = query(php_array![
        php_array!["tag" => "c"],
        php_array!["tag" => "d"]
    ]);
    assert_eq!(
        "https://safe.example/foo?tag=c&tag=d&scope=scope",
        url_of(&with(&client, two), "foo", PhpArray::new())
    );
    let again = with(&client, query(php_array!["tag" => "c"]));
    let again = with(&again, query(php_array![php_array!["page" => 2]]));
    assert_eq!(
        "https://safe.example/foo?tag=c&scope=scope&page=2",
        url_of(&again, "foo", PhpArray::new())
    );
    let removed = with(&client, query(php_array![php_array!["tag" => Value::Null]]));
    assert_eq!(
        "https://safe.example/foo?scope=scope",
        url_of(&removed, "foo", PhpArray::new())
    );
}

#[test]
fn testForBaseUrisAppliesAllOptionsWhicheverUriIsUsed() {
    let base_uris = ["https://a.example.com/v1/", "https://b.example.com/v1/"];
    let (requests, mock_client) = recorder(
        |url, options| (url.to_owned(), sent_header(options, "authorization")),
        |number, _, _| {
            let code = if number % 2 == 1 { 503 } else { 200 };
            MockResponse::new("", php_array!["http_code" => code])
        },
    );
    let options = php_array![
        "query" => php_array!["key" => "secret"],
        "auth_bearer" => "token",
    ];
    let client = RetryableHttpClient::new(
        ScopingHttpClient::for_base_uris(mock_client, &base_uris, options, None).unwrap(),
        Some(Arc::new(
            GenericRetryStrategy::with_codes(default_retry_status_codes(), 0).unwrap(),
        )),
        3,
        None,
    );
    let client = client
        .with_options(php_array!["base_uri" => php_array![base_uris[0], base_uris[1]]])
        .unwrap();

    for url in ["users", "/v2/users?page=2"] {
        client
            .request("GET", url.as_bytes(), PhpArray::new())
            .unwrap()
            .get_status_code()
            .unwrap();
    }

    let expected = [
        "https://a.example.com/v1/users?key=secret",
        "https://b.example.com/v1/users?key=secret",
        "https://a.example.com/v2/users?page=2&key=secret",
        "https://b.example.com/v2/users?page=2&key=secret",
    ]
    .map(|url| {
        (
            url.to_owned(),
            Some("Authorization: Bearer token".to_owned()),
        )
    });
    assert_eq!(expected.as_slice(), requests.lock().unwrap().as_slice());
}
