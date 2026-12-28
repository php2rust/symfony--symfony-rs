//! `Tests\Authenticator\OidcLoginAuthenticatorTest`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/OidcLoginAuthenticatorTest.php

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::jose::base64url_encode;
use php2rs_rustfony_security_http::authentication::{
    AuthenticationSuccessHandlerInterface, AuthenticatorInterface,
};
use php2rs_rustfony_security_http::authenticator::oidc::oidc_signature_verifier::OidcSignatureVerifierOptions;
use php2rs_rustfony_security_http::authenticator::oidc::{
    OidcClientInterface, OidcIdToken, OidcSignatureVerifier,
};
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    UserBadge, remember_me_badge, user_badge,
};
use php2rs_rustfony_security_http::authenticator::{
    OidcLoginAuthenticator, OidcLoginAuthenticatorArguments,
};
use php2rs_rustfony_security_http::entry_point::{
    AuthenticationEntryPointInterface, ReAuthenticationEntryPointInterface,
};
use php2rs_rustfony_security_http::event::OidcAuthorizationRequestEvent;
use php2rs_rustfony_security_http::oauth2::dpop::DpopProofFactory;
use rstest::rstest;
use sha2::Digest;
use symfony_cache::ArrayAdapter;
use symfony_clock::{Clock, PsrClockInterface};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_http_client::contracts::Response as HttpResponse;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{Throwable, message_of};
use symfony_security_core::Error;
use symfony_security_core::authentication::authentication_method;
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::exception::Class;
use symfony_security_core::user::user_provider_interface::{
    AttributesBasedUserProviderInterface, UserProviderInterface,
};
use symfony_security_core::user::{InMemoryUser, OidcUserProvider, UserRef};

use crate::common::{
    StubFailureHandler, collect_unsupported_reasons, create_request, http_utils, mock_session,
    post_request,
};
use crate::oidc_support::{
    array_at, at, client, ec_jwk, es256, fake_jws, instance_of, json, jwks_response, merge,
    mock_clock, provider_discovery, published_jwk, shared, sign, string_at, timestamp, without,
};

const ISSUER: &str = "https://provider.example.com";
const STATE: &str = "0123456789abcdef0123456789abcdef";
const NONCE: &str = "fedcba9876543210fedcba9876543210";
const PREFIX: &str = "_security.oidc_login.main.attempt.";
const NOW: &str = "2026-09-06 12:00:00";

const AUTHENTICATION_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException";

fn configuration() -> PhpArray {
    php_array![
        "authorization_endpoint" => "https://provider.example.com/authorize",
        "token_endpoint" => "https://provider.example.com/token",
        "issuer" => ISSUER,
        "userinfo_endpoint" => "https://provider.example.com/userinfo",
        "jwks_uri" => "https://provider.example.com/jwks",
    ]
}

/// `$this->createMock(OidcClientInterface::class)`.
#[derive(Default)]
struct StubOidcClient {
    method: &'static str,
    /// What `exchangeCode()` gives, in turn; a `RuntimeException` after them.
    tokens: Mutex<VecDeque<PhpArray>>,
    /// What `fetchUserInfo()` gives; `None` when it must not be called.
    user_info: Option<PhpArray>,
    /// The arguments of `exchangeCode()`.
    exchanges: Mutex<Vec<(String, String, Option<String>)>>,
    /// The access tokens of `fetchUserInfo()`.
    access_tokens: Mutex<Vec<String>>,
    method_calls: AtomicUsize,
}

impl StubOidcClient {
    fn answering(tokens: PhpArray, user_info: Option<PhpArray>) -> Self {
        Self {
            tokens: Mutex::new(VecDeque::from([tokens])),
            user_info,
            ..Self::default()
        }
    }

    fn authenticating_with(method: &'static str) -> Self {
        Self {
            method,
            ..Self::default()
        }
    }
}

impl OidcClientInterface for StubOidcClient {
    fn request(&self, _: &str, _: &PhpArray, _: PhpArray) -> Result<HttpResponse, Error> {
        unreachable!("request() is not expected")
    }

    fn exchange_code(
        &self,
        code: &str,
        redirect_uri: &str,
        code_verifier: Option<&str>,
    ) -> Result<PhpArray, Error> {
        self.exchanges.lock().unwrap().push((
            code.to_owned(),
            redirect_uri.to_owned(),
            code_verifier.map(str::to_owned),
        ));
        self.tokens
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| Error::php("RuntimeException", "Token exchange failed"))
    }

    fn refresh_token(&self, _: &str, _: &[&str]) -> Result<PhpArray, Error> {
        unreachable!("refreshToken() is not expected")
    }

    fn fetch_user_info(&self, access_token: &str) -> Result<PhpArray, Error> {
        self.access_tokens
            .lock()
            .unwrap()
            .push(access_token.to_owned());
        Ok(self
            .user_info
            .clone()
            .expect("fetchUserInfo() must not be called"))
    }

    fn get_client_authentication_method(&self) -> String {
        self.method_calls.fetch_add(1, Ordering::SeqCst);
        self.method.to_owned()
    }
}

/// `$this->createStub(AuthenticationSuccessHandlerInterface::class)`, which
/// gives this response.
struct RespondingSuccessHandler(ResponseHandle);

impl AuthenticationSuccessHandlerInterface for RespondingSuccessHandler {
    fn on_authentication_success(
        &self,
        _: &RequestHandle,
        _: &TokenRef,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(Some(self.0.clone()))
    }
}

/// The arguments of `createAuthenticator()`, and what `setUp()` makes.
struct Arguments {
    oidc_client: Arc<StubOidcClient>,
    configuration: PhpArray,
    success_response: ResponseHandle,
    options: PhpArray,
    user_provider: Arc<dyn UserProviderInterface>,
    authorization_params: Vec<(&'static str, &'static str)>,
    verifies_signature: bool,
    clock: Option<Arc<dyn PsrClockInterface>>,
    event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    dpop_proof_factory: Option<Arc<DpopProofFactory>>,
}

impl Default for Arguments {
    fn default() -> Self {
        Self::over(StubOidcClient::default())
    }
}

impl Arguments {
    fn over(oidc_client: StubOidcClient) -> Self {
        Self {
            oidc_client: Arc::new(oidc_client),
            configuration: configuration(),
            success_response: ResponseHandle::new(Response::default()),
            options: PhpArray::new(),
            user_provider: Arc::new(OidcUserProvider),
            authorization_params: Vec::new(),
            verifies_signature: false,
            clock: None,
            event_dispatcher: None,
            dpop_proof_factory: None,
        }
    }

    /// The provider gives these tokens and this `UserInfo` document.
    fn answering(tokens: PhpArray, user_info: Option<PhpArray>) -> Self {
        Self::over(StubOidcClient::answering(tokens, user_info))
    }

    /// The provider logs "user-42" in, with these claims in the ID token.
    fn logging_in(claims: &PhpArray) -> Self {
        Self::answering(tokens(claims), Some(user_42()))
    }

    fn with_options(options: PhpArray) -> Self {
        Self::default().options(options)
    }

    fn options(self, options: PhpArray) -> Self {
        Self { options, ..self }
    }

    fn at_now(self) -> Self {
        Self {
            clock: mock_clock(NOW),
            ..self
        }
    }

    fn build(self) -> Result<OidcLoginAuthenticator, Error> {
        let discovery = provider_discovery(self.configuration);
        let signature_verifier = self.verifies_signature.then(|| {
            let jwks = jwks_response(php_array![published_jwk()]);
            Arc::new(OidcSignatureVerifier::new(
                discovery.clone(),
                Arc::new(ArrayAdapter::default()),
                shared(&client(vec![jwks], None)),
                OidcSignatureVerifierOptions {
                    algorithms: vec!["ES256".to_owned()],
                    ..OidcSignatureVerifierOptions::default()
                },
            ))
        });

        OidcLoginAuthenticator::new(OidcLoginAuthenticatorArguments {
            http_utils: http_utils(),
            user_provider: self.user_provider,
            oidc_client: self.oidc_client,
            discovery,
            id_token: Arc::new(OidcIdToken::new(Arc::new(Clock::new(None, None)), 0)),
            client_id: "test-client-id".to_owned(),
            success_handler: Arc::new(RespondingSuccessHandler(self.success_response)),
            failure_handler: Arc::new(StubFailureHandler),
            options: self.options,
            authorization_params: self
                .authorization_params
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            signature_verifier,
            clock: self.clock,
            event_dispatcher: self.event_dispatcher,
            dpop_proof_factory: self.dpop_proof_factory,
        })
    }

