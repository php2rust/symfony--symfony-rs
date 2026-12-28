//! Port of Symfony\Component\Security\Http\Tests\AccessToken\Oidc\OidcUserInfoTokenHandlerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/AccessToken/Oidc/OidcUserInfoTokenHandlerTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_security_http::access_token::AccessTokenHandlerInterface;
use php2rs_rustfony_security_http::access_token::oidc::OidcUserInfoTokenHandler;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_cache_contracts::CacheInterface;
use symfony_http_client::chunk::DataChunk;
use symfony_http_client::contracts::{
    Chunk, HttpClientInterface, Response, ResponseInterface, ResponseStream,
};
use symfony_http_client::exception::{Exception, Result as ClientResult};
use symfony_http_client::mock_http_client::{FactoryItem, MockHttpClient, ResponseFactory};
use symfony_http_client::response::json_mock_response::JsonMockResponse;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_security_core::Error;
use symfony_security_core::user::OidcUser;

/// `$this->createMock(ResponseInterface::class)`: `toArray()` gives the
/// claims, `getInfo()` gives `info`.
#[derive(Debug)]
struct StubResponse {
    claims: PhpArray,
    info: Value,
}

impl StubResponse {
    fn response(claims: PhpArray) -> Response {
        Arc::new(Self {
            claims,
            info: Value::Null,
        })
    }
}

impl ResponseInterface for StubResponse {
    fn get_status_code(&self) -> ClientResult<i64> {
        Ok(200)
    }

    fn get_headers(&self, _: bool) -> ClientResult<PhpArray> {
        Ok(PhpArray::new())
    }

    fn get_content(&self, _: bool) -> ClientResult<PhpString> {
        Ok(PhpString::from(json(&self.claims)))
    }

    fn to_array(&self, _: bool) -> ClientResult<PhpArray> {
        Ok(self.claims.clone())
    }

    fn cancel(&self) {}

    fn get_info(&self, _: Option<&str>) -> Value {
        self.info.clone()
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }
}

/// `json_encode($array)`.
fn json(array: &PhpArray) -> String {
    php2rs_compatibility_tools::value::json::encode(&Value::Array(array.clone()), 0, 512)
        .unwrap()
        .json
        .unwrap()
}

type Respond = Box<dyn Fn(&[u8]) -> Response + Send + Sync>;

/// `$this->createMock(HttpClientInterface::class)`: records the calls of
/// `request()` and answers with `respond`.
struct StubClient {
    calls: Mutex<Vec<(String, Vec<u8>, PhpArray)>>,
    respond: Respond,
}

impl StubClient {
    fn new(respond: impl Fn(&[u8]) -> Response + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::new(Vec::new()),
            respond: Box::new(respond),
        })
    }

    fn calls(&self) -> Vec<(String, Vec<u8>, PhpArray)> {
        self.calls.lock().unwrap().clone()
    }
}

impl HttpClientInterface for StubClient {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> ClientResult<Response> {
        self.calls
            .lock()
            .unwrap()
            .push((method.to_owned(), url.to_vec(), options));
        Ok((self.respond)(url))
    }

    /// Each response gives its `content` in one chunk.
    fn stream(&self, responses: Vec<Response>, _: Option<f64>) -> ResponseStream {
        Box::new(responses.into_iter().map(|response| {
            let content = response.get_content(false)?;
            Ok((response, Arc::new(DataChunk::new(0, content)) as Chunk))
        }))
    }

    fn with_options(&self, _: PhpArray) -> Result<Self, Exception> {
        unreachable!("withOptions() is not expected")
    }
}

/// `$this->createMock(LoggerInterface::class)`: counts `error()` calls.
#[derive(Default)]
struct ErrorCountingLogger {
    errors: Mutex<usize>,
}

impl LoggerInterface for ErrorCountingLogger {
    fn log(&self, level: LogLevel, _: &str, _: Context) {
        if level == LogLevel::Error {
            *self.errors.lock().unwrap() += 1;
        }
    }
}

fn array(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in entries {
        array.insert(*name, value.clone());
    }
    array
}

fn s(value: &str) -> Value {
    Value::from(value)
}

/// `['auth_bearer' => $accessToken, 'max_redirects' => 0]`.
fn user_info_options(access_token: &str) -> PhpArray {
    array(&[
        ("auth_bearer", s(access_token)),
        ("max_redirects", Value::Int(0)),
    ])
}

/// `new JsonMockResponse($body)`.
fn json_response(body: PhpArray) -> Arc<MockResponse> {
    JsonMockResponse::new(&Value::Array(body), PhpArray::new()).unwrap()
}

