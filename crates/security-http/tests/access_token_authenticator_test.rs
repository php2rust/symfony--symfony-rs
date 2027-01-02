//! Port of `Tests/Authenticator/AccessTokenAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/AccessTokenAuthenticatorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::dpop::exception::{
    INVALID_DPOP_PROOF_EXCEPTION, invalid_dpop_proof,
};
use php2rs_rustfony_security_http::access_token::{
    AccessTokenExtractorInterface, AccessTokenHandlerInterface, Challenge,
    HeaderAccessTokenExtractor, SenderConstraintInterface,
};
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::access_token_authenticator::SCOPE_ATTRIBUTE;
use php2rs_rustfony_security_http::authenticator::passport::badge::UserBadge;
use php2rs_rustfony_security_http::authenticator::{AccessTokenAuthenticator, FallbackUserLoader};
use php2rs_rustfony_security_http::entry_point::AuthenticationEntryPointInterface;
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::UserRef;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_translation::{ArrayLoader, Translator};

use crate::common::{collect_unsupported_reasons, create_request, response_header, security_error};
use crate::form_login_authenticator_test::in_memory_provider;

/// `new InMemoryUserProvider(['test' => ['password' => 's$cr$t']])`.
#[fixture]
fn user_provider() -> Arc<dyn UserProviderInterface> {
    Arc::new(in_memory_provider())
}

/// `$this->createMock(AccessTokenExtractorInterface::class)`: the token
/// it gives, and the URIs of the requests it was called with.
struct MockExtractor {
    token: Option<&'static str>,
    calls: Mutex<Vec<String>>,
}

impl MockExtractor {
    fn returning(token: Option<&'static str>) -> Arc<Self> {
        Arc::new(Self {
            token,
            calls: Mutex::default(),
        })
    }
}

impl AccessTokenExtractorInterface for MockExtractor {
    fn class(&self) -> &'static str {
        "Mock_AccessTokenExtractorInterface"
    }

    fn extract_access_token(&self, request: &mut Request) -> Result<Option<String>, Throwable> {
        self.calls
            .lock()
            .unwrap()
            .push(request.get_uri().unwrap().to_string_lossy().into_owned());
        Ok(self.token.map(str::to_owned))
    }
}

/// The badge `getUserBadgeFrom()` gives.
#[derive(Clone, Copy)]
enum Badge {
    /// `new UserBadge('john', static fn () => new InMemoryUser('john',
    /// null))`.
    John,
    /// `new UserBadge('test')`.
    WithoutLoader,
    /// `new UserBadge('test', new FallbackUserLoader(static fn () => new
    /// InMemoryUser('john', null)))`.
    Fallback,
}

fn john() -> UserRef {
    Arc::new(InMemoryUser::new(Some("john"), None, Vec::new(), true).unwrap())
}

/// `$this->createMock(AccessTokenHandlerInterface::class)`.
struct MockHandler {
    badge: Badge,
    calls: Mutex<Vec<String>>,
}

impl AccessTokenHandlerInterface for MockHandler {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, Error> {
        self.calls.lock().unwrap().push(access_token.to_owned());
        match self.badge {
            Badge::John => UserBadge::with_loader("john", |_, _| Ok(Some(john()))),
            Badge::WithoutLoader => UserBadge::new("test", None, None, None),
            Badge::Fallback => UserBadge::with_fallback_loader(
                "test",
                FallbackUserLoader::new(|_, _| Ok(Some(john()))),
            ),
        }
    }
}

/// `Request::create('/test')`.
fn request() -> RequestHandle {
    Handle::new(Request::create("/test").unwrap())
}

#[test]
fn testAuthenticateWithoutAccessToken() {
    let request = request();

    let access_token_extractor = MockExtractor::returning(None);

    let authenticator = AccessTokenAuthenticator::new(
        Arc::new(MockHandler {
            badge: Badge::John,
            calls: Mutex::default(),
        }),
        access_token_extractor.clone(),
        None,
        None,
        None,
        None,
    );

    let Err(e) = authenticator.authenticate(&request) else {
        panic!("a BadCredentialsException");
    };
    let e = security_error(&e);
    assert!(e.is_a("BadCredentialsException"));
    assert_eq!("Invalid credentials.", e.message);
    assert_eq!(
        vec!["http://localhost/test".to_owned()],
        *access_token_extractor.calls.lock().unwrap()
    );
}