    fn create(self) -> OidcLoginAuthenticator {
        self.build().unwrap()
    }

    /// `authenticate()` of the default callback request.
    fn authenticate(self) -> Result<Passport, Throwable> {
        self.create().authenticate(&callback_request())
    }

    /// The token of the default callback request.
    fn token(self) -> TokenRef {
        let authenticator = self.create();
        let mut passport = authenticator.authenticate(&callback_request()).unwrap();
        authenticator.create_token(&mut passport, "main").unwrap()
    }

    /// The parameters that `start()` sends to the provider.
    fn start(self) -> PhpArray {
        authorization_params(&self.create().start(&protected_request(), None).unwrap())
    }

    /// The parameters that `startReAuthentication()` sends to the provider.
    fn start_re_authentication(self, token: &TokenRef) -> PhpArray {
        let response = self
            .create()
            .start_re_authentication(&protected_request(), token)
            .unwrap();
        authorization_params(&response)
    }
}

fn user_42() -> PhpArray {
    php_array!["sub" => "user-42"]
}

fn build_id_token_claims(extra_claims: &PhpArray) -> PhpArray {
    let now = php2rs_compatibility_tools::value::clock::time();
    merge(
        &php_array![
            "iss" => ISSUER,
            "aud" => "test-client-id",
            "sub" => "user-42",
            "exp" => now + 3600,
            "iat" => now,
        ],
        extra_claims,
    )
}

fn rs256_token(claims: &PhpArray) -> String {
    fake_jws(
        &php_array!["alg" => "RS256", "typ" => "JWT"],
        claims,
        "fake-signature",
    )
}

fn build_id_token(extra_claims: &PhpArray) -> String {
    rs256_token(&build_id_token_claims(extra_claims))
}

/// An ID token really signed with the key the provider publishes.
fn build_signed_id_token(extra_claims: &PhpArray) -> String {
    sign(
        &json(&build_id_token_claims(extra_claims)),
        php_array!["alg" => "ES256", "kid" => "signing-key"],
        &ec_jwk(),
        es256(),
    )
}

/// The very same claims, carrying a signature the provider key does not
/// verify.
fn build_forged_id_token(extra_claims: &PhpArray) -> String {
    let token = build_signed_id_token(extra_claims);
    let (unsigned, _) = token.rsplit_once('.').unwrap();
    format!("{unsigned}.{}", base64url_encode(b"forged-signature"))
}

/// The "alg": "none" token of RFC 7519, Section 6: a JWS with no signature at
/// all.
fn build_unsecured_id_token(extra_claims: &PhpArray) -> String {
    fake_jws(
        &php_array!["alg" => "none", "typ" => "JWT"],
        &build_id_token_claims(extra_claims),
        "",
    )
}

fn nonce() -> PhpArray {
    php_array!["nonce" => NONCE]
}

/// The token response with this ID token.
fn tokens_with(id_token: &str) -> PhpArray {
    php_array!["access_token" => "access-123", "id_token" => id_token]
}

/// The token response, whose ID token has the nonce and these claims.
fn tokens(claims: &PhpArray) -> PhpArray {
    tokens_with(&build_id_token(&merge(&nonce(), claims)))
}

fn request_with(uri: &str, session: Arc<dyn SessionInterface>) -> RequestHandle {
    let request = create_request(uri, "GET", PhpArray::new());
    request.with_mut(|r| r.set_session(session));
    request
}

fn request_with_session(uri: &str) -> RequestHandle {
    request_with(uri, mock_session())
}

fn protected_request() -> RequestHandle {
    request_with_session("/protected")
}

fn session_of(request: &RequestHandle) -> Arc<dyn SessionInterface> {
    request.with_mut(|r| r.get_session().unwrap())
}

fn set_attempt(session: &dyn SessionInterface, state: &str, attempt: PhpArray) {
    session
        .set(&format!("{PREFIX}{state}"), Value::Array(attempt))
        .unwrap();
}

/// `$session->get('_security.oidc_login.main.attempt.'.$state)`.
fn attempt(session: &dyn SessionInterface, state: &str) -> Value {
    session
        .get(&format!("{PREFIX}{state}"), Value::Null)
        .unwrap()
}

fn count_attempts(session: &dyn SessionInterface) -> usize {
    let all = session.all().unwrap();
    all.keys()
        .filter(|key| key.bytes().starts_with(PREFIX.as_bytes()))
        .count()
}

/// A pending login.
fn pending(nonce: &str) -> PhpArray {
    php_array![
        "nonce" => nonce,
        "code_verifier" => "a-code-verifier",
        "redirect_uri" => "http://localhost/oidc/callback",
    ]
}

/// `createCallbackRequest()`, with more in its query string.
fn callback_request_with(query: &str) -> RequestHandle {
    let request = request_with_session(&format!(
        "/oidc/callback?code=auth-code&state={STATE}{query}"
    ));
    set_attempt(&*session_of(&request), STATE, pending(NONCE));
    request
}

fn callback_request() -> RequestHandle {
    callback_request_with("")
}

/// The same callback, posted instead of being followed as a redirect.
///
/// This is what the self-submitting page of the `form_post` response mode
/// sends.
fn posted_callback_request(parameters: PhpArray) -> RequestHandle {
    let request = post_request("/oidc/callback", parameters);
    set_attempt(&*session_of(&request), STATE, pending(NONCE));
    request
}

/// `parseAuthorizationParams($response)`.
fn authorization_params(response: &Response) -> PhpArray {
    let location = response
        .redirect_target_url()
        .expect("a RedirectResponse")
        .to_string_lossy()
        .into_owned();
    let query = location
        .strip_prefix("https://provider.example.com/authorize?")
        .expect("the authorization endpoint");
    php2rs_compatibility_tools::value::vars::parse_str(query.as_bytes())
}

fn has(params: &PhpArray, name: &str) -> bool {
    params.contains_key(&Key::from(name))
}

