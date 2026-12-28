//! `Tests\Authenticator\Oidc\OidcClientTest`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/Oidc/OidcClientTest.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::jose::base64url_encode;
use php2rs_rustfony_security_http::authenticator::oidc::{OidcClient, OidcClientInterface};
use php2rs_rustfony_security_http::exception::OIDC_INVALID_GRANT_EXCEPTION;
use php2rs_rustfony_security_http::oauth2::client_authentication::{
    ClientAuthenticationInterface, ClientSecretJwt, ClientSecretPost, NoClientAuthentication,
    SelfSignedTlsClientAuth, TlsClientAuth,
};
use php2rs_rustfony_security_http::oauth2::dpop::DpopProofFactory;
use rstest::rstest;
use sha2::Digest;
use symfony_http_client::contracts::{HttpClientInterface, Response, ResponseStream};
use symfony_http_client::exception;
use symfony_http_client::mock_http_client::MockHttpClient;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_http_client::scoping_http_client::ScopingHttpClient;
use symfony_security_core::Error;

use crate::oidc_support::{
    Recorded, Recorder, array_at, at, decode_payload, ec_jwk, json_response, json_response_with,
    merge, mock_clock, provider_discovery, shared, string_at,
};

const TOKEN_URL: &str = "https://provider.example.com/token";
const MTLS_TOKEN_URL: &str = "https://mtls.provider.example.com/token";
const REVOCATION_URL: &str = "https://provider.example.com/revoke";
const REDIRECT_URI: &str = "https://app.example.com/callback";

fn certificate() -> PhpArray {
    php_array![
        "local_cert" => "/path/to/client.pem",
        "local_pk" => "/path/to/client.key",
        "passphrase" => Value::Null,
    ]
}

fn configuration() -> PhpArray {
    php_array![
        "token_endpoint" => TOKEN_URL,
        "userinfo_endpoint" => "https://provider.example.com/userinfo",
        "issuer" => "https://provider.example.com",
    ]
}

fn with_aliases(aliases: PhpArray) -> PhpArray {
    merge(
        &configuration(),
        &php_array!["mtls_endpoint_aliases" => aliases],
    )
}

fn mtls_configuration() -> PhpArray {
    with_aliases(php_array![
        "token_endpoint" => MTLS_TOKEN_URL,
        "userinfo_endpoint" => "https://mtls.provider.example.com/userinfo",
    ])
}

/// A provider that announces its token endpoint and `$endpoint`.
fn announcing(endpoint: &str, url: &str) -> PhpArray {
    php_array!["token_endpoint" => TOKEN_URL, endpoint => url]
}

/// `$this->createMock(HttpClientInterface::class)`: keeps the options as the
/// client under test gave them, where a `MockHttpClient` changes them.
struct RawClient {
    inner: Arc<MockHttpClient>,
    requests: Mutex<Vec<Recorded>>,
}

impl RawClient {
    fn answering(responses: Vec<Arc<MockResponse>>) -> Arc<Self> {
        let (inner, _) = answering(responses);
        Arc::new(Self {
            inner,
            requests: Mutex::default(),
        })
    }

    /// The one request.
    fn once(&self) -> Recorded {
        let requests = self.requests.lock().unwrap();
        assert_eq!(1, requests.len());
        requests[0].clone()
    }
}

impl HttpClientInterface for RawClient {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> exception::Result<Response> {
        self.requests.lock().unwrap().push(Recorded {
            method: method.to_owned(),
            url: String::from_utf8_lossy(url).into_owned(),
            options: options.clone(),
        });
        self.inner.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.inner.stream(responses, timeout)
    }

    fn with_options(&self, _: PhpArray) -> exception::Result<Self> {
        unreachable!("withOptions() is not expected")
    }
}

/// `$this->createMock(ClientAuthenticationInterface::class)`:
/// `authenticate()` runs the closure and records its other arguments.
struct StubAuthentication {
    method: &'static str,
    authenticate: Box<dyn Fn(PhpArray) -> PhpArray + Send + Sync>,
    calls: Mutex<Vec<(String, String)>>,
}

impl StubAuthentication {
    fn new(
        method: &'static str,
        authenticate: impl Fn(PhpArray) -> PhpArray + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            method,
            authenticate: Box::new(authenticate),
            calls: Mutex::default(),
        })
    }

    /// `expects($this->once())->with('test-client-id', TOKEN_URL)`.
    fn assert_called_once(&self) {
        assert_eq!(
            vec![("test-client-id".to_owned(), TOKEN_URL.to_owned())],
            *self.calls.lock().unwrap()
        );
    }
}

impl ClientAuthenticationInterface for StubAuthentication {
    fn authenticate(
        &self,
        client_id: &str,
        token_endpoint: &str,
        options: PhpArray,
    ) -> Result<PhpArray, Error> {
        self.calls
            .lock()
            .unwrap()
            .push((client_id.to_owned(), token_endpoint.to_owned()));
        Ok((self.authenticate)(options))
    }

    fn get_method(&self) -> &str {
        self.method
    }
}

/// The arguments of `new OidcClient(...)`.
struct Arguments {
    configuration: PhpArray,
    authentication: Arc<dyn ClientAuthenticationInterface>,
    certificate: PhpArray,
    dpop: bool,
}

impl Default for Arguments {
    fn default() -> Self {
        Self::authenticating(ClientSecretPost::new("test-client-secret").unwrap())
    }
}

impl Arguments {
    fn authenticating(authentication: impl ClientAuthenticationInterface + 'static) -> Self {
        Self::authenticating_with(Arc::new(authentication))
    }