/// `new MockHttpClient($responses)`.
fn client(responses: Vec<Arc<MockResponse>>) -> Arc<MockHttpClient> {
    Arc::new(MockHttpClient::with_factory(ResponseFactory::sequence(
        responses.into_iter().map(FactoryItem::from),
    )))
}

/// A handler with discovery over a new `ArrayAdapter`.
fn discovering(
    client: Arc<dyn HttpClientInterface>,
    cache: ArrayAdapter,
) -> OidcUserInfoTokenHandler {
    let mut handler = OidcUserInfoTokenHandler::new(client, None, "sub");
    handler.enable_discovery(Arc::new(cache), "oidc_config");
    handler
}

fn assert_bad_credentials<T: std::fmt::Debug>(result: Result<T, Error>) {
    let e = result.unwrap_err();
    assert!(e.is_a("BadCredentialsException"), "{e:?}");
}

#[rstest]
#[case::a_boolean_true(Value::Bool(true), Some(true))]
#[case::a_boolean_false(Value::Bool(false), Some(false))]
#[case::a_stringly_typed_true(s("true"), Some(true))]
#[case::a_stringly_typed_false(s("false"), Some(false))]
#[case::no(s("no"), Some(false))]
#[case::off(s("off"), Some(false))]
#[case::the_number_one(Value::Int(1), Some(true))]
#[case::the_number_zero(Value::Int(0), Some(false))]
#[case::anything_else(s("maybe"), None)]
fn testOnlyKeepsARecognizableBooleanForTheVerifiedClaims(
    #[case] value: Value,
    #[case] expected: Option<bool>,
) {
    let claims = array(&[
        ("sub", s("e21bf182-1538-406e-8ccb-e25a17aba39f")),
        ("email_verified", value),
    ]);

    let client_mock = StubClient::new(move |_| StubResponse::response(claims.clone()));

    let badge = OidcUserInfoTokenHandler::new(
        Arc::clone(&client_mock) as Arc<dyn HttpClientInterface>,
        None,
        "sub",
    )
    .get_user_badge_from("a-secret-token")
    .unwrap();
    let user = (badge.get_user_loader().unwrap())(&badge.get_user_identifier().unwrap(), None)
        .unwrap()
        .unwrap();
    let user = (&*user as &dyn PhpObject)
        .downcast_ref::<OidcUser>()
        .unwrap();

    assert_eq!(1, client_mock.calls().len());
    assert_eq!(
        expected.map_or(Value::Null, Value::Bool),
        user.claim("emailVerified")
    );
}

#[rstest]
#[case::sub("sub", "e21bf182-1538-406e-8ccb-e25a17aba39f")]
#[case::email("email", "foo@example.com")]
fn testGetsUserIdentifierFromOidcServerResponse(#[case] claim: &str, #[case] expected: &str) {
    let access_token = "a-secret-token";
    let claims = array(&[
        ("sub", s("e21bf182-1538-406e-8ccb-e25a17aba39f")),
        ("email", s("foo@example.com")),
    ]);
    let mut expected_arguments = claims.clone();
    expected_arguments.insert(
        "userIdentifier",
        claims.get(&Key::from(claim)).cloned().unwrap(),
    );
    let expected_user = OidcUser::new(&expected_arguments).unwrap();

    let response_claims = claims.clone();
    let client_mock = StubClient::new(move |_| StubResponse::response(response_claims.clone()));

    let user_badge = OidcUserInfoTokenHandler::new(
        Arc::clone(&client_mock) as Arc<dyn HttpClientInterface>,
        None,
        claim,
    )
    .get_user_badge_from(access_token)
    .unwrap();
    let actual_user =
        (user_badge.get_user_loader().unwrap())(&user_badge.get_user_identifier().unwrap(), None)
            .unwrap()
            .unwrap();

    let calls = client_mock.calls();
    assert_eq!(1, calls.len());
    assert_eq!("GET", calls[0].0);
    assert_eq!(b"", calls[0].1.as_slice());
    assert!(
        Value::Array(user_info_options(access_token)).identical(&Value::Array(calls[0].2.clone()))
    );
    assert_eq!(expected, user_badge.get_user_identifier().unwrap());
    assert!(
        Value::Array(claims).identical(&Value::Array(user_badge.get_attributes().unwrap().clone()))
    );
    let actual = (&*actual_user as &dyn PhpObject)
        .downcast_ref::<OidcUser>()
        .unwrap();
    assert_eq!(&expected_user, actual);
    assert_eq!(expected, actual_user.get_user_identifier());
}