fn identifier(passport: &Passport) -> String {
    let badge = passport.badge::<UserBadge>(user_badge::CLASS).unwrap();
    badge.get_user_identifier().unwrap()
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
fn assert_throws<T>(result: Result<T, Throwable>, class: &str, message: &str) {
    let Err(e) = result else {
        panic!("{class} expected");
    };
    assert!(
        instance_of(&*e, class),
        "{}",
        message_of(&*e).to_string_lossy()
    );
    let actual = message_of(&*e).to_string_lossy().into_owned();
    assert!(actual.contains(message), "{actual}");
}

fn assert_refused<T>(result: Result<T, Throwable>, message: &str) {
    assert_throws(result, AUTHENTICATION_EXCEPTION, message);
}

fn assert_supports(uri: &str) {
    let request = create_request(uri, "GET", PhpArray::new());
    let supports = Arguments::default().create().supports(&request).unwrap();

    assert_eq!(Some(true), supports);
}

#[rstest]
fn testSupportsCallbackWithCode() {
    assert_supports("/oidc/callback?code=abc&state=xyz");
}

#[rstest]
fn testSupportsCallbackWithError() {
    assert_supports("/oidc/callback?error=access_denied");
}

#[rstest]
fn testDoesNotSupportWrongPath() {
    let request = create_request("/other-path?code=abc", "GET", PhpArray::new());

    assert_eq!(
        Some(false),
        Arguments::default().create().supports(&request).unwrap()
    );
}

#[rstest]
fn testUnsupportedReasons() {
    let authenticator = Arguments::default().create();

    let request = create_request("/other-path?code=abc", "GET", PhpArray::new());
    let reasons = collect_unsupported_reasons(&request);

    assert_eq!(Some(false), authenticator.supports(&request).unwrap());
    assert_eq!(
        vec![
            "the request path \"/other-path\" does not match the \"check_path\" option \"/oidc/callback\""
        ],
        reasons.all()
    );

    let request = create_request("/oidc/callback?code=abc", "GET", PhpArray::new());
    let reasons = collect_unsupported_reasons(&request);

    assert_eq!(Some(true), authenticator.supports(&request).unwrap());
    assert_eq!(0, reasons.all().len());
}

/// The route declared for the callback path carries no controller, so a
/// request getting past the authenticator would be reported as a routing
/// error.
#[rstest]
fn testSupportsTheCallbackPathWithoutAnyParameter() {
    assert_supports("/oidc/callback");
}

#[rstest]
fn testAuthenticateRejectsACallbackWithoutAnyParameter() {
    let request = request_with_session("/oidc/callback");

    assert_refused(
        Arguments::default().create().authenticate(&request),
        "Invalid OIDC state",
    );
}

#[rstest]
fn testAuthenticateRequiresASession() {
    let request = create_request("/oidc/callback?code=abc&state=xyz", "GET", PhpArray::new());

    assert_throws(
        Arguments::default().create().authenticate(&request),
        "LogicException",
        "stores the OIDC \"state\", \"nonce\" and PKCE code verifier in the session",
    );
}

#[rstest]
fn testStartRequiresASession() {
    let request = create_request("/protected", "GET", PhpArray::new());

    assert_throws(
        Arguments::default().create().start(&request, None),
        "LogicException",
        "nor on a stateless firewall",
    );
}

/// No remember-me: it would re-establish a session without contacting the `IdP`,
/// and the OIDC user provider cannot reload a user by its identifier alone.
#[rstest]
fn testAuthenticate() {
    let arguments = Arguments::answering(
        tokens(&PhpArray::new()),
        Some(php_array![
            "sub" => "user-42",
            "email" => "test@example.com",
            "name" => "Test User",
        ]),
    );
    let oidc_client = arguments.oidc_client.clone();

    let passport = arguments.authenticate().unwrap();

    assert_eq!(1, oidc_client.exchanges.lock().unwrap().len());
    assert_eq!(
        vec!["access-123"],
        *oidc_client.access_tokens.lock().unwrap()
    );
    assert_eq!("user-42", identifier(&passport));
    assert!(!passport.has_badge(remember_me_badge::CLASS));
    let Value::Array(token_data) = passport.get_attribute("oidc_token_data", Value::Null) else {
        panic!("the token data");
    };
    assert_eq!("access-123", string_at(&token_data, "access_token"));
}

#[rstest]
fn testAuthenticateVerifiesTheIdTokenSignature() {
    let passport = Arguments {
        verifies_signature: true,
        ..Arguments::answering(
            tokens_with(&build_signed_id_token(&nonce())),
            Some(user_42()),
        )
    }
    .authenticate()
    .unwrap();

    assert_eq!("user-42", identifier(&passport));
}

type IdTokenBuilder = fn(&PhpArray) -> String;

/// The attacker owns the claims: the identity and the roles they carry.
fn admin_claims() -> PhpArray {
    php_array!["nonce" => NONCE, "sub" => "admin", "roles" => php_array!["ROLE_ADMIN"]]
}

#[rstest]
#[case::forged_signature(build_forged_id_token, "The ID token signature is invalid.")]
#[case::no_signature_at_all(
    build_unsecured_id_token,
    "The ID token is not signed with any of the expected algorithms (\"ES256\")."
)]
#[case::signature_of_another_provider(
    build_id_token,
    "The ID token is not signed with any of the expected algorithms (\"ES256\")."
)]
fn testAuthenticateRejectsAnIdTokenTheProviderDidNotSign(
    #[case] build: IdTokenBuilder,
    #[case] expected_message: &str,
) {
    let arguments = Arguments {
        verifies_signature: true,
        ..Arguments::answering(tokens_with(&build(&admin_claims())), None)
    };

    assert_refused(arguments.authenticate(), expected_message);
}

/// Without a verifier, the transport security of the token endpoint request is
/// the only thing standing between the provider and a forged token: this is
/// the very behavior the `id_token_signature.required` option opts out of.
#[rstest]
#[case::forged_signature(build_forged_id_token)]
#[case::no_signature_at_all(build_unsecured_id_token)]
#[case::signature_of_another_provider(build_id_token)]
fn testAuthenticateAcceptsAnyIdTokenWhenTheSignatureIsNotVerified(#[case] build: IdTokenBuilder) {
    let passport = Arguments::answering(
        tokens_with(&build(&admin_claims())),
        Some(php_array!["sub" => "admin"]),
    )
    .authenticate()
    .unwrap();

    assert_eq!("admin", identifier(&passport));
}

/// A "roles" claim returned by the provider must not be mass-assigned onto the
/// `OidcUser` roles: the login flow always yields the default `ROLE_USER`.
#[rstest]
fn testAuthenticateDoesNotGrantRolesFromClaims() {
    let mut passport = Arguments::answering(
        tokens(&PhpArray::new()),
        Some(php_array![
            "sub" => "user-42",
            "roles" => php_array!["ROLE_ADMIN", "ROLE_SUPER_ADMIN"],
        ]),
    )
    .authenticate()
    .unwrap();

    assert_eq!(vec!["ROLE_USER"], passport.get_user().unwrap().get_roles());
}

/// A provider "userIdentifier" claim must not override the identity derived
/// from the configured identifier claim.
#[rstest]
fn testAuthenticateIgnoresProviderSuppliedIdentifierClaim() {
    let mut passport = Arguments::answering(
        tokens(&PhpArray::new()),
        Some(php_array!["sub" => "user-42", "userIdentifier" => "spoofed-identity"]),
    )
    .authenticate()
    .unwrap();

    assert_eq!(
        "user-42",
        passport.get_user().unwrap().get_user_identifier()
    );
    assert_eq!("user-42", identifier(&passport));
}

#[rstest]
fn testAuthenticateWithIdTokenDataSource() {
    let passport = Arguments::answering(
        tokens(&php_array!["sub" => "user-42", "email" => "test@example.com"]),
        None,
    )
    .options(php_array!["user_data_source" => "id_token"])
    .authenticate()
    .unwrap();

    assert_eq!("user-42", identifier(&passport));
}

/// The user provider receives that identifier, and the built-in one keeps it.
#[rstest]
fn testAuthenticateWithCustomUserIdentifierClaim() {
    let mut passport = Arguments::answering(
        tokens(&PhpArray::new()),
        Some(php_array!["sub" => "user-42", "email" => "test@example.com"]),
    )
    .options(php_array!["user_identifier_claim" => "email"])
    .authenticate()
    .unwrap();

    assert_eq!("test@example.com", identifier(&passport));
    assert_eq!(
        "test@example.com",
        passport.get_user().unwrap().get_user_identifier()
    );
}

/// Providers do send numeric values in custom claims; a non-string identifier
/// must fail authentication cleanly instead of escaping as a `TypeError`.
#[rstest]
fn testAuthenticateRejectsANonStringUserIdentifierClaim() {
    assert_refused(
        Arguments::answering(
            tokens(&PhpArray::new()),
            Some(php_array!["sub" => "user-42", "uid" => 12345]),
        )
        .options(php_array!["user_identifier_claim" => "uid"])
        .authenticate(),
        "The \"uid\" claim is missing or invalid in the OIDC response.",
    );
}

/// The "sub" binding of OIDC Core 1.0, Section 5.3.2 is what ties the
/// `UserInfo` document to the authenticated user: it holds whatever claim the
/// identifier is read from, so a swapped document cannot define the identity.
#[rstest]
fn testAuthenticateRejectsUserInfoSubMismatchWithACustomUserIdentifierClaim() {
    assert_refused(
        Arguments::answering(
            tokens(&PhpArray::new()),
            Some(php_array!["sub" => "other-user", "email" => "victim@example.com"]),
        )
        .options(php_array!["user_identifier_claim" => "email"])
        .authenticate(),
        "The \"sub\" claim from the UserInfo endpoint does not match the ID token.",
    );
}

/// A user provider that maps the "roles" claim onto roles.
#[derive(Default)]
struct RolesProvider {
    claims: Mutex<PhpArray>,
}

impl UserProviderInterface for RolesProvider {
    fn refresh_user(&self, _: &UserRef) -> Result<UserRef, Error> {
        Err(Error::new(Class::UnsupportedUser, ""))
    }

    fn supports_class(&self, _: &str) -> bool {
        unreachable!("supportsClass() is not expected")
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        self.load_user_by_identifier_with_attributes(identifier, &PhpArray::new())
    }