    fn authenticating_with(authentication: Arc<dyn ClientAuthenticationInterface>) -> Self {
        Self {
            configuration: configuration(),
            authentication,
            certificate: PhpArray::new(),
            dpop: false,
        }
    }

    /// A client that presents its certificate to a provider with aliases.
    fn mtls(authentication: impl ClientAuthenticationInterface + 'static) -> Self {
        Self {
            configuration: mtls_configuration(),
            certificate: certificate(),
            ..Self::authenticating(authentication)
        }
    }

    /// `createDpopClient()`: a public client with a proof factory.
    fn dpop() -> Self {
        Self {
            dpop: true,
            ..Self::authenticating(NoClientAuthentication)
        }
    }

    fn discovering(self, configuration: PhpArray) -> Self {
        Self {
            configuration,
            ..self
        }
    }

    fn over(self, http_client: Arc<dyn HttpClientInterface>) -> OidcClient {
        let factory = self
            .dpop
            .then(|| Arc::new(DpopProofFactory::new(ec_jwk(), "ES256", None).unwrap()));
        OidcClient::new(
            http_client,
            provider_discovery(self.configuration),
            "test-client-id",
            self.authentication,
            self.certificate,
            factory,
        )
    }

    /// The provider gives these responses, in turn.
    fn answered(self, responses: Vec<Arc<MockResponse>>) -> (OidcClient, Recorder) {
        let (http_client, recorder) = answering(responses);
        (self.over(shared(&http_client)), recorder)
    }
}

fn answering(responses: Vec<Arc<MockResponse>>) -> (Arc<MockHttpClient>, Recorder) {
    let recorder = Recorder::default();
    let responses = Mutex::new(VecDeque::from(responses));
    let http_client = recorder.client(None, move |request| {
        responses.lock().unwrap().pop_front().unwrap_or_else(|| {
            panic!("The client made more requests than the test answers: {request:?}")
        })
    });
    (http_client, recorder)
}

fn exchange_code(client: &OidcClient) -> Result<PhpArray, Error> {
    client.exchange_code("auth-code", REDIRECT_URI, None)
}

fn exchange_code_with_verifier(client: &OidcClient) -> Result<PhpArray, Error> {
    client.exchange_code("auth-code", REDIRECT_URI, Some("a-code-verifier"))
}

fn refresh_token(client: &OidcClient) -> Result<PhpArray, Error> {
    client.refresh_token("refresh-123", &[])
}

fn fetch_user_info(client: &OidcClient) -> Result<PhpArray, Error> {
    client.fetch_user_info("access-token")
}

type Operation = fn(&OidcClient) -> Result<PhpArray, Error>;

fn assert_failure<T: std::fmt::Debug>(result: Result<T, Error>, message: &str) -> Error {
    let e = result.unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert!(e.message.contains(message), "{e:?}");
    e
}

/// The operation is refused, and no request is made.
fn assert_refused_before_any_request(arguments: Arguments, operation: Operation, message: &str) {
    let (client, recorder) = arguments.answered(Vec::new());

    assert_failure(operation(&client), message);
    assert_eq!(0, recorder.requests().len());
}

fn token_response(access_token: &str) -> Arc<MockResponse> {
    json_response(php_array!["access_token" => access_token])
}

fn typed_token_response(access_token: &str, token_type: &str) -> Arc<MockResponse> {
    json_response(php_array!["access_token" => access_token, "token_type" => token_type])
}

fn user_info_response(sub: &str) -> Arc<MockResponse> {
    json_response(php_array!["sub" => sub])
}

fn empty_response() -> Arc<MockResponse> {
    MockResponse::new("", php_array!["http_code" => 200])
}

fn refused_connection() -> Arc<MockResponse> {
    MockResponse::new("", php_array!["error" => "Connection refused."])
}

/// The payloads of the proofs, `None` for a request without one.
fn proofs(recorder: &Recorder) -> Vec<Option<PhpArray>> {
    recorder
        .requests()
        .iter()
        .map(|request| request.header("dpop").map(|proof| decode_payload(&proof)))
        .collect()
}

/// The nonces of the proofs, `None` for a proof without one.
fn nonces(recorder: &Recorder) -> Vec<Option<String>> {
    proofs(recorder)
        .iter()
        .map(|proof| {
            let proof = proof.as_ref().expect("a proof");
            proof
                .contains_key(&Key::from("nonce"))
                .then(|| string_at(proof, "nonce"))
        })
        .collect()
}

fn nonce_1() -> Vec<Option<String>> {
    vec![None, Some("nonce-1".to_owned())]
}

/// `['error' => 'use_dpop_nonce']`, with the nonce to use.
fn nonce_required() -> Arc<MockResponse> {
    json_response_with(
        php_array!["error" => "use_dpop_nonce"],
        php_array![
            "http_code" => 400,
            "response_headers" => php_array!["DPoP-Nonce" => "nonce-1"],
        ],
    )
}

#[rstest]
fn testExchangeCode() {
    let http_client = RawClient::answering(vec![json_response(php_array![
        "access_token" => "access-123",
        "id_token" => "id-token-abc",
    ])]);

    let tokens = exchange_code(&Arguments::default().over(http_client.clone())).unwrap();

    let request = http_client.once();
    assert_eq!("POST", request.method);
    assert_eq!(TOKEN_URL, request.url);
    let body = array_at(&request.options, "body");
    assert_eq!("authorization_code", string_at(&body, "grant_type"));
    assert_eq!("auth-code", string_at(&body, "code"));
    assert_eq!(REDIRECT_URI, string_at(&body, "redirect_uri"));
    assert_eq!("test-client-id", string_at(&body, "client_id"));
    assert_eq!(Value::Int(0), at(&request.options, "max_redirects"));
    assert_eq!("access-123", string_at(&tokens, "access_token"));
    assert_eq!("id-token-abc", string_at(&tokens, "id_token"));
}