/// The user identifier of the passport for the badge `getUserBadgeFrom()`
/// gives.
fn authenticate(user_provider: Arc<dyn UserProviderInterface>, badge: Badge) -> String {
    let request = request();

    let access_token_handler = Arc::new(MockHandler {
        badge,
        calls: Mutex::default(),
    });
    let access_token_extractor = MockExtractor::returning(Some("test"));

    let authenticator = AccessTokenAuthenticator::new(
        access_token_handler.clone(),
        access_token_extractor.clone(),
        Some(user_provider),
        None,
        None,
        None,
    );

    let mut passport = authenticator.authenticate(&request).unwrap();

    assert_eq!(1, access_token_extractor.calls.lock().unwrap().len());
    assert_eq!(
        vec!["test".to_owned()],
        *access_token_handler.calls.lock().unwrap()
    );
    passport.get_user().unwrap().get_user_identifier()
}

#[rstest]
fn testAuthenticateWithoutProvider(user_provider: Arc<dyn UserProviderInterface>) {
    assert_eq!("john", authenticate(user_provider, Badge::John));
}

#[rstest]
fn testAuthenticateWithoutUserLoader(user_provider: Arc<dyn UserProviderInterface>) {
    assert_eq!("test", authenticate(user_provider, Badge::WithoutLoader));
}

#[rstest]
fn testAuthenticateWithUserLoader(user_provider: Arc<dyn UserProviderInterface>) {
    assert_eq!("john", authenticate(user_provider, Badge::John));
}

#[rstest]
fn testAuthenticateWithFallbackUserLoader(user_provider: Arc<dyn UserProviderInterface>) {
    assert_eq!("test", authenticate(user_provider, Badge::Fallback));
}

#[rstest]
#[case::token("Bearer token", Some("token"))]
#[case::lower_case_scheme("bearer Token", Some("Token"))]
#[case::upper_case_scheme("BEARER token", Some("token"))]
#[case::dots("Bearer mF_9.B5f-4.1JqM", Some("mF_9.B5f-4.1JqM"))]
#[case::padding(
    "Bearer d3JvbmdfcmVnZXhwX2V4bWFwbGU=",
    Some("d3JvbmdfcmVnZXhwX2V4bWFwbGU=")
)]
#[case::space("Bearer Not Valid", None)]
#[case::parentheses("Bearer (NotOK123)", None)]
fn testAccessTokenHeaderRegex(#[case] input: &str, #[case] expected_token: Option<&str>) {
    // Given
    let extractor = HeaderAccessTokenExtractor::default();
    let mut request = Request::create_with(
        "/test",
        Create {
            method: Some("GET".into()),
            server: php_array!["HTTP_AUTHORIZATION" => input],
            ..Default::default()
        },
    )
    .unwrap();

    // When
    let token = extractor.extract_access_token(&mut request).unwrap();

    // Then
    assert_eq!(expected_token, token.as_deref());
}

/// `$this->createStub(AccessTokenHandlerInterface::class)` with the claims
/// of the badge: `new UserBadge('test', null, $claims)`.
struct ClaimsHandler(Option<PhpArray>);

impl AccessTokenHandlerInterface for ClaimsHandler {
    fn get_user_badge_from(&self, _: &str) -> Result<UserBadge, Error> {
        UserBadge::new(
            "test",
            Some(Arc::new(|_: &str, _: Option<&PhpArray>| Ok(Some(john())))),
            self.0.clone(),
            None,
        )
    }
}

/// `new AccessTokenAuthenticator($handler, $extractor, realm: $realm)`.
fn authenticator_for(
    handler: ClaimsHandler,
    extractor: HeaderAccessTokenExtractor,
    realm: Option<&str>,
) -> AccessTokenAuthenticator {
    AccessTokenAuthenticator::new(
        Arc::new(handler),
        Arc::new(extractor),
        None,
        None,
        None,
        realm,
    )
}

/// The same with the default extractor.
fn header_authenticator(realm: Option<&str>) -> AccessTokenAuthenticator {
    authenticator_for(
        ClaimsHandler(None),
        HeaderAccessTokenExtractor::default(),
        realm,
    )
}