    fn as_attributes_based(&self) -> Option<&dyn AttributesBasedUserProviderInterface> {
        Some(self)
    }
}

impl AttributesBasedUserProviderInterface for RolesProvider {
    fn load_user_by_identifier_with_attributes(
        &self,
        identifier: &str,
        attributes: &PhpArray,
    ) -> Result<UserRef, Error> {
        *self.claims.lock().unwrap() = attributes.clone();
        let roles = array_at(attributes, "roles")
            .iter()
            .map(|(_, role)| {
                let role = role.to_php_string().unwrap();
                format!("ROLE_{}", role.to_string_lossy().to_uppercase())
            })
            .collect();
        InMemoryUser::new(Some(identifier), None, roles, true).map(InMemoryUser::into_ref)
    }
}

/// The firewall's user provider is what loads the user, and mapping claims
/// onto roles is what it is for: it receives the verified identifier and every
/// claim, including the ones the built-in OIDC provider refuses to map by
/// itself.
#[rstest]
fn testAuthenticateLoadsTheUserFromTheFirewallUserProvider() {
    let user_provider = Arc::new(RolesProvider::default());
    let user = Arguments {
        user_provider: user_provider.clone(),
        ..Arguments::answering(
            tokens(&PhpArray::new()),
            Some(php_array![
                "sub" => "user-42",
                "email" => "test@example.com",
                "roles" => php_array!["admin"],
            ]),
        )
    }
    .authenticate()
    .unwrap()
    .get_user()
    .unwrap();

    assert_eq!(
        "Symfony\\Component\\Security\\Core\\User\\InMemoryUser",
        user.class()
    );
    assert_eq!("user-42", user.get_user_identifier());
    assert_eq!(vec!["ROLE_ADMIN"], user.get_roles());
    assert_eq!(
        "test@example.com",
        string_at(&user_provider.claims.lock().unwrap(), "email")
    );
}

/// OAuth 2.0 Form Post Response Mode: the provider answers with a page that
/// submits the authorization response to the `check_path`, so the parameters
/// arrive in the body of a POST instead of the query string.
#[rstest]
fn testAuthenticateReadsAResponsePostedByTheProvider() {
    let request = posted_callback_request(
        php_array!["code" => "auth-code", "state" => STATE, "iss" => ISSUER],
    );

    let passport = Arguments::logging_in(&PhpArray::new())
        .create()
        .authenticate(&request)
        .unwrap();

    assert_eq!("user-42", identifier(&passport));
}

/// The response is the one the provider posted: a query string added to the
/// action of the form is not another half of it.
#[rstest]
fn testAuthenticateReadsNothingFromTheQueryStringOfAPostedResponse() {
    let request = posted_callback_request(php_array!["code" => "auth-code"]);
    request.with_mut(|r| {
        let query = r.query_mut();
        query.set("state", Value::from(STATE)).unwrap();
        query
            .set("iss", Value::from("https://attacker.example.com"))
            .unwrap();
    });

    assert_refused(
        Arguments::default().create().authenticate(&request),
        "Invalid OIDC state",
    );
}

/// An error response travels in the response mode that was asked for too (OIDC
/// Core 1.0, Section 3.1.2.6).
#[rstest]
fn testAuthenticateReportsAnErrorPostedByTheProvider() {
    let request = posted_callback_request(php_array![
        "state" => STATE,
        "error" => "access_denied",
        "error_description" => "User denied access",
    ]);

    assert_refused(
        Arguments::default().create().authenticate(&request),
        "OIDC provider returned an error: \"User denied access\"",
    );
}

#[rstest]
fn testAuthenticateWithInvalidState() {
    let request = callback_request();
    request.with_mut(|r| {
        r.query_mut()
            .set("state", Value::from("wrong-state"))
            .unwrap();
    });

    assert_refused(
        Arguments::default().create().authenticate(&request),
        "Invalid OIDC state",
    );
}

/// Login CSRF: an attacker-crafted callback with an empty "state" must not
/// pass when the victim's session holds no state (empty === empty would
/// otherwise match).
#[rstest]
fn testAuthenticateRejectsEmptyStateWhenNoneStored() {
    let request = request_with_session("/oidc/callback?code=attacker-code&state=");

    assert_refused(
        Arguments::default().create().authenticate(&request),
        "Invalid OIDC state",
    );
}

/// RFC 9207: the "iss" authorization response parameter names the provider
/// that issued the response, and must be the expected one.
#[rstest]
fn testAuthenticateAcceptsTheIssParameterOfTheExpectedIssuer() {
    let passport = Arguments::logging_in(&PhpArray::new())
        .create()
        .authenticate(&callback_request_with(
            "&iss=https%3A%2F%2Fprovider.example.com",
        ))
        .unwrap();

    assert_eq!("user-42", identifier(&passport));
}

/// The response of another provider is rejected before any request is sent to
/// the token endpoint (mix-up attack), and the attempt is consumed anyway.
#[rstest]
fn testAuthenticateRejectsTheIssParameterOfAnotherIssuer() {
    let arguments = Arguments::default();
    let oidc_client = arguments.oidc_client.clone();
    let request = callback_request_with("&iss=https%3A%2F%2Fevil.example.com");

    assert_refused(
        arguments.create().authenticate(&request),
        "The OIDC callback \"iss\" parameter does not match the expected issuer.",
    );

    assert_eq!(0, oidc_client.exchanges.lock().unwrap().len());
    assert_eq!(0, count_attempts(&*session_of(&request)));
}

/// A provider announcing support sends the parameter on every response, so a
/// callback without it did not come from it.
#[rstest]
fn testAuthenticateRequiresTheIssParameterWhenTheProviderSupportsIt() {
    let arguments = Arguments {
        configuration: merge(
            &configuration(),
            &php_array!["authorization_response_iss_parameter_supported" => true],
        ),
        ..Arguments::default()
    };

    assert_refused(
        arguments.authenticate(),
        "The OIDC provider announces support for the \"iss\" authorization response parameter, but the callback does not carry it.",
    );
}

/// The provider echoes the "state" back on an error response too (RFC 6749,
/// Section 4.1.2.1), which is what makes validating it first harmless. The
/// matched attempt was the only one, so the whole entry is removed.
#[rstest]
fn testAuthenticateWithProviderError() {
    let request = request_with_session(&format!(
        "/oidc/callback?error=access_denied&error_description=User+denied+access&state={STATE}"
    ));
    let session = session_of(&request);
    set_attempt(
        &*session,
        STATE,
        php_array!["nonce" => "nonce", "code_verifier" => "verifier"],
    );

    assert_refused(
        Arguments::default().create().authenticate(&request),
        "OIDC provider returned an error: \"User denied access\"",
    );

    assert_eq!(Value::Null, attempt(&*session, STATE));
}

/// An unauthenticated request must not be able to get its own
/// `error_description` into the exception the failure handler stores in the
/// victim's session.
#[rstest]
fn testAuthenticateValidatesTheStateBeforeTheProviderError() {
    let request =
        request_with_session("/oidc/callback?error=access_denied&error_description=Forged+message");

    assert_refused(
        Arguments::default().create().authenticate(&request),
        "Invalid OIDC state",
    );
}

/// The provider gives this `UserInfo` document, which is refused.
fn assert_user_info_refused(user_info: PhpArray, message: &str) {
    assert_refused(
        Arguments::answering(tokens(&PhpArray::new()), Some(user_info)).authenticate(),
        message,
    );
}

#[rstest]
fn testAuthenticateMissingClaim() {
    assert_user_info_refused(php_array!["email" => "test@example.com"], "\"sub\" claim");
}

#[rstest]
fn testAuthenticateRejectsNonStringUserInfoSub() {
    assert_user_info_refused(php_array!["sub" => php_array!["x"]], "\"sub\" claim");
}

#[rstest]
fn testAuthenticateRejectsUserInfoSubMismatch() {
    assert_user_info_refused(
        php_array!["sub" => "someone-else", "email" => "test@example.com"],
        "does not match the ID token",
    );
}

/// The provider gives this token response, which is refused before the
/// `UserInfo` request.
fn assert_tokens_refused(tokens: PhpArray, message: &str) {
    assert_refused(Arguments::answering(tokens, None).authenticate(), message);
}