#[rstest]
fn testExchangeCodeWithCodeVerifier() {
    let http_client = RawClient::answering(vec![token_response("access-123")]);

    Arguments::default()
        .over(http_client.clone())
        .exchange_code("auth-code", REDIRECT_URI, Some("my-code-verifier"))
        .unwrap();

    let request = http_client.once();
    assert_eq!("POST", request.method);
    assert_eq!(TOKEN_URL, request.url);
    assert_eq!(
        "my-code-verifier",
        string_at(&array_at(&request.options, "body"), "code_verifier")
    );
}

#[rstest]
fn testTheTokenRequestIsMadeWithTheOptionsTheClientAuthenticationReturns() {
    let authentication = StubAuthentication::new("", |_| {
        php_array![
            "body" => php_array!["signed" => "assertion"],
            "headers" => php_array!["X-Client: yes"],
        ]
    });
    let (client, recorder) = Arguments::authenticating_with(authentication.clone())
        .answered(vec![token_response("access-123")]);

    exchange_code(&client).unwrap();

    authentication.assert_called_once();
    let request = &recorder.requests()[0];
    assert_eq!("signed=assertion", string_at(&request.options, "body"));
    assert_eq!(Some("X-Client: yes".to_owned()), request.header("x-client"));
}

#[rstest]
fn testGetClientAuthenticationMethodReportsTheMethodOfItsClientAuthentication() {
    let method = |arguments: Arguments| {
        let (client, _) = arguments.answered(Vec::new());
        client.get_client_authentication_method()
    };

    assert_eq!("client_secret_post", method(Arguments::default()));
    assert_eq!(
        "none",
        method(Arguments::authenticating(NoClientAuthentication))
    );
}

#[rstest]
fn testExchangeCodeThrowsWhenEndpointMissing() {
    assert_refused_before_any_request(
        Arguments::default().discovering(
            php_array!["userinfo_endpoint" => "https://provider.example.com/userinfo"],
        ),
        exchange_code,
        "does not announce any \"token_endpoint\"",
    );
}

/// The client secret and the tokens travel through the token endpoint.
///
/// A discovery document announcing a plain HTTP endpoint takes their
/// confidentiality away.
#[rstest]
fn testExchangeCodeRejectsAnInsecureTokenEndpoint() {
    assert_refused_before_any_request(
        Arguments::default()
            .discovering(php_array!["token_endpoint" => "http://provider.example.com/token"]),
        exchange_code,
        "must use HTTPS",
    );
}

#[rstest]
fn testExchangeCodeConvertsTransportErrorsToAuthenticationException() {
    let (client, _) = Arguments::default().answered(vec![refused_connection()]);

    assert_failure(
        exchange_code(&client),
        "The OIDC token endpoint request failed",
    );
}

/// The `UserInfo` endpoint is a protected resource.
///
/// It takes the access token as a bearer credential, so the client
/// authentication has no say in that request.
#[rstest]
fn testFetchUserInfoUsesTheAccessTokenAndNoClientAuthentication() {
    let authentication = StubAuthentication::new("", |options| options);
    let http_client = RawClient::answering(vec![json_response(
        php_array!["sub" => "123", "email" => "test@example.com"],
    )]);
    let client = Arguments::authenticating_with(authentication.clone()).over(http_client.clone());

    let claims = fetch_user_info(&client).unwrap();

    assert_eq!(0, authentication.calls.lock().unwrap().len());
    let request = http_client.once();
    assert_eq!("GET", request.method);
    assert_eq!("https://provider.example.com/userinfo", request.url);
    assert_eq!(2, request.options.len());
    assert_eq!("access-token", string_at(&request.options, "auth_bearer"));
    assert_eq!(Value::Int(0), at(&request.options, "max_redirects"));
    assert_eq!("123", string_at(&claims, "sub"));
    assert_eq!("test@example.com", string_at(&claims, "email"));
}

#[rstest]
fn testFetchUserInfoThrowsWhenEndpointMissing() {
    assert_refused_before_any_request(
        Arguments::default().discovering(php_array!["token_endpoint" => TOKEN_URL]),
        fetch_user_info,
        "does not announce any \"userinfo_endpoint\"",
    );
}

#[rstest]
fn testFetchUserInfoRejectsAnInsecureUserInfoEndpoint() {
    assert_refused_before_any_request(
        Arguments::default()
            .discovering(php_array!["userinfo_endpoint" => "http://provider.example.com/userinfo"]),
        fetch_user_info,
        "must use HTTPS",
    );
}

#[rstest]
fn testFetchUserInfoConvertsTransportErrorsToAuthenticationException() {
    let (client, _) = Arguments::default().answered(vec![refused_connection()]);

    assert_failure(
        fetch_user_info(&client),
        "The OIDC userinfo endpoint request failed",
    );
}