#[rstest]
fn testThrowsAnExceptionIfUserPropertyIsMissing() {
    let client_mock = StubClient::new(|_| StubResponse::response(array(&[("foo", s("bar"))])));

    let logger_mock = Arc::new(ErrorCountingLogger::default());

    let handler = OidcUserInfoTokenHandler::new(
        Arc::clone(&client_mock) as Arc<dyn HttpClientInterface>,
        Some(Arc::clone(&logger_mock) as Arc<dyn LoggerInterface>),
        "sub",
    );

    let e = handler.get_user_badge_from("a-secret-token").unwrap_err();
    assert!(e.is_a("BadCredentialsException"));
    assert!(e.message.contains("Invalid credentials."));

    let calls = client_mock.calls();
    assert_eq!(1, calls.len());
    assert!(
        Value::Array(user_info_options("a-secret-token"))
            .identical(&Value::Array(calls[0].2.clone()))
    );
    assert_eq!(1, *logger_mock.errors.lock().unwrap());
}

#[rstest]
fn testDiscoveryFollowsUserInfoEndpointHostedOnAnotherDomain() {
    let claims = array(&[("sub", s("e21bf182-1538-406e-8ccb-e25a17aba39f"))]);
    let user_info_response = json_response(claims);
    let http_client = client(vec![
        json_response(array(&[(
            "userinfo_endpoint",
            s("https://openidconnect.example.net/v1/userinfo"),
        )])),
        Arc::clone(&user_info_response),
    ]);

    let handler = discovering(http_client, ArrayAdapter::new());

    let user_badge = handler.get_user_badge_from("a-secret-token").unwrap();

    assert_eq!(
        "e21bf182-1538-406e-8ccb-e25a17aba39f",
        user_badge.get_user_identifier().unwrap()
    );
    assert_eq!(
        Some(PhpString::from(
            "https://openidconnect.example.net/v1/userinfo"
        )),
        user_info_response.get_request_url()
    );
    let options = user_info_response.get_request_options();
    let Some(Value::Array(headers)) = options.get(&Key::from("headers")) else {
        panic!("no headers: {options:?}");
    };
    assert!(
        headers
            .iter()
            .any(|(_, h)| h.identical(&s("Authorization: Bearer a-secret-token")))
    );
}

#[rstest]
fn testDiscoveryDoesNotFollowRedirects() {
    let http_client = Arc::new(MockHttpClient::new(
        ResponseFactory::callback(|_: &str, _: &[u8], options: &PhpArray| {
            assert_eq!(
                Some(&Value::Int(0)),
                options.get(&Key::from("max_redirects"))
            );

            let mut info = array(&[(
                "response_headers",
                Value::Array(array(&[(
                    "location",
                    s("https://other.example.com/.well-known/openid-configuration"),
                )])),
            )]);
            info.insert("http_code", Value::Int(301));
            Ok(MockResponse::new("", info).into())
        }),
        Some("https://oidc.example.com"),
    ));

    let handler = discovering(Arc::clone(&http_client) as _, ArrayAdapter::new());

    assert_bad_credentials(handler.get_user_badge_from("a-secret-token"));

    assert_eq!(1, http_client.get_requests_count());
}

#[rstest]
fn testDiscoveryRejectsUserInfoEndpointDowngradedToHttp() {
    let http_client = client(vec![
        json_response(array(&[(
            "userinfo_endpoint",
            s("http://169.254.169.254/latest/meta-data/"),
        )])),
        json_response(array(&[("sub", s("e21bf182-1538-406e-8ccb-e25a17aba39f"))])),
    ]);

    let handler = discovering(Arc::clone(&http_client) as _, ArrayAdapter::new());

    assert_bad_credentials(handler.get_user_badge_from("a-secret-token"));

    assert_eq!(1, http_client.get_requests_count());
}

#[rstest]
fn testDiscoveryDoesNotCacheADowngradedUserInfoEndpoint() {
    let requested_urls = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&requested_urls);
    let http_client = Arc::new(MockHttpClient::with_factory(ResponseFactory::callback(
        move |_: &str, url: &[u8], _: &PhpArray| {
            recorded
                .lock()
                .unwrap()
                .push(String::from_utf8_lossy(url).into_owned());

            Ok(json_response(array(&[(
                "userinfo_endpoint",
                s("http://169.254.169.254/latest/meta-data/"),
            )]))
            .into())
        },
    )));

    let handler = discovering(http_client, ArrayAdapter::new());

    for _ in 0..2 {
        assert_bad_credentials(handler.get_user_badge_from("a-secret-token"));
    }

    assert_eq!(
        vec![
            "https://example.com/.well-known/openid-configuration",
            "https://example.com/.well-known/openid-configuration",
        ],
        *requested_urls.lock().unwrap()
    );
}