#[rstest]
fn testAuthenticateMissingAccessToken() {
    assert_tokens_refused(
        php_array!["id_token" => build_id_token(&nonce())],
        "access_token",
    );
}

#[rstest]
fn testAuthenticateClearsSession() {
    let request = callback_request();

    Arguments::logging_in(&PhpArray::new())
        .create()
        .authenticate(&request)
        .unwrap();

    assert_eq!(Value::Null, attempt(&*session_of(&request), STATE));
}

#[rstest]
fn testOnAuthenticationSuccessClearsPendingAttempts() {
    let redirect = RedirectResponse::new(
        "https://example.com/success",
        302,
        Vec::<(&str, &str)>::new(),
    )
    .unwrap();
    let response = ResponseHandle::new(Response::from(redirect));
    let authenticator = Arguments {
        success_response: response.clone(),
        ..Arguments::logging_in(&PhpArray::new())
    }
    .create();
    let request = callback_request();
    let mut passport = authenticator.authenticate(&request).unwrap();
    let token = authenticator.create_token(&mut passport, "main").unwrap();
    let session = session_of(&request);
    set_attempt(&*session, "state-2", pending("nonce-2"));
    set_attempt(&*session, "state-3", pending("nonce-3"));

    let result = authenticator
        .on_authentication_success(&request, &token, "main")
        .unwrap()
        .unwrap();

    assert!(response.same(&result));
    assert_eq!(0, count_attempts(&*session));
}

fn assert_not_empty(params: &PhpArray, names: &[&str]) {
    for name in names {
        assert_ne!("", string_at(params, name), "{name}");
    }
}

#[rstest]
fn testStartRedirectsToProvider() {
    let params = Arguments::default().start();

    assert_eq!("code", string_at(&params, "response_type"));
    assert_eq!("test-client-id", string_at(&params, "client_id"));
    assert_eq!("openid", string_at(&params, "scope"));
    assert_not_empty(&params, &["state", "nonce", "code_challenge"]);
    assert_eq!("S256", string_at(&params, "code_challenge_method"));
}

/// A token of the "main" firewall, of an earlier login.
fn previous_token(id_token: Option<&str>) -> TokenRef {
    let roles = vec!["ROLE_USER".to_owned()];
    let user = InMemoryUser::new(Some("wouter"), Some("password"), roles.clone(), true)
        .unwrap()
        .into_ref();
    let token = UsernamePasswordToken::new(user, "main", roles)
        .unwrap()
        .into_ref();
    if let Some(id_token) = id_token {
        token
            .set_attribute("oidc_id_token", Value::from(id_token))
            .unwrap();
    }
    token
}

const PREVIOUS_ID_TOKEN: &str = "previous.id.token";

/// The provider is told which End-User to re-authenticate rather than offering
/// a picker, and it stays an ordinary authorization request, so the callback
/// works unchanged.
#[rstest]
fn testStartReAuthenticationForcesTheProviderToPromptAgain() {
    let params =
        Arguments::default().start_re_authentication(&previous_token(Some(PREVIOUS_ID_TOKEN)));

    assert_eq!("login", string_at(&params, "prompt"));
    assert_eq!(PREVIOUS_ID_TOKEN, string_at(&params, "id_token_hint"));
    assert_eq!("code", string_at(&params, "response_type"));
    assert_not_empty(&params, &["state", "nonce", "code_challenge"]);
}

/// "prompt=none" is the one that would defeat re-authentication entirely,
/// silently.
#[rstest]
fn testStartReAuthenticationOverridesAConfiguredPrompt() {
    let params = Arguments {
        authorization_params: vec![("prompt", "none")],
        ..Arguments::default()
    }
    .start_re_authentication(&previous_token(Some(PREVIOUS_ID_TOKEN)));

    assert_eq!("login", string_at(&params, "prompt"));
}

type RequestListener = fn(&mut OidcAuthorizationRequestEvent);

/// A dispatcher with these listeners of the authorization request event.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the constructors take an optional argument"
)]
fn dispatcher(listeners: &[RequestListener]) -> Option<Arc<dyn EventDispatcherInterface>> {
    let dispatcher = EventDispatcher::new();
    for &listener in listeners {
        dispatcher
            .add_listener(
                OidcAuthorizationRequestEvent::CLASS,
                Listener::closure(move |event, _, _| {
                    listener(event.downcast_mut().unwrap());
                    Ok(())
                }),
                0,
            )
            .unwrap();
    }
    Some(Arc::new(dispatcher))
}

#[rstest]
fn testAListenerCannotDefeatAReAuthentication() {
    let params = Arguments {
        event_dispatcher: dispatcher(&[|event| {
            event.set_param("prompt", "none");
            event.remove_param("id_token_hint");
        }]),
        ..Arguments::default()
    }
    .start_re_authentication(&previous_token(Some(PREVIOUS_ID_TOKEN)));

    assert_eq!("login", string_at(&params, "prompt"));
    assert_eq!(PREVIOUS_ID_TOKEN, string_at(&params, "id_token_hint"));
}

#[rstest]
fn testAListenerStillShapesAnOrdinaryAuthorizationRequest() {
    let params = Arguments {
        event_dispatcher: dispatcher(&[|event| event.set_param("prompt", "consent")]),
        ..Arguments::default()
    }
    .start();

    assert_eq!("consent", string_at(&params, "prompt"));
    assert!(!has(&params, "id_token_hint"));
}

/// The session may have been opened by another authenticator on the same
/// firewall.
#[rstest]
fn testStartReAuthenticationWithoutAPreviousIdToken() {
    let params = Arguments::default().start_re_authentication(&previous_token(None));

    assert_eq!("login", string_at(&params, "prompt"));
    assert!(!has(&params, "id_token_hint"));
}

#[rstest]
fn testStartReAuthenticationOmitsTheIdTokenOfAnotherFirewall() {
    let params = Arguments::with_options(php_array!["firewall_name" => "admin"])
        .start_re_authentication(&previous_token(Some(PREVIOUS_ID_TOKEN)));

    assert_eq!("login", string_at(&params, "prompt"));
    assert!(!has(&params, "id_token_hint"));
}

/// An environment variable carries all the scopes in a single value.
#[rstest]
#[case::a_list(&["profile", "email"], "openid profile email")]
#[case::a_space_separated_string(&["profile email"], "openid profile email")]
#[case::openid_on_its_own(&["openid"], "openid")]
#[case::openid_is_never_requested_twice(&["openid", "profile"], "openid profile")]
fn testStartRequestsTheConfiguredScopes(#[case] scope: &[&str], #[case] expected_scope: &str) {
    let scope = PhpArray::list(scope.iter().map(|&scope| Value::from(scope)));

    let params = Arguments::with_options(php_array!["scope" => scope]).start();

    assert_eq!(expected_scope, string_at(&params, "scope"));
}

/// `start()` with this configuration is refused, and no attempt is left behind
/// in the session.
fn assert_start_refused(configuration: PhpArray, message: &str) {
    let request = protected_request();
    let authenticator = Arguments {
        configuration,
        ..Arguments::default()
    }
    .create();

    assert_refused(authenticator.start(&request, None), message);

    assert_eq!(0, count_attempts(&*session_of(&request)));
}

#[rstest]
fn testStartThrowsWhenAuthorizationEndpointIsMissing() {
    assert_start_refused(
        php_array![
            "issuer" => ISSUER,
            "token_endpoint" => "https://provider.example.com/token",
        ],
        "does not announce any \"authorization_endpoint\"",
    );
}

#[rstest]
fn testStartRejectsAnInsecureAuthorizationEndpoint() {
    assert_start_refused(
        php_array![
            "issuer" => ISSUER,
            "authorization_endpoint" => "http://provider.example.com/authorize",
        ],
        "must use HTTPS",
    );
}

/// `start()`: its parameters and the attempt that it stores.
fn started(options: PhpArray) -> (PhpArray, PhpArray) {
    let request = protected_request();
    let response = Arguments::with_options(options)
        .create()
        .start(&request, None)
        .unwrap();
    let params = authorization_params(&response);
    let Value::Array(attempt) = attempt(&*session_of(&request), &string_at(&params, "state"))
    else {
        panic!("an attempt");
    };
    (params, attempt)
}