#[rstest]
fn testRefreshToken() {
    let (client, recorder) = Arguments::default().answered(vec![json_response(php_array![
        "access_token" => "access-456",
        "refresh_token" => "refresh-456",
        "expires_in" => 300,
    ])]);

    let tokens = refresh_token(&client).unwrap();

    let request = &recorder.requests()[0];
    assert_eq!(TOKEN_URL, request.url);
    let body = request.body();
    assert_eq!("refresh_token", string_at(&body, "grant_type"));
    assert_eq!("refresh-123", string_at(&body, "refresh_token"));
    assert_eq!("test-client-id", string_at(&body, "client_id"));
    assert_eq!("test-client-secret", string_at(&body, "client_secret"));
    assert!(!body.contains_key(&Key::from("scope")));
    assert_eq!("access-456", string_at(&tokens, "access_token"));
    assert_eq!("refresh-456", string_at(&tokens, "refresh_token"));
    assert_eq!(Value::Int(0), at(&request.options, "max_redirects"));
}

#[rstest]
fn testTheRefreshRequestIsMadeWithTheOptionsTheClientAuthenticationReturns() {
    let authentication = StubAuthentication::new("", |_| {
        php_array![
            "body" => php_array!["grant_type" => "refresh_token"],
            "auth_basic" => "test-client-id:test-client-secret",
        ]
    });
    let (client, recorder) = Arguments::authenticating_with(authentication.clone())
        .answered(vec![token_response("access-456")]);

    refresh_token(&client).unwrap();

    authentication.assert_called_once();
    let request = &recorder.requests()[0];
    assert_eq!(
        "grant_type=refresh_token",
        string_at(&request.options, "body")
    );
    // base64_encode('test-client-id:test-client-secret')
    assert_eq!(
        Some("Authorization: Basic dGVzdC1jbGllbnQtaWQ6dGVzdC1jbGllbnQtc2VjcmV0".to_owned()),
        request.header("authorization")
    );
}

#[rstest]
fn testRefreshTokenNarrowsTheScopes() {
    let (client, recorder) = Arguments::default().answered(vec![token_response("access-456")]);

    client
        .refresh_token("refresh-123", &["openid", "profile"])
        .unwrap();

    assert_eq!(
        "openid profile",
        string_at(&recorder.requests()[0].body(), "scope")
    );
}

/// Only `invalid_grant` says the refresh token is gone for good.
///
/// RFC 6749, Section 5.2 makes it the only failure a caller may act on by
/// ending the session.
#[rstest]
fn testRefreshTokenReportsAnInvalidGrantOnItsOwn() {
    let (client, _) = Arguments::default().answered(vec![json_response_with(
        php_array!["error" => "invalid_grant", "error_description" => "Token is not active"],
        php_array!["http_code" => 400],
    )]);

    let e = assert_failure(
        refresh_token(&client),
        "The OIDC provider rejected the refresh token",
    );
    assert!(e.is_a(OIDC_INVALID_GRANT_EXCEPTION), "{e:?}");
}

/// The refresh fails, and the refresh token is not said to be gone.
fn assert_plain_failure(response: Arc<MockResponse>) {
    let (client, _) = Arguments::default().answered(vec![response]);

    let e = assert_failure(
        refresh_token(&client),
        "The OIDC token endpoint request failed",
    );
    assert!(!e.is_a(OIDC_INVALID_GRANT_EXCEPTION), "{e:?}");
}

#[rstest]
fn testRefreshTokenReportsAnotherProviderErrorAsAPlainFailure() {
    assert_plain_failure(json_response_with(
        php_array!["error" => "invalid_client"],
        php_array!["http_code" => 401],
    ));
}

#[rstest]
fn testRefreshTokenReportsAnUnreachableProviderAsAPlainFailure() {
    assert_plain_failure(MockResponse::new(
        "Service Unavailable",
        php_array!["http_code" => 503],
    ));
}

#[rstest]
fn testRefreshTokenRejectsAnInsecureTokenEndpoint() {
    assert_refused_before_any_request(
        Arguments::default()
            .discovering(php_array!["token_endpoint" => "http://provider.example.com/token"]),
        refresh_token,
        "must use HTTPS",
    );
}

/// The one request of the operation goes to `$url`.
fn assert_requested(arguments: Arguments, operation: Operation, url: &str) {
    let (client, recorder) = arguments.answered(vec![token_response("access-123")]);

    operation(&client).unwrap();

    assert_eq!(vec![url], recorder.urls());
}

#[rstest]
fn testTheTokenRequestIsMadeToTheMtlsAlias() {
    assert_requested(
        Arguments::mtls(TlsClientAuth),
        exchange_code,
        MTLS_TOKEN_URL,
    );
}

#[rstest]
fn testTheRefreshRequestIsMadeToTheMtlsAlias() {
    assert_requested(
        Arguments::mtls(SelfSignedTlsClientAuth),
        refresh_token,
        MTLS_TOKEN_URL,
    );
}

#[rstest]
fn testTheTokenRequestOfAClientAuthenticatingWithASecretIsMadeToTheMtlsAlias() {
    assert_requested(
        Arguments::mtls(ClientSecretPost::new("test-client-secret").unwrap()),
        exchange_code,
        MTLS_TOKEN_URL,
    );
}

#[rstest]
fn testTheTokenRequestOfAClientAuthenticationOfItsOwnIsMadeToTheMtlsAlias() {
    let authentication = StubAuthentication::new("tls_client_auth", |options| options);

    assert_requested(
        Arguments {
            authentication,
            ..Arguments::mtls(TlsClientAuth)
        },
        exchange_code,
        MTLS_TOKEN_URL,
    );
}