/// `new HeaderAccessTokenExtractor('Authorization', 'DPoP')`.
fn dpop_extractor() -> HeaderAccessTokenExtractor {
    HeaderAccessTokenExtractor::new("Authorization", "DPoP")
}

/// `$authenticator->onAuthenticationFailure(Request::create($uri),
/// $exception)`.
fn failure(authenticator: &AccessTokenAuthenticator, uri: &str, exception: &Error) -> Response {
    let request = create_request(uri, "GET", PhpArray::new());
    authenticator
        .on_authentication_failure(&request, exception)
        .unwrap()
        .unwrap()
        .with(Clone::clone)
}

/// `$authenticator->start(Request::create($uri), $exception)`.
fn start(
    authenticator: &AccessTokenAuthenticator,
    uri: &str,
    exception: Option<&Error>,
) -> Response {
    let request = create_request(uri, "GET", PhpArray::new());
    authenticator.start(&request, exception).unwrap()
}

/// `$response->headers->get('WWW-Authenticate')`.
fn challenge(response: &Response) -> String {
    response_header(response, "WWW-Authenticate").unwrap()
}

fn bad_credentials() -> Error {
    Error::new(Class::BadCredentials, "")
}

/// A request whose `Authorization` header is `value`.
fn authorized_request(value: &str) -> RequestHandle {
    create_request("/test", "GET", php_array!["HTTP_AUTHORIZATION" => value])
}

#[test]
fn testAuthenticateHeaderOfTheFailureResponse() {
    let authenticator = header_authenticator(Some("My API"));

    let response = failure(&authenticator, "/test", &bad_credentials());

    assert_eq!(401, response.get_status_code());
    assert_eq!(
        r#"Bearer realm="My API",error="invalid_token",error_description="Invalid credentials.""#,
        challenge(&response)
    );
}

/// `provideResourceMetadataUris()`.
#[rstest]
#[case::none_configured(
    None,
    r#"Bearer error="invalid_token",error_description="Invalid credentials.""#
)]
#[case::a_path_is_resolved_against_the_request(
    Some("/.well-known/oauth-protected-resource"),
    r#"Bearer error="invalid_token",error_description="Invalid credentials.",resource_metadata="https://api.example.com/.well-known/oauth-protected-resource""#
)]
#[case::an_absolute_url_is_advertised_as_is(
    Some("https://other.example.com/.well-known/oauth-protected-resource/api"),
    r#"Bearer error="invalid_token",error_description="Invalid credentials.",resource_metadata="https://other.example.com/.well-known/oauth-protected-resource/api""#
)]
fn testAuthenticateHeaderAdvertisesTheResourceMetadata(
    #[case] resource_metadata_uri: Option<&str>,
    #[case] expected: &str,
) {
    let authenticator =
        header_authenticator(None).with_resource_metadata_uri(resource_metadata_uri);

    let response = failure(
        &authenticator,
        "https://api.example.com/test",
        &bad_credentials(),
    );

    assert_eq!(expected, challenge(&response));
}

#[test]
fn testTheChallengeOfARequestCarryingNoTokenHoldsNoErrorCode() {
    let authenticator = header_authenticator(Some("My API"))
        .with_resource_metadata_uri(Some("/.well-known/oauth-protected-resource"));

    let response = start(&authenticator, "https://api.example.com/foo", None);

    assert_eq!(401, response.get_status_code());
    assert_eq!(
        r#"Bearer realm="My API",resource_metadata="https://api.example.com/.well-known/oauth-protected-resource""#,
        challenge(&response)
    );
}

/// `$this->createMock(SenderConstraintInterface::class)`: keeps the calls
/// of `check()`; its challenge is the one of a `DPoP` constraint.
#[derive(Default)]
struct MockSenderConstraint {
    checks: Mutex<Vec<(RequestHandle, String, PhpArray)>>,
}

impl SenderConstraintInterface for MockSenderConstraint {
    fn check(
        &self,
        request: &RequestHandle,
        access_token: &str,
        claims: &PhpArray,
    ) -> Result<(), Throwable> {
        self.checks.lock().unwrap().push((
            request.clone(),
            access_token.to_owned(),
            claims.clone(),
        ));
        Ok(())
    }