/// A client whose discovery document has no known URL.
fn client_of_an_unknown_url() -> Arc<StubClient> {
    let config_response = StubResponse::response(array(&[(
        "userinfo_endpoint",
        s("https://oidc.example.com/userinfo"),
    )]));
    let user_info_response =
        StubResponse::response(array(&[("sub", s("e21bf182-1538-406e-8ccb-e25a17aba39f"))]));

    StubClient::new(move |url| {
        if url == b".well-known/openid-configuration" {
            Arc::clone(&config_response)
        } else {
            Arc::clone(&user_info_response)
        }
    })
}

fn requested_urls(client: &StubClient) -> Vec<String> {
    client
        .calls()
        .into_iter()
        .map(|(_, url, _)| String::from_utf8_lossy(&url).into_owned())
        .collect()
}

#[rstest]
fn testDiscoveryIsNotCachedWhenTheDiscoveryUrlIsUnknown() {
    let client_mock = client_of_an_unknown_url();
    let cache = ArrayAdapter::new();
    let handler = discovering(Arc::clone(&client_mock) as _, cache.clone());

    handler.get_user_badge_from("a-secret-token").unwrap();
    handler.get_user_badge_from("a-secret-token").unwrap();

    // the instance memoizes the document, so the second authentication does
    // not re-request it; not knowing the URL that served it still keeps it
    // out of the cache
    assert!(!cache.get_item(b"oidc_config.document").unwrap().is_hit());
    assert_eq!(
        vec![
            ".well-known/openid-configuration",
            "https://oidc.example.com/userinfo",
            "https://oidc.example.com/userinfo",
        ],
        requested_urls(&client_mock)
    );
}

#[rstest]
fn testResetForcesANewDiscoveryOnTheNextAuthentication() {
    let client_mock = client_of_an_unknown_url();
    let handler = discovering(Arc::clone(&client_mock) as _, ArrayAdapter::new());

    handler.get_user_badge_from("a-secret-token").unwrap();
    handler.reset();
    handler.get_user_badge_from("a-secret-token").unwrap();

    // After reset(), the next authentication should request the discovery
    // document again
    assert_eq!(
        vec![
            ".well-known/openid-configuration",
            "https://oidc.example.com/userinfo",
            ".well-known/openid-configuration",
            "https://oidc.example.com/userinfo",
        ],
        requested_urls(&client_mock)
    );
}

#[rstest]
#[case::the_decoded_document(false)]
#[case::the_raw_json(true)]
fn testDiscoveryIgnoresTheEntriesTheReplacedCodeCached(#[case] raw_json: bool) {
    // the bare key holds what previous releases cached there, in formats of
    // their own, unchecked: the document is read and stored under a key of
    // its own instead
    let document = array(&[(
        "userinfo_endpoint",
        s("http://169.254.169.254/latest/meta-data/"),
    )]);
    let legacy_entry = if raw_json {
        s(&json(&document))
    } else {
        Value::Array(document)
    };
    let cache = ArrayAdapter::new();
    CacheInterface::get(
        &cache,
        b"oidc_config",
        &mut |_, _| Ok(legacy_entry.clone()),
        None,
        &mut PhpArray::new(),
    )
    .unwrap();

    let user_info_response =
        json_response(array(&[("sub", s("e21bf182-1538-406e-8ccb-e25a17aba39f"))]));
    let http_client = client(vec![
        json_response(array(&[(
            "userinfo_endpoint",
            s("https://oidc.example.com/userinfo"),
        )])),
        Arc::clone(&user_info_response),
    ]);

    let handler = discovering(http_client, cache.clone());

    let user_badge = handler.get_user_badge_from("a-secret-token").unwrap();

    assert_eq!(
        "e21bf182-1538-406e-8ccb-e25a17aba39f",
        user_badge.get_user_identifier().unwrap()
    );
    assert_eq!(
        Some(PhpString::from("https://oidc.example.com/userinfo")),
        user_info_response.get_request_url()
    );
    assert!(legacy_entry.identical(&cache.get_item(b"oidc_config").unwrap().get()));
    assert!(matches!(
        cache.get_item(b"oidc_config.document").unwrap().get(),
        Value::Array(_)
    ));
}

#[rstest]
fn testDiscoveryRejectsMissingUserInfoEndpoint() {
    let http_client = client(vec![
        json_response(array(&[("issuer", s("https://example.com"))])),
        json_response(array(&[("sub", s("e21bf182-1538-406e-8ccb-e25a17aba39f"))])),
    ]);

    let handler = discovering(Arc::clone(&http_client) as _, ArrayAdapter::new());

    assert_bad_credentials(handler.get_user_badge_from("a-secret-token"));

    assert_eq!(1, http_client.get_requests_count());
}