#[rstest]
fn testFetchUserInfoIsMadeToTheMtlsAlias() {
    let (client, recorder) =
        Arguments::mtls(TlsClientAuth).answered(vec![user_info_response("123")]);

    let claims = fetch_user_info(&client).unwrap();

    assert_eq!("123", string_at(&claims, "sub"));
    let request = &recorder.requests()[0];
    assert_eq!("https://mtls.provider.example.com/userinfo", request.url);
    assert_eq!(
        Some("Authorization: Bearer access-token".to_owned()),
        request.header("authorization")
    );
}

/// The endpoint having no alias is no reason to drop the certificate.
#[rstest]
fn testFetchUserInfoIsMadeToTheAnnouncedEndpointWhenItHasNoMtlsAlias() {
    let (client, recorder) = Arguments::mtls(TlsClientAuth)
        .discovering(with_aliases(php_array!["token_endpoint" => MTLS_TOKEN_URL]))
        .answered(vec![user_info_response("123")]);

    fetch_user_info(&client).unwrap();

    let request = &recorder.requests()[0];
    assert_eq!("https://provider.example.com/userinfo", request.url);
    assert_eq!(
        "/path/to/client.pem",
        string_at(&request.options, "local_cert")
    );
}

#[rstest]
fn testTheMtlsAliasesAreIgnoredByAClientPresentingNoCertificate() {
    assert_requested(
        Arguments::default().discovering(mtls_configuration()),
        exchange_code,
        TOKEN_URL,
    );
}

#[rstest]
#[case::token_plain_http(
    exchange_code,
    "token_endpoint",
    Value::from("http://mtls.provider.example.com/token")
)]
#[case::token_empty(exchange_code, "token_endpoint", Value::from(""))]
#[case::token_null(exchange_code, "token_endpoint", Value::Null)]
#[case::refresh_plain_http(
    refresh_token,
    "token_endpoint",
    Value::from("http://mtls.provider.example.com/token")
)]
#[case::userinfo_plain_http(
    fetch_user_info,
    "userinfo_endpoint",
    Value::from("http://mtls.provider.example.com/userinfo")
)]
#[case::userinfo_null(fetch_user_info, "userinfo_endpoint", Value::Null)]
fn testAnUnusableMtlsAliasIsRefusedBeforeAnyRequest(
    #[case] operation: Operation,
    #[case] endpoint: &str,
    #[case] alias: Value,
) {
    assert_refused_before_any_request(
        Arguments::mtls(TlsClientAuth).discovering(with_aliases(php_array![endpoint => alias])),
        operation,
        &format!(
            "The \"mtls_endpoint_aliases.{endpoint}\" announced by the OIDC provider must be an HTTPS URL."
        ),
    );
}

#[rstest]
fn testNoClientCertificateIsAddedToTheRequestOfAClientHoldingNone() {
    let (client, recorder) = Arguments::authenticating(TlsClientAuth)
        .discovering(mtls_configuration())
        .answered(vec![token_response("access-123")]);

    exchange_code(&client).unwrap();

    assert_eq!(
        Value::Null,
        at(&recorder.requests()[0].options, "local_cert")
    );
}

#[rstest]
#[case::token(exchange_code)]
#[case::refresh(refresh_token)]
#[case::userinfo(fetch_user_info)]
fn testTheCertificateIsPresentedOnEveryRequestToTheProvider(#[case] operation: Operation) {
    let (client, recorder) = Arguments::mtls(TlsClientAuth).answered(vec![json_response(
        php_array!["access_token" => "access-123", "sub" => "123"],
    )]);

    operation(&client).unwrap();

    let options = &recorder.requests()[0].options;
    assert_eq!("/path/to/client.pem", string_at(options, "local_cert"));
    assert_eq!("/path/to/client.key", string_at(options, "local_pk"));
}

#[rstest]
fn testTheCertificateWinsOverTheOptionsOfAScopedHttpClient() {
    let (http_client, recorder) = answering(vec![token_response("access-123")]);
    let raw_client = RawClient {
        inner: http_client,
        requests: Mutex::default(),
    };
    let scoped = ScopingHttpClient::new(
        raw_client,
        vec![(
            "https://mtls\\.provider\\.example\\.com/".to_owned(),
            php_array!["local_cert" => "/path/to/another.pem"],
        )],
        None,
    )
    .unwrap();

    exchange_code(&Arguments::mtls(TlsClientAuth).over(Arc::new(scoped))).unwrap();

    assert_eq!(
        "/path/to/client.pem",
        string_at(&recorder.requests()[0].options, "local_cert")
    );
}

/// RFC 9449, Section 5: the token request carries a proof, and what comes back
/// is bound to the key it names.
#[rstest]
fn testATokenRequestCarriesAProofOfTheKey() {
    let (client, recorder) =
        Arguments::dpop().answered(vec![typed_token_response("access-123", "DPoP")]);

    exchange_code_with_verifier(&client).unwrap();

    let proof = proofs(&recorder)[0].clone().unwrap();
    assert_eq!("POST", string_at(&proof, "htm"));
    assert_eq!(TOKEN_URL, string_at(&proof, "htu"));
    assert!(!proof.contains_key(&Key::from("nonce")));
}

#[rstest]
fn testARefreshCarriesAProofOfTheKey() {
    let (client, recorder) =
        Arguments::dpop().answered(vec![typed_token_response("access-456", "DPoP")]);

    refresh_token(&client).unwrap();

    let proof = proofs(&recorder)[0].clone().unwrap();
    assert_eq!(TOKEN_URL, string_at(&proof, "htu"));
}