/// The challenge is BASE64URL(SHA256(verifier)) without padding, per RFC 7636,
/// Section 4.2. The very redirect URI sent to the provider is the one kept for
/// the token request.
#[rstest]
fn testStartStoresStateNonceAndCodeVerifierInSession() {
    let (params, attempt) = started(PhpArray::new());

    assert_eq!(string_at(&params, "nonce"), string_at(&attempt, "nonce"));
    let verifier = string_at(&attempt, "code_verifier");
    assert_eq!(
        base64url_encode(&sha2::Sha256::digest(verifier.as_bytes())),
        string_at(&params, "code_challenge")
    );
    assert_eq!(
        string_at(&params, "redirect_uri"),
        string_at(&attempt, "redirect_uri")
    );
}

/// 256 bits of entropy in the 43 characters base64url takes for them;
/// providers are known to reject longer nonces, 43 being the longest the
/// `OpenID` Foundation conformance suite itself generates.
#[rstest]
fn testStartSendsANonceShortEnoughForEveryProvider() {
    let nonce = string_at(&Arguments::default().start(), "nonce");

    assert_eq!(43, nonce.len());
    assert!(
        nonce
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte)),
        "{nonce}"
    );
}

/// An ID token without "sub" is invalid per OIDC Core 1.0, Section 2, so the
/// access token it came with must not be put to any use, the `UserInfo`
/// request included.
#[rstest]
fn testAuthenticateDoesNotCallUserInfoWhenTheIdTokenHasNoSub() {
    let claims = without(&build_id_token_claims(&nonce()), "sub");

    assert_tokens_refused(
        tokens_with(&rs256_token(&claims)),
        "The following claims are mandatory: sub.",
    );
}

#[rstest]
fn testAuthenticateDoesNotCallUserInfoWhenTheIdTokenSubIsEmpty() {
    assert_tokens_refused(
        tokens(&php_array!["sub" => ""]),
        "the \"sub\" claim must be a non-empty string",
    );
}

#[rstest]
fn testStartWithoutPkce() {
    let params = Arguments::with_options(php_array!["pkce_enabled" => false]).start();

    assert!(!has(&params, "code_challenge"));
    assert!(!has(&params, "code_challenge_method"));
}

/// With "plain", RFC 7636, Section 4.2 sends the verifier itself as the
/// challenge.
#[rstest]
fn testStartWithPlainPkce() {
    let (params, attempt) = started(php_array!["pkce_method" => "plain"]);

    assert_eq!("plain", string_at(&params, "code_challenge_method"));
    assert_eq!(
        string_at(&attempt, "code_verifier"),
        string_at(&params, "code_challenge")
    );
}

fn assert_invalid(arguments: Arguments, message: &str) {
    let Err(e) = arguments.build() else {
        panic!("InvalidArgumentException expected");
    };

    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert!(e.message.contains(message), "{e:?}");
}

#[rstest]
fn testAnUnknownPkceMethodIsRejected() {
    assert_invalid(
        Arguments::with_options(php_array!["pkce_method" => "unknown"]),
        "Invalid PKCE method \"unknown\"",
    );
}

fn consent_in_french() -> Vec<(&'static str, &'static str)> {
    vec![("prompt", "consent"), ("ui_locales", "fr-FR")]
}

#[rstest]
fn testStartForwardsAuthorizationParams() {
    let params = Arguments {
        authorization_params: consent_in_french(),
        ..Arguments::default()
    }
    .start();

    assert_eq!("consent", string_at(&params, "prompt"));
    assert_eq!("fr-FR", string_at(&params, "ui_locales"));
}

#[rstest]
fn testManagedAuthorizationParamsAreRejected() {
    assert_invalid(
        Arguments {
            authorization_params: vec![
                ("state", "fixed"),
                ("code_challenge", ""),
                ("prompt", "consent"),
            ],
            ..Arguments::default()
        },
        "The authorization request parameter(s) \"state\", \"code_challenge\" are managed by the authenticator",
    );
}

#[rstest]
fn testTheDpopKeyIsNotTakenFromTheAuthorizationParams() {
    assert_invalid(
        Arguments {
            authorization_params: vec![("dpop_jkt", "another-key-thumbprint")],
            ..Arguments::default()
        },
        "The authorization request parameter(s) \"dpop_jkt\" are managed by the authenticator",
    );
}

/// The managed parameters are still the ones the authenticator computed.
#[rstest]
fn testStartDispatchesTheAuthorizationRequestEvent() {
    let params = Arguments {
        authorization_params: consent_in_french(),
        event_dispatcher: dispatcher(&[
            |event| {
                event.remove_param("prompt");
                event.set_param("ui_locales", "es-ES");
            },
            |event| event.set_param("login_hint", "user@example.com"),
        ]),
        ..Arguments::default()
    }
    .start();

    assert!(!has(&params, "prompt"));
    assert_eq!("es-ES", string_at(&params, "ui_locales"));
    assert_eq!("user@example.com", string_at(&params, "login_hint"));
    assert_eq!("code", string_at(&params, "response_type"));
    assert_not_empty(&params, &["state"]);
}

#[rstest]
fn testTheAuthorizationRequestEventParamsCanBeReplacedAtOnce() {
    let params = Arguments {
        authorization_params: consent_in_french(),
        event_dispatcher: dispatcher(&[|event| {
            event.set_params(vec![(
                "login_hint".to_owned(),
                "user@example.com".to_owned(),
            )]);
        }]),
        ..Arguments::default()
    }
    .start();

    assert!(!has(&params, "prompt"));
    assert!(!has(&params, "ui_locales"));
    assert_eq!("user@example.com", string_at(&params, "login_hint"));
}

#[rstest]
fn testTheAuthorizationRequestEventCarriesTheRequestAndFirewallName() {
    let dispatched = Arc::new(Mutex::new(None));
    let seen = dispatched.clone();
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_listener(
            OidcAuthorizationRequestEvent::CLASS,
            Listener::closure(move |event, _, _| {
                let event = event
                    .downcast_mut::<OidcAuthorizationRequestEvent>()
                    .unwrap();
                *seen.lock().unwrap() = Some((
                    event.get_request().clone(),
                    event.get_firewall_name().to_owned(),
                    event.get_params().to_vec(),
                ));
                Ok(())
            }),
            0,
        )
        .unwrap();
    let request = protected_request();

    Arguments {
        authorization_params: vec![("prompt", "consent")],
        event_dispatcher: Some(Arc::new(dispatcher)),
        ..Arguments::with_options(php_array!["firewall_name" => "oidc"])
    }
    .create()
    .start(&request, None)
    .unwrap();

    let (event_request, firewall_name, params) = dispatched.lock().unwrap().take().unwrap();
    assert!(request.same(&event_request));
    assert_eq!("oidc", firewall_name);
    assert_eq!(vec![("prompt".to_owned(), "consent".to_owned())], params);
}

#[rstest]
fn testTheAuthorizationRequestEventCannotSetTheManagedParams() {
    let authenticator = Arguments {
        event_dispatcher: dispatcher(&[|event| {
            event.set_param("state", "fixed");
            event.set_param("redirect_uri", "https://attacker.example.com");
        }]),
        ..Arguments::default()
    }
    .create();

    assert_throws(
        authenticator.start(&protected_request(), None),
        "LogicException",
        "set the authorization request parameter(s) \"state\", \"redirect_uri\", which the authenticator manages",
    );
}

#[rstest]
fn testStartSendsTheConfiguredMaxAge() {
    let params = Arguments::with_options(php_array!["max_age" => 3600]).start();

    assert_eq!("3600", string_at(&params, "max_age"));
}

/// The user authenticated this many seconds ago, and `max_age` is 300.
fn authenticated_ago(seconds: i64) -> Arguments {
    Arguments::logging_in(
        &php_array!["auth_time" => php2rs_compatibility_tools::value::clock::time() - seconds],
    )
    .options(php_array!["max_age" => 300])
}

#[rstest]
fn testAuthenticateEnforcesMaxAgeAgainstTheAuthTimeClaim() {
    assert_refused(authenticated_ago(600).authenticate(), "max_age");
}