    fn get_challenge(&self, exception: Option<&Error>) -> Challenge {
        Challenge {
            scheme: "DPoP".to_owned(),
            parameters: if exception.is_some_and(|e| e.is_a(INVALID_DPOP_PROOF_EXCEPTION)) {
                php_array!["error" => "invalid_dpop_proof", "algs" => "ES256"]
            } else {
                php_array!["algs" => "ES256"]
            },
        }
    }
}

/// `['sub' => 'test', 'cnf' => ['jkt' => 'a-thumbprint']]`.
fn bound_claims() -> PhpArray {
    php_array!["sub" => "test", "cnf" => php_array!["jkt" => "a-thumbprint"]]
}

#[test]
fn testTheSenderConstraintIsCheckedWithTheTokenAndTheClaimsItWasRead() {
    let request = authorized_request("DPoP an-access-token");

    let sender_constraint = Arc::new(MockSenderConstraint::default());
    let authenticator =
        authenticator_for(ClaimsHandler(Some(bound_claims())), dpop_extractor(), None)
            .with_sender_constraint(Some(sender_constraint.clone()));

    authenticator.authenticate(&request).unwrap();

    let checks = sender_constraint.checks.lock().unwrap();
    assert_eq!(1, checks.len());
    assert!(checks[0].0.same(&request));
    assert_eq!("an-access-token", checks[0].1);
    assert_eq!(bound_claims(), checks[0].2);
}

#[test]
fn testADpopBoundTokenIsRefusedWithoutSenderConstraint() {
    let authenticator = authenticator_for(
        ClaimsHandler(Some(bound_claims())),
        HeaderAccessTokenExtractor::default(),
        None,
    );

    let e = authenticator
        .authenticate(&authorized_request("Bearer an-access-token"))
        .unwrap_err();
    let e = security_error(&e);
    assert!(e.is_a("BadCredentialsException"));
    assert_eq!(
        "The access token is bound to a DPoP key and cannot be used as a bearer token (RFC 9449, Section 7.2).",
        e.message
    );
}

#[test]
fn testTheChallengeOfAFirewallWithASenderConstraintNamesItsSchemeAndItsParameters() {
    let authenticator = authenticator_for(ClaimsHandler(None), dpop_extractor(), Some("My API"))
        .with_sender_constraint(Some(Arc::new(MockSenderConstraint::default())));

    let response = failure(&authenticator, "/test", &invalid_dpop_proof("", None));

    assert_eq!(401, response.get_status_code());
    assert_eq!(
        r#"DPoP realm="My API",error="invalid_dpop_proof",error_description="Invalid credentials.",algs="ES256""#,
        challenge(&response)
    );
}

#[test]
fn testTheChallengeOfARequestCarryingNoTokenNamesTheSchemeItIsPresentedUnder() {
    let authenticator = authenticator_for(ClaimsHandler(None), dpop_extractor(), None)
        .with_sender_constraint(Some(Arc::new(MockSenderConstraint::default())));

    assert_eq!(
        r#"DPoP algs="ES256""#,
        challenge(&start(&authenticator, "/test", None))
    );
}

#[test]
fn testTheChallengeOfAFirewallThatPinsNothingIsTheBareScheme() {
    let response = start(
        &header_authenticator(None),
        "https://api.example.com/foo",
        None,
    );

    assert_eq!("Bearer", challenge(&response));
}

#[test]
fn testTheFailureResponseTellsWhyInItsBody() {
    let response = failure(&header_authenticator(None), "/test", &bad_credentials());

    assert_eq!(
        "Invalid credentials.",
        response.get_content().unwrap().to_string_lossy()
    );
    assert_eq!(
        "text/plain",
        response_header(&response, "Content-Type").unwrap()
    );
}

/// `new InsufficientAuthenticationException()`.
fn insufficient_authentication() -> Error {
    Error::new(Class::InsufficientAuthentication, "")
}