/// Section 7.1: a bound token is presented under the `DPoP` scheme, and the
/// proof names it.
#[rstest]
fn testUserInfoPresentsTheTokenUnderTheDpopSchemeWithItsDigest() {
    let (client, recorder) = Arguments::dpop().answered(vec![user_info_response("user-1")]);

    client.fetch_user_info("access-123").unwrap();

    assert_eq!(
        Some("Authorization: DPoP access-123".to_owned()),
        recorder.requests()[0].header("authorization")
    );
    let proof = proofs(&recorder)[0].clone().unwrap();
    assert_eq!("GET", string_at(&proof, "htm"));
    assert_eq!(
        base64url_encode(&sha2::Sha256::digest(b"access-123")),
        string_at(&proof, "ath")
    );
}

#[rstest]
fn testUserInfoStaysABearerTokenWithoutDpop() {
    let http_client = RawClient::answering(vec![user_info_response("user-1")]);
    let client = Arguments::authenticating(NoClientAuthentication).over(http_client.clone());

    assert_eq!(
        php_array!["sub" => "user-1"],
        client.fetch_user_info("access-123").unwrap()
    );

    let options = http_client.once().options;
    assert_eq!("access-123", string_at(&options, "auth_bearer"));
    assert!(!options.contains_key(&Key::from("headers")));
}

/// Section 8: a provider may refuse a proof until it carries a nonce of its
/// own.
#[rstest]
fn testARequestRefusedForWantOfANonceIsSentAgainWithIt() {
    let (client, recorder) = Arguments::dpop().answered(vec![
        nonce_required(),
        typed_token_response("access-123", "DPoP"),
    ]);

    let tokens = exchange_code_with_verifier(&client).unwrap();

    assert_eq!("access-123", string_at(&tokens, "access_token"));
    assert_eq!(nonce_1(), nonces(&recorder));
}

/// Section 9: a resource server asks for a nonce in its challenge rather than
/// in a JSON body.
#[rstest]
fn testAUserInfoRequestRefusedForWantOfANonceIsSentAgainWithIt() {
    let challenge = "DPoP error=\"use_dpop_nonce\", error_description=\"Resource server requires nonce in DPoP proof\"";
    let refusal = MockResponse::new(
        "",
        php_array![
            "http_code" => 401,
            "response_headers" => php_array![
                "WWW-Authenticate" => challenge,
                "DPoP-Nonce" => "nonce-1",
            ],
        ],
    );
    let (client, recorder) =
        Arguments::dpop().answered(vec![refusal, user_info_response("user-1")]);

    let claims = client.fetch_user_info("access-123").unwrap();

    assert_eq!(php_array!["sub" => "user-1"], claims);
    assert_eq!(nonce_1(), nonces(&recorder));
}

/// A client assertion carries a `jti` the provider remembers, so the retry is
/// a new request.
#[rstest]
fn testTheRetryAuthenticatesTheClientAgain() {
    let assertions = Arc::new(Mutex::new(Vec::new()));
    let made = Arc::clone(&assertions);
    let authentication = StubAuthentication::new("private_key_jwt", move |options| {
        let mut made = made.lock().unwrap();
        let assertion = format!("assertion-{}", made.len());
        let body = merge(
            &array_at(&options, "body"),
            &php_array!["client_assertion" => assertion.as_str()],
        );
        made.push(assertion);
        merge(&options, &php_array!["body" => body])
    });
    let (client, _) = Arguments {
        authentication,
        ..Arguments::dpop()
    }
    .answered(vec![
        nonce_required(),
        typed_token_response("access-123", "DPoP"),
    ]);

    exchange_code_with_verifier(&client).unwrap();

    assert_eq!(
        vec!["assertion-0", "assertion-1"],
        *assertions.lock().unwrap()
    );
}

/// A provider that keeps refusing is not retried forever: the caller reads the
/// refusal.
#[rstest]
fn testARequestIsNotSentAgainWhenTheProviderNamesNoNewNonce() {
    let (client, recorder) = Arguments::dpop().answered(vec![json_response_with(
        php_array!["error" => "use_dpop_nonce"],
        php_array!["http_code" => 400],
    )]);

    assert_failure(exchange_code_with_verifier(&client), "");

    assert_eq!(1, proofs(&recorder).len());
}

/// The nonce the provider last named is kept for the requests that follow.
#[rstest]
fn testTheNonceIsKeptForTheNextRequest() {
    let (client, recorder) = Arguments::dpop().answered(vec![
        json_response_with(
            php_array!["access_token" => "access-123", "token_type" => "DPoP"],
            php_array!["response_headers" => php_array!["DPoP-Nonce" => "nonce-1"]],
        ),
        user_info_response("user-1"),
    ]);

    exchange_code_with_verifier(&client).unwrap();
    client.fetch_user_info("access-123").unwrap();

    assert_eq!(nonce_1(), nonces(&recorder));
}

/// The provider answers the operation with this token response, which the
/// client refuses.
fn assert_token_refused(
    arguments: Arguments,
    operation: Operation,
    response: Arc<MockResponse>,
    message: &str,
) {
    let (client, _) = arguments.answered(vec![response]);

    assert_failure(operation(&client), message);
}

/// RFC 9449, Section 5: a provider "MAY elect to issue access tokens that are
/// not `DPoP` bound, which is signaled to the client with a value of Bearer in
/// the `token_type`".
///
/// "The client MUST discard the response in this case if this protection is
/// deemed important for the security of the application", and holding a key to
/// bind the token to is what deems it important: the unbound token is refused
/// instead of being used.
#[rstest]
fn testATokenTheProviderDidNotBindIsRefused() {
    assert_token_refused(
        Arguments::dpop(),
        exchange_code_with_verifier,
        typed_token_response("access-123", "Bearer"),
        "it did not bind the access token to the key of this client (RFC 9449, Section 5)",
    );
}