#[rstest]
fn testAuthenticateAcceptsARecentAuthTimeWithinMaxAge() {
    let passport = authenticated_ago(30).authenticate().unwrap();

    assert_eq!("user-42", identifier(&passport));
}

/// The one `exchangeCode()` call after an authentication with this attempt.
fn exchange(attempt: PhpArray) -> (String, String, Option<String>) {
    let request = callback_request();
    set_attempt(&*session_of(&request), STATE, attempt);
    let arguments = Arguments::logging_in(&PhpArray::new());
    let oidc_client = arguments.oidc_client.clone();

    arguments.create().authenticate(&request).unwrap();

    let exchanges = oidc_client.exchanges.lock().unwrap();
    assert_eq!(1, exchanges.len());
    exchanges[0].clone()
}

#[rstest]
fn testAuthenticatePassesCodeVerifierToExchangeCode() {
    let (code, _, code_verifier) = exchange(merge(
        &pending(NONCE),
        &php_array!["code_verifier" => "my-verifier"],
    ));

    assert_eq!("auth-code", code);
    assert_eq!(Some("my-verifier"), code_verifier.as_deref());
}

/// RFC 6749, Section 4.1.3: the token request must carry the very redirect URI
/// the authorization request used, so the callback request never gets to
/// recompute it.
#[rstest]
fn testTheStoredRedirectUriIsReusedAtTheTokenExchange() {
    let redirect_uri = "https://app.example.com/oidc/callback";

    let (code, used, _) = exchange(merge(
        &pending(NONCE),
        &php_array!["redirect_uri" => redirect_uri],
    ));

    assert_eq!("auth-code", code);
    assert_eq!(redirect_uri, used);
}

#[rstest]
fn testAuthenticateMissingIdToken() {
    assert_tokens_refused(php_array!["access_token" => "access-123"], "id_token");
}

#[rstest]
fn testAuthenticateRejectsNonStringIdToken() {
    assert_tokens_refused(
        php_array!["id_token" => php_array!["x"], "access_token" => "access-123"],
        "id_token",
    );
}

#[rstest]
fn testAuthenticateRejectsNonStringAccessToken() {
    assert_tokens_refused(
        php_array!["id_token" => build_id_token(&nonce()), "access_token" => php_array!["x"]],
        "access_token",
    );
}

#[rstest]
fn testAuthenticateMissingAuthorizationCode() {
    let request = request_with_session(&format!("/oidc/callback?state={STATE}"));
    let session = session_of(&request);
    set_attempt(
        &*session,
        STATE,
        php_array!["nonce" => "nonce", "code_verifier" => "verifier"],
    );

    assert_refused(
        Arguments::default().create().authenticate(&request),
        "Missing authorization code in OIDC callback.",
    );

    assert_eq!(Value::Null, attempt(&*session, STATE));
}

fn assert_attribute(expected: impl Into<Value>, token: &TokenRef, name: &str) {
    assert_eq!(expected.into(), token.get_attribute(name).unwrap());
}

#[rstest]
fn testCreateTokenStoresOidcTokens() {
    let id_token = build_id_token(&nonce());

    let token = Arguments::answering(tokens_with(&id_token), Some(user_42())).token();

    assert_attribute(id_token, &token, "oidc_id_token");
    assert_attribute("access-123", &token, "oauth2_access_token");
}

#[rstest]
fn testCreateTokenStoresTheRefreshTokenAndTheAccessTokenExpiry() {
    let tokens = merge(
        &tokens(&PhpArray::new()),
        &php_array!["refresh_token" => "refresh-123", "expires_in" => 300],
    );

    let token = Arguments::answering(tokens, Some(user_42()))
        .at_now()
        .token();

    assert_attribute("refresh-123", &token, "oauth2_refresh_token");
    assert_attribute(
        timestamp(NOW) + 300,
        &token,
        "oauth2_access_token_expires_at",
    );
}

#[rstest]
fn testCreateTokenReadsTheTimeWithoutAClock() {
    let tokens = merge(&tokens(&PhpArray::new()), &php_array!["expires_in" => 300]);
    let authenticator = Arguments::answering(tokens, Some(user_42())).create();
    let mut passport = authenticator.authenticate(&callback_request()).unwrap();

    let later = php2rs_compatibility_tools::value::clock::time() + 60;
    let _clock = php2rs_compatibility_tools::value::clock::mock(later);
    let token = authenticator.create_token(&mut passport, "main").unwrap();

    assert_attribute(later + 300, &token, "oauth2_access_token_expires_at");
}

/// The authentication proofs of a login with these ID token claims, at
/// [`NOW`].
fn assert_proofs(expected: PhpArray, claims: &PhpArray) {
    let token = Arguments::logging_in(claims).at_now().token();

    assert_eq!(Some(expected), token.get_authentication_proofs());
}

/// The silent SSO case: the provider says the user authenticated an hour ago,
/// so `IS_AUTHENTICATED_RECENTLY` must not treat this login as fresh.
#[rstest]
fn testCreateTokenStampsTheAuthenticationTimeFromTheAuthTimeClaim() {
    let auth_time = timestamp(NOW) - 3600;

    assert_proofs(
        php_array![authentication_method::UNSPECIFIED => auth_time],
        &php_array!["auth_time" => auth_time],
    );
}

#[rstest]
fn testCreateTokenRecordsTheMethodsOfTheAmrClaim() {
    let auth_time = timestamp(NOW) - 60;

    assert_proofs(
        php_array![
            authentication_method::PASSWORD => auth_time,
            authentication_method::ONE_TIME_PASSWORD => auth_time,
        ],
        &php_array!["auth_time" => auth_time, "amr" => php_array!["pwd", "otp"]],
    );
}

#[rstest]
fn testCreateTokenRecordsTheAcrClaim() {
    let token = Arguments::logging_in(&php_array!["acr" => "phr"]).token();

    assert_attribute("phr", &token, "oidc_acr");
}

#[rstest]
fn testCreateTokenReportsAnUnusableAcrClaimAsNull() {
    let token = Arguments::logging_in(&php_array!["acr" => php_array!["phr"]]).token();

    assert_attribute(Value::Null, &token, "oidc_acr");
}

#[rstest]
fn testCreateTokenRecordsTheSidClaim() {
    let token = Arguments::logging_in(&php_array!["sid" => "session-42"]).token();

    assert_attribute("session-42", &token, "oidc_sid");
}

#[rstest]
fn testCreateTokenReportsAnUnusableSidClaimAsNull() {
    let token = Arguments::logging_in(&php_array!["sid" => 42]).token();

    assert_attribute(Value::Null, &token, "oidc_sid");
}

#[rstest]
fn testCreateTokenKeepsOnlyTheStringEntriesOfTheAmrClaim() {
    let auth_time = timestamp(NOW) - 60;

    assert_proofs(
        php_array![authentication_method::PASSWORD => auth_time],
        &php_array!["auth_time" => auth_time, "amr" => php_array!["pwd", 42]],
    );
}

#[rstest]
fn testCreateTokenFallsBackToAnUnspecifiedMethodWhenTheAmrClaimIsNotAList() {
    let auth_time = timestamp(NOW) - 60;

    assert_proofs(
        php_array![authentication_method::UNSPECIFIED => auth_time],
        &php_array!["auth_time" => auth_time, "amr" => "pwd"],
    );
}

#[rstest]
fn testCreateTokenNeverDatesTheAuthenticationTimeInTheFuture() {
    let now = timestamp(NOW);

    assert_proofs(
        php_array![authentication_method::UNSPECIFIED => now],
        &php_array!["auth_time" => now + 86400],
    );
}

/// The claim is only mandatory when `max_age` is requested; without it
/// `AuthenticationProofsListener` falls back to recording the login instant.
#[rstest]
fn testCreateTokenLeavesTheAuthenticationTimeUnsetWithoutTheClaim() {
    let token = Arguments::logging_in(&PhpArray::new()).token();

    assert_eq!(Some(PhpArray::new()), token.get_authentication_proofs());
}

/// Without `auth_time`, the login instant is all that is known about when,
/// which is what `AuthenticationProofsListener` would record anyway; the
/// methods are still worth keeping.
#[rstest]
fn testCreateTokenRecordsTheMethodsOfTheAmrClaimAtTheLoginInstantWithoutTheAuthTimeClaim() {
    let now = timestamp(NOW);

    assert_proofs(
        php_array![
            authentication_method::PASSWORD => now,
            authentication_method::ONE_TIME_PASSWORD => now,
        ],
        &php_array!["amr" => php_array!["pwd", "otp"]],
    );
}