#[test]
fn testTheResponseOfARequestCarryingNoTokenTellsWhyInItsBody() {
    let response = start(
        &header_authenticator(None),
        "/test",
        Some(&insufficient_authentication()),
    );

    assert_eq!(
        "Not privileged to request the resource.",
        response.get_content().unwrap().to_string_lossy()
    );
    assert_eq!(
        "text/plain",
        response_header(&response, "Content-Type").unwrap()
    );
}

#[test]
fn testTheBodyOfTheResponseOfARequestCarryingNoTokenIsTranslated() {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_loader("array", Arc::new(ArrayLoader));
    translator
        .add_resource(
            "array",
            Value::Array(php_array!["Not privileged to request the resource." => "foo"]),
            "en",
            Some("security"),
        )
        .unwrap();

    let authenticator = header_authenticator(None);
    authenticator.set_translator(Some(Arc::new(translator)));

    let response = start(
        &authenticator,
        "/test",
        Some(&insufficient_authentication()),
    );
    assert_eq!("foo", response.get_content().unwrap().to_string_lossy());
}

/// `$authenticator->createToken($passport, 'main')->getAttribute(SCOPE_ATTRIBUTE)`.
fn scope_attribute(claims: Option<PhpArray>) -> Value {
    let authenticator = authenticator_for(
        ClaimsHandler(claims),
        HeaderAccessTokenExtractor::default(),
        None,
    );
    let mut passport = authenticator
        .authenticate(&authorized_request("Bearer VALID_ACCESS_TOKEN"))
        .unwrap();

    authenticator
        .create_token(&mut passport, "main")
        .unwrap()
        .get_attribute(SCOPE_ATTRIBUTE)
        .unwrap()
}

/// A list of strings.
fn strings(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|&v| Value::from(v))))
}

/// `provideScopeClaims()`.
#[rstest]
#[case::the_space_delimited_scope_claim(php_array!["scope" => "openid profile:read"], &["openid", "profile:read"])]
#[case::a_single_scope(php_array!["scope" => "openid"], &["openid"])]
#[case::scopes_separated_by_more_than_one_space(php_array!["scope" => " openid \t profile:read "], &["openid", "profile:read"])]
#[case::a_scope_granted_twice(php_array!["scope" => "openid openid"], &["openid"])]
#[case::the_scope_claim_as_a_list(php_array!["scope" => strings(&["openid", "profile:read"])], &["openid", "profile:read"])]
#[case::the_scp_claim_some_providers_use_instead(php_array!["scp" => strings(&["openid", "profile:read"])], &["openid", "profile:read"])]
#[case::scope_wins_over_scp(php_array!["scope" => "openid", "scp" => strings(&["profile:read"])], &["openid"])]
#[case::an_empty_scope_falls_back_on_scp(php_array!["scope" => "", "scp" => "profile:read"], &["profile:read"])]
#[case::no_scope_claim_at_all(php_array!["sub" => "john"], &[])]
#[case::a_scope_claim_of_an_unexpected_type(php_array!["scope" => 42], &[])]
#[case::a_list_holding_values_that_are_not_scopes(
    php_array!["scope" => PhpArray::list([Value::from("openid"), Value::Int(42), Value::Null])],
    &["openid"]
)]
fn testTheGrantedScopesAreExposedAsATokenAttribute(
    #[case] claims: PhpArray,
    #[case] expected_scopes: &[&str],
) {
    assert_eq!(strings(expected_scopes), scope_attribute(Some(claims)));
}

#[test]
fn testTheScopeAttributeIsSetOnATokenBuiltFromABadgeWithoutAttributes() {
    assert_eq!(strings(&[]), scope_attribute(None));
}

#[test]
fn testUnsupportedReasons() {
    let authenticator = header_authenticator(None);

    let request = request();
    let reasons = collect_unsupported_reasons(&request);

    assert_eq!(Some(false), authenticator.supports(&request).unwrap());
    assert_eq!(
        vec![
            "the \"Symfony\\Component\\Security\\Http\\AccessToken\\HeaderAccessTokenExtractor\" extractor found no access token in the request"
        ],
        reasons.all()
    );

    let request = authorized_request("Bearer VALID_ACCESS_TOKEN");
    let reasons = collect_unsupported_reasons(&request);

    assert_eq!(None, authenticator.supports(&request).unwrap());
    assert_eq!(0, reasons.all().len());
}