#[rstest]
fn testATokenResponseNamingNoTypeIsRefusedWhenTheTokenIsToBeBound() {
    assert_token_refused(
        Arguments::dpop(),
        exchange_code_with_verifier,
        token_response("access-123"),
        "a \"token_type\" of \"null\"",
    );
}

#[rstest]
fn testARefreshedTokenTheProviderDidNotBindIsRefused() {
    assert_token_refused(
        Arguments::dpop(),
        refresh_token,
        typed_token_response("access-456", "Bearer"),
        "it did not bind the access token to the key of this client",
    );
}

/// The type is compared as RFC 6749, Section 5.1 defines it, case
/// insensitively.
#[rstest]
fn testTheTokenTypeIsReadWhateverItsCase() {
    let (client, _) = Arguments::dpop().answered(vec![typed_token_response("access-123", "dpop")]);

    let tokens = exchange_code_with_verifier(&client).unwrap();

    assert_eq!("access-123", string_at(&tokens, "access_token"));
}

/// RFC 6749, Section 7.1: "The client MUST NOT use an access token if it does
/// not understand the token type.".
///
/// A client presenting bearer tokens cannot use a bound one, and sending it as
/// a bearer token is what RFC 9449, Section 7.2 has the resource server
/// reject.
#[rstest]
fn testAClientPresentingBearerTokensRefusesATokenOfAnotherType() {
    assert_token_refused(
        Arguments::authenticating(NoClientAuthentication),
        exchange_code_with_verifier,
        typed_token_response("access-123", "DPoP"),
        "issued an access token of the \"DPoP\" type, which this client cannot use",
    );
}

/// A provider leaving `token_type` out is handing out a token to be used as a
/// bearer token, which is what clients have always done with it.
#[rstest]
fn testAClientPresentingBearerTokensAcceptsAResponseNamingNoType() {
    let (client, _) = Arguments::authenticating(NoClientAuthentication)
        .answered(vec![token_response("access-123")]);

    let tokens = exchange_code_with_verifier(&client).unwrap();

    assert_eq!("access-123", string_at(&tokens, "access_token"));
}

/// RFC 9449, Section 9: "nonces will be only accepted by the server that
/// issued them".
///
/// The provider and a protected resource are not the same server, so the nonce
/// of one is never sent to the other: it would be refused, and cost a round
/// trip every time the client alternates between them.
#[rstest]
fn testTheNonceOfOneServerIsNotSentToAnother() {
    let (client, recorder) = Arguments::dpop()
        .discovering(merge(
            &configuration(),
            &php_array!["userinfo_endpoint" => "https://resource.example.com/userinfo"],
        ))
        .answered(vec![
            json_response_with(
                php_array!["access_token" => "access-123", "token_type" => "DPoP"],
                php_array!["response_headers" => php_array!["DPoP-Nonce" => "provider-nonce"]],
            ),
            typed_token_response("access-456", "DPoP"),
            user_info_response("user-1"),
        ]);

    exchange_code_with_verifier(&client).unwrap();
    refresh_token(&client).unwrap();
    client.fetch_user_info("access-456").unwrap();

    assert_eq!(
        vec![None, Some("provider-nonce".to_owned()), None],
        nonces(&recorder)
    );
}

#[rstest]
fn testRequestPostsAClientAuthenticatedFormToTheAnnouncedEndpoint() {
    let http_client = RawClient::answering(vec![empty_response()]);
    let client = Arguments::default()
        .discovering(announcing("revocation_endpoint", REVOCATION_URL))
        .over(http_client.clone());

    let response = client
        .request(
            "revocation_endpoint",
            &php_array!["token" => "a-refresh-token", "token_type_hint" => "refresh_token"],
            PhpArray::new(),
        )
        .unwrap();

    assert_eq!(200, response.get_status_code().unwrap());
    let request = http_client.once();
    assert_eq!("POST", request.method);
    assert_eq!(REVOCATION_URL, request.url);
    assert_eq!(
        php_array![
            "client_id" => "test-client-id",
            "token" => "a-refresh-token",
            "token_type_hint" => "refresh_token",
            "client_secret" => "test-client-secret",
        ],
        array_at(&request.options, "body")
    );
    assert_eq!(Value::Int(0), at(&request.options, "max_redirects"));
}

/// Revokes `a-refresh-token`; the answer is not looked at.
fn revoke(client: &OidcClient) -> Result<PhpArray, Error> {
    client
        .request(
            "revocation_endpoint",
            &php_array!["token" => "a-refresh-token"],
            PhpArray::new(),
        )
        .map(|_| PhpArray::new())
}

#[rstest]
fn testRequestThrowsWhenTheProviderAnnouncesNoSuchEndpoint() {
    assert_refused_before_any_request(
        Arguments::default(),
        revoke,
        "does not announce any \"revocation_endpoint\"",
    );
}

#[rstest]
fn testRequestRejectsAnInsecureEndpoint() {
    assert_refused_before_any_request(
        Arguments::default().discovering(announcing(
            "revocation_endpoint",
            "http://provider.example.com/revoke",
        )),
        revoke,
        "must use HTTPS",
    );
}