/// A provider only issues a refresh token when it was asked for one, e.g. with
/// the `offline_access` scope, and `expires_in` is optional in RFC 6749,
/// Section 5.1.
#[rstest]
fn testCreateTokenReportsAMissingRefreshTokenAndExpiryAsNull() {
    let token = Arguments::logging_in(&PhpArray::new()).token();

    assert_attribute(Value::Null, &token, "oauth2_refresh_token");
    assert_attribute(Value::Null, &token, "oauth2_access_token_expires_at");
}

#[rstest]
fn testSessionClearedEvenWhenExchangeCodeFails() {
    let request = callback_request();

    assert_throws(
        Arguments::default().create().authenticate(&request),
        "RuntimeException",
        "Token exchange failed",
    );

    assert_eq!(Value::Null, attempt(&*session_of(&request), STATE));
}

#[rstest]
fn testConcurrentLoginsPreserveSeparateAttempts() {
    let session = mock_session();
    set_attempt(&*session, "state-1", pending(NONCE));
    set_attempt(&*session, "state-2", pending("nonce-2"));
    let request = request_with(
        "/oidc/callback?code=auth-code-1&state=state-1",
        session.clone(),
    );

    let passport = Arguments::logging_in(&PhpArray::new())
        .create()
        .authenticate(&request)
        .unwrap();

    assert_eq!("user-42", identifier(&passport));
    assert_eq!(Value::Null, attempt(&*session, "state-1"));
    assert_eq!(
        Value::Array(pending("nonce-2")),
        attempt(&*session, "state-2")
    );
}

/// Six `start()` calls: `MAX_CONCURRENT_ATTEMPTS + 1`.
#[rstest]
fn testFifoCapRemovesOldestAttempts() {
    let authenticator = Arguments::default().create();
    let request = protected_request();
    let session = session_of(&request);

    let states: Vec<String> = (0..6)
        .map(|_| {
            let response = authenticator.start(&request, None).unwrap();
            string_at(&authorization_params(&response), "state")
        })
        .collect();

    assert_eq!(5, count_attempts(&*session));
    assert_eq!(Value::Null, attempt(&*session, &states[0]));

    let request = request_with(
        &format!("/oidc/callback?code=auth-code&state={}", states[0]),
        session,
    );
    assert_refused(
        authenticator.authenticate(&request),
        "Invalid OIDC state parameter.",
    );
}

#[rstest]
fn testReplayProtectionFailsOnConsumedAttempt() {
    let authenticator = Arguments::logging_in(&PhpArray::new()).create();
    let request = callback_request();
    authenticator.authenticate(&request).unwrap();

    let replayed = request_with(
        &format!("/oidc/callback?code=auth-code&state={STATE}"),
        session_of(&request),
    );
    assert_refused(
        authenticator.authenticate(&replayed),
        "Invalid OIDC state parameter.",
    );
}

/// The attempt of the callback is unusable.
fn assert_attempt_refused(attempt: PhpArray, message: &str) {
    let request = callback_request();
    set_attempt(&*session_of(&request), STATE, attempt);

    assert_refused(
        Arguments::default().create().authenticate(&request),
        message,
    );
}

#[rstest]
fn testMissingNonceInAttemptFails() {
    assert_attempt_refused(
        php_array!["nonce" => "", "code_verifier" => "verifier"],
        "Missing OIDC nonce in session.",
    );
}

#[rstest]
fn testProviderErrorPreservesOtherAttempts() {
    let session = mock_session();
    set_attempt(&*session, "state-1", pending("nonce-1"));
    set_attempt(&*session, "state-2", pending("nonce-2"));
    let request = request_with(
        "/oidc/callback?error=access_denied&state=state-1",
        session.clone(),
    );

    assert_refused(
        Arguments::default().create().authenticate(&request),
        "OIDC provider returned an error",
    );

    assert_eq!(Value::Null, attempt(&*session, "state-1"));
    assert!(matches!(attempt(&*session, "state-2"), Value::Array(_)));
}

/// An empty session and an unknown state must fail with the very same message,
/// so the response does not reveal whether a login was pending.
#[rstest]
fn testInvalidStateErrorMessageSameForEmptySessionAndUnknownState() {
    let authenticator = Arguments::default().create();
    let uri = "/oidc/callback?code=attacker-code&state=forged";
    let message = "Invalid OIDC state parameter.";

    assert_refused(
        authenticator.authenticate(&request_with_session(uri)),
        message,
    );

    let request = request_with_session(uri);
    set_attempt(&*session_of(&request), "some-other-state", pending("nonce"));
    assert_refused(authenticator.authenticate(&request), message);
}

#[rstest]
fn testMissingCodeVerifierInAttemptFails() {
    assert_attempt_refused(
        php_array!["nonce" => "nonce", "code_verifier" => ""],
        "Missing PKCE code verifier in session.",
    );
}

#[rstest]
fn testMissingRedirectUriInAttemptFails() {
    assert_attempt_refused(
        php_array!["nonce" => "nonce", "code_verifier" => "verifier", "redirect_uri" => ""],
        "Missing OIDC redirect URI in session.",
    );
}

/// A client that authenticates with nothing.
fn public_client() -> Arguments {
    Arguments::over(StubOidcClient::authenticating_with("none"))
}

/// A public client sends no secret, so PKCE is all that binds the code to it.
///
/// The option that turns PKCE off cannot apply to such a client.
#[rstest]
fn testRejectsAPublicClientWithoutPkce() {
    let authenticator = Arguments {
        verifies_signature: true,
        ..public_client().options(php_array!["pkce_enabled" => false])
    }
    .create();

    assert_throws(
        authenticator.start(&protected_request(), None),
        "LogicException",
        "PKCE cannot be disabled for a public OIDC client",
    );
}

/// Without the signature check, only TLS ties the ID token to the provider.
///
/// That is too little for a client that has nothing but PKCE protecting its
/// code exchange.
#[rstest]
fn testRejectsAPublicClientThatDoesNotVerifyTheIdTokenSignature() {
    let request = request_with_session("/oidc/callback?code=code&state=state");

    assert_throws(
        public_client().create().authenticate(&request),
        "LogicException",
        "The ID token signature must be verified for a public OIDC client",
    );
}

#[rstest]
fn testAPublicClientIsAcceptedWithPkceAndTheSignatureCheck() {
    Arguments {
        verifies_signature: true,
        ..public_client()
    }
    .start();
}

#[rstest]
fn testCreatingTheAuthenticatorDoesNotUseTheClient() {
    let arguments = Arguments::with_options(php_array!["pkce_enabled" => false]);
    let oidc_client = arguments.oidc_client.clone();

    arguments.create();

    assert_eq!(0, oidc_client.method_calls.load(Ordering::SeqCst));
}

/// A confidential client authenticates at the token endpoint.
///
/// OIDC Core 1.0, Section 3.1.3.7, item 6 lets it rely on that request alone.
#[rstest]
fn testAConfidentialClientMayTurnBothOff() {
    Arguments::over(StubOidcClient::authenticating_with("client_secret_basic"))
        .options(php_array!["pkce_enabled" => false])
        .start();
}

/// RFC 9449, Section 10: the code is bound to the key before it exists.
///
/// The thumbprint names the key without carrying it, which is what lets it
/// travel in a front channel, so that a code stolen from the redirect cannot
/// be exchanged by whoever does not hold the key.
#[rstest]
fn testStartNamesTheDpopKeyWhenTheFirewallBindsToOne() {
    let factory = Arc::new(DpopProofFactory::new(ec_jwk(), "ES256", None).unwrap());

    let params = Arguments {
        dpop_proof_factory: Some(factory.clone()),
        ..Arguments::default()
    }
    .start();

    assert_eq!(
        factory.get_key_thumbprint().unwrap(),
        string_at(&params, "dpop_jkt")
    );
}

#[rstest]
fn testStartNamesNoDpopKeyWhenTheFirewallBindsToNone() {
    assert_eq!(Value::Null, at(&Arguments::default().start(), "dpop_jkt"));
}