/// RFC 9449, Section 5 carries a proof on a token request and on no other.
#[rstest]
fn testRequestCarriesNoProofOutsideTheTokenEndpoint() {
    let (client, recorder) = Arguments {
        dpop: true,
        ..Arguments::default()
    }
    .discovering(announcing("revocation_endpoint", REVOCATION_URL))
    .answered(vec![
        empty_response(),
        typed_token_response("access-123", "DPoP"),
    ]);

    revoke(&client).unwrap();
    client
        .request(
            "token_endpoint",
            &php_array!["grant_type" => "client_credentials"],
            PhpArray::new(),
        )
        .unwrap();

    let proofs = proofs(&recorder);
    assert!(proofs[0].is_none());
    assert!(proofs[1].is_some());
}

#[rstest]
fn testRequestIsMadeToTheMutualTlsAliasOfTheEndpoint() {
    let url = "https://mtls.provider.example.com/revoke";
    let discovery = merge(
        &announcing("revocation_endpoint", REVOCATION_URL),
        &php_array!["mtls_endpoint_aliases" => php_array!["revocation_endpoint" => url]],
    );

    assert_requested(
        Arguments::mtls(TlsClientAuth).discovering(discovery),
        revoke,
        url,
    );
}

/// RFC 9701, Section 4: a signed introspection response is only served to a
/// request announcing it.
#[rstest]
fn testRequestIsMadeWithTheOptionsItIsGiven() {
    let url = "https://provider.example.com/introspect";
    let headers = php_array!["Accept" => "application/token-introspection+jwt"];
    let http_client = RawClient::answering(vec![json_response(php_array!["active" => true])]);

    Arguments::default()
        .discovering(announcing("introspection_endpoint", url))
        .over(http_client.clone())
        .request(
            "introspection_endpoint",
            &php_array!["token" => "a-token"],
            php_array!["headers" => headers.clone()],
        )
        .unwrap();

    let request = http_client.once();
    assert_eq!("POST", request.method);
    assert_eq!(url, request.url);
    assert_eq!(headers, array_at(&request.options, "headers"));
}

#[rstest]
fn testRequestKeepsItsOwnBodyOverTheOneTheOptionsCarry() {
    let http_client = RawClient::answering(vec![empty_response()]);

    Arguments::default()
        .discovering(announcing("revocation_endpoint", REVOCATION_URL))
        .over(http_client.clone())
        .request(
            "revocation_endpoint",
            &php_array!["token" => "a-token"],
            php_array![
                "body" => php_array!["token" => "another-token"],
                "max_redirects" => 5,
            ],
        )
        .unwrap();

    let options = http_client.once().options;
    assert_eq!(
        php_array![
            "client_id" => "test-client-id",
            "token" => "a-token",
            "client_secret" => "test-client-secret",
        ],
        array_at(&options, "body")
    );
    assert_eq!(Value::Int(0), at(&options, "max_redirects"));
}

/// RFC 9449, Section 10.1: a pushed authorization request may carry a proof.
#[rstest]
fn testRequestCarriesAProofToThePushedAuthorizationRequestEndpoint() {
    let endpoint = "pushed_authorization_request_endpoint";
    let (client, recorder) = Arguments {
        dpop: true,
        ..Arguments::default()
    }
    .discovering(announcing(endpoint, "https://provider.example.com/par"))
    .answered(vec![json_response(php_array![
        "request_uri" => "urn:ietf:params:oauth:request_uri:x",
        "expires_in" => 60,
    ])]);

    client
        .request(
            endpoint,
            &php_array!["response_type" => "code"],
            PhpArray::new(),
        )
        .unwrap();

    assert!(proofs(&recorder)[0].is_some());
}

/// A public client holds the token it revokes and the device code it redeems.
#[rstest]
fn testAPublicClientReachesAnEndpointThatRedeemsNoAuthorizationCode() {
    let (client, recorder) = Arguments::authenticating(NoClientAuthentication)
        .discovering(announcing("revocation_endpoint", REVOCATION_URL))
        .answered(vec![empty_response(), token_response("access-123")]);

    client
        .request(
            "revocation_endpoint",
            &php_array!["token" => "refresh-123", "token_type_hint" => "refresh_token"],
            PhpArray::new(),
        )
        .unwrap();
    client
        .request(
            "token_endpoint",
            &php_array![
                "grant_type" => "urn:ietf:params:oauth:grant-type:device_code",
                "device_code" => "device-123",
            ],
            PhpArray::new(),
        )
        .unwrap();

    assert_eq!(2, recorder.requests().len());
}

/// Keyed on the endpoint being called, a revocation would name the revocation
/// URL as its audience, which a provider checking it against its token
/// endpoint refuses. No discovery is given to the assertion, which is the
/// `audience: token_endpoint` option.
#[rstest]
fn testTheAssertionOfARequestNamesTheTokenEndpointWhateverIsRequested() {
    let http_client = RawClient::answering(vec![empty_response()]);
    let authentication = ClientSecretJwt::new(
        "a-client-secret-long-enough-for-hs256",
        "HS256",
        60,
        mock_clock("now"),
        None,
    )
    .unwrap();
    let client = Arguments::authenticating(authentication)
        .discovering(announcing("revocation_endpoint", REVOCATION_URL))
        .over(http_client.clone());

    revoke(&client).unwrap();

    let request = http_client.once();
    assert_eq!(REVOCATION_URL, request.url);
    let assertion = string_at(&array_at(&request.options, "body"), "client_assertion");
    assert_eq!(TOKEN_URL, string_at(&decode_payload(&assertion), "aud"));
}
