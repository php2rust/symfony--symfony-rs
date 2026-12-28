//! Port of Symfony\Component\Security\Http\Tests\AccessToken\OAuth2\OAuth2TokenHandlerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/AccessToken/OAuth2/OAuth2TokenHandlerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_security_http::access_token::oauth2::{
    Oauth2TokenHandler, Oauth2TokenHandlerOptions,
};
use php2rs_rustfony_security_http::access_token::oidc::jose::{
    AlgorithmManager, Hs256, Jwk, JwkSet, SignatureAlgorithm,
};
use php2rs_rustfony_security_http::access_token::{
    AccessTokenHandlerInterface, HeaderAccessTokenExtractor,
};
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::AccessTokenAuthenticator;
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use psr_cache::CacheItemPoolInterface;
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_cache_contracts::{ItemInterface, METADATA_EXPIRY};
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_http_client::mock_http_client::MockHttpClient;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_http_foundation::request::{Create, Request};
use symfony_security_core::Error;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::{InMemoryUser, OAuth2User};

use crate::oidc_support::{
    Recorder, at, client, discovery_cache, ec_jwk, es256, json, json_response, json_response_with,
    merge, other_ec_jwk, public_key, shared, sign, without,
};

const ENDPOINT: &str = "https://authorization-server.example.com/token/introspect";
const ISSUER: &str = "https://authorization-server.example.com/";
const AUDIENCE: &str = "https://protected.example.net/resource";
const NOW: i64 = 1_719_000_000;
const JWT_TYPE: &str = "token-introspection+jwt";
const JWT_MEDIA_TYPE: &str = "application/token-introspection+jwt";
const INACTIVE: &str =
    "The claim \"active\" was not found on the authorization server response or is set to false.";
const EXPIRED: &str = "The token reported by the authorization server has expired.";
const FUTURE: &str = "The token reported by the authorization server was issued in the future.";

/// `createHandler($client, ...)`, with other options than the clock.
fn create_handler_with(
    client: &Arc<MockHttpClient>,
    options: Oauth2TokenHandlerOptions,
) -> Oauth2TokenHandler {
    let clock: Arc<dyn PsrClockInterface> = Arc::new(MockClock::new("@1719000000", None).unwrap());
    Oauth2TokenHandler::new(
        shared(client),
        Oauth2TokenHandlerOptions {
            clock: Some(clock),
            ..options
        },
    )
    .unwrap()
}

/// `createHandler($client)`.
fn create_handler(client: &Arc<MockHttpClient>) -> Oauth2TokenHandler {
    create_handler_with(client, Oauth2TokenHandlerOptions::default())
}

/// A handler for one response with these claims.
fn handler_of(claims: PhpArray) -> Oauth2TokenHandler {
    create_handler(&client(vec![json_response(claims)], None))
}

/// `claim: $claim`.
fn claim_options(claim: &str) -> Oauth2TokenHandlerOptions {
    Oauth2TokenHandlerOptions {
        claim: Some(claim.to_owned()),
        ..Oauth2TokenHandlerOptions::default()
    }
}

/// `issuer: self::ISSUER`.
fn issuer_options() -> Oauth2TokenHandlerOptions {
    Oauth2TokenHandlerOptions {
        issuer: Some(ISSUER.to_owned()),
        ..Oauth2TokenHandlerOptions::default()
    }
}

/// `audiences: $audiences`.
fn audience_options(audiences: &[&str]) -> Oauth2TokenHandlerOptions {
    Oauth2TokenHandlerOptions {
        audiences: audiences.iter().map(|&a| a.to_owned()).collect(),
        ..Oauth2TokenHandlerOptions::default()
    }
}

/// `[self::AUDIENCE], $issuer`.
fn server_options(issuer: &str) -> Oauth2TokenHandlerOptions {
    Oauth2TokenHandlerOptions {
        issuer: Some(issuer.to_owned()),
        ..audience_options(&[AUDIENCE])
    }
}

/// `activeClaims($claims)`.
fn active_claims(claims: &PhpArray) -> PhpArray {
    merge(&php_array!["active" => true], claims)
}

/// `activeClaims(['sub' => 'jdoe'] + $claims)`.
fn jdoe(claims: &PhpArray) -> PhpArray {
    active_claims(&merge(&php_array!["sub" => "jdoe"], claims))
}

/// `assertBadCredentials($message, $handler)`.
fn assert_bad_credentials(message: &str, handler: &Oauth2TokenHandler) {
    let e = handler.get_user_badge_from("a-secret-token").unwrap_err();

    assert!(e.is_a("BadCredentialsException"), "{e:?}");
    assert_eq!("Invalid credentials.", e.message);
    assert_eq!(message, e.previous.unwrap().message);
}

/// The user identifier of the badge for the token.
fn identifier(handler: &Oauth2TokenHandler) -> String {
    handler
        .get_user_badge_from("a-secret-token")
        .unwrap()
        .get_user_identifier()
        .unwrap()
}

/// `publicJwk()`.
fn public_jwk() -> JwkSet {
    JwkSet::new(vec![
        Jwk::new(public_key(&ec_jwk(), &PhpArray::new())).unwrap(),
    ])
}

/// `createSignedResponseHandler($client, $enforce)`.
fn create_signed_response_handler(
    client: &Arc<MockHttpClient>,
    enforce: bool,
) -> Oauth2TokenHandler {
    let mut handler = create_handler_with(client, server_options(ISSUER));
    handler.enable_signed_response(es256(), Some(public_jwk()), enforce);
    handler
}

/// `signedResponsePayload($introspection, $issuer)`.
fn signed_response_payload(introspection: PhpArray, issuer: &str) -> PhpArray {
    php_array![
        "iss" => issuer,
        "aud" => AUDIENCE,
        "iat" => NOW,
        "token_introspection" => introspection,
    ]
}

/// `signedResponsePayload(self::activeClaims(['sub' => 'jdoe']))`.
fn jdoe_payload() -> PhpArray {
    signed_response_payload(jdoe(&PhpArray::new()), ISSUER)
}

/// The signed response of a server with these keys and headers.
struct JwtResponse<'a> {
    jwk: Jwk,
    token_type: Option<&'a str>,
    algorithm: Arc<dyn SignatureAlgorithm>,
    content_type: &'a str,
}

impl Default for JwtResponse<'_> {
    fn default() -> Self {
        Self {
            jwk: ec_jwk(),
            token_type: Some(JWT_TYPE),
            algorithm: Arc::new(php2rs_rustfony_security_http::access_token::oidc::jose::Es256),
            content_type: JWT_MEDIA_TYPE,
        }
    }
}

impl JwtResponse<'_> {
    fn of(self, payload: &str) -> Arc<MockResponse> {
        let mut header = php_array!["alg" => self.algorithm.name()];
        if let Some(token_type) = self.token_type {
            header.insert("typ", Value::from(token_type));
        }
        let jws = sign(
            payload,
            header,
            &self.jwk,
            AlgorithmManager::new(vec![self.algorithm]),
        );

        MockResponse::new(
            jws,
            php_array!["response_headers" => php_array!["Content-Type" => self.content_type]],
        )
    }
}

/// `jwtResponse($payload)`.
fn jwt_response(payload: &PhpArray) -> Arc<MockResponse> {
    JwtResponse::default().of(&json(payload))
}

/// A handler that wants a signed response, for this response.
fn signed_response_handler_of(response: Arc<MockResponse>) -> Oauth2TokenHandler {
    create_signed_response_handler(&client(vec![response], Some(ENDPOINT)), true)
}

#[rstest]
fn testGetsUserIdentifierFromOAuth2ServerResponse() {
    let claims = active_claims(&php_array![
        "client_id" => "l238j323ds-23ij4",
        "username" => "jdoe",
        "scope" => "read write dolphin",
        "sub" => "Z5O3upPC88QrAjx00dis",
        "extension_field" => "twenty-seven",
    ]);

    let user_badge = handler_of(claims.clone())
        .get_user_badge_from("a-secret-token")
        .unwrap();
    let actual_user = user_badge.get_user().unwrap();

    assert_eq!(
        "Z5O3upPC88QrAjx00dis",
        user_badge.get_user_identifier().unwrap()
    );
    assert!(
        Value::Array(claims).identical(&Value::Array(user_badge.get_attributes().unwrap().clone()))
    );
    assert!(
        (&*actual_user as &dyn PhpObject)
            .downcast_ref::<OAuth2User>()
            .is_some()
    );
    assert_eq!("Z5O3upPC88QrAjx00dis", actual_user.get_user_identifier());
}

/// The passport of a request with the token, whose users come from `users`.
fn authenticate(handler: Oauth2TokenHandler, users: &PhpArray) -> Passport {
    let authenticator = AccessTokenAuthenticator::new(
        Arc::new(handler),
        Arc::new(HeaderAccessTokenExtractor::default()),
        Some(Arc::new(InMemoryUserProvider::new(users).unwrap())),
        None,
        None,
        None,
    );
    let request = Request::create_with(
        "/",
        Create {
            server: php_array!["HTTP_AUTHORIZATION" => "Bearer a-secret-token"],
            ..Create::default()
        },
    )
    .unwrap();

    authenticator
        .authenticate(&php2rs_compatibility_tools::value::Handle::new(request))
        .unwrap()
}

#[rstest]
fn testTheUserProviderOfTheFirewallLoadsTheUser() {
    let handler = handler_of(jdoe(
        &php_array!["roles" => PhpArray::list([Value::from("ROLE_ADMIN")])],
    ));
    let users = php_array![
        "jdoe" => php_array!["roles" => PhpArray::list([Value::from("ROLE_READER")])],
    ];

    let user = authenticate(handler, &users).get_user().unwrap();

    assert!(
        (&*user as &dyn PhpObject)
            .downcast_ref::<InMemoryUser>()
            .is_some()
    );
    assert_eq!("jdoe", user.get_user_identifier());
    assert_eq!(vec!["ROLE_READER"], user.get_roles());
}

#[rstest]
fn testTheUserProviderOfTheFirewallRefusesAUserItDoesNotKnow() {
    let mut passport = authenticate(handler_of(jdoe(&PhpArray::new())), &PhpArray::new());

    let e = passport.get_user().unwrap_err();

    assert!(
        e.is_a("Symfony\\Component\\Security\\Core\\Exception\\UserNotFoundException"),
        "{e:?}"
    );
}

#[rstest]
fn testFallsBackToTheUsernameClaim() {
    let handler = handler_of(active_claims(&php_array!["username" => "jdoe"]));

    assert_eq!("jdoe", identifier(&handler));
}

#[rstest]
fn testReadsTheConfiguredClaim() {
    let claims =
        active_claims(&php_array!["sub" => "Z5O3upPC88QrAjx00dis", "email" => "jdoe@example.com"]);
    let handler = create_handler_with(
        &client(vec![json_response(claims)], None),
        claim_options("email"),
    );

    assert_eq!("jdoe@example.com", identifier(&handler));
}

#[rstest]
fn testFailsWhenTheConfiguredClaimIsMissing() {
    let claims = active_claims(&php_array!["sub" => "Z5O3upPC88QrAjx00dis"]);

    assert_bad_credentials(
        "\"email\" claim not found on the authorization server response.",
        &create_handler_with(
            &client(vec![json_response(claims)], None),
            claim_options("email"),
        ),
    );
}

#[rstest]
fn testFailsWithoutAnyIdentifierClaim() {
    assert_bad_credentials(
        "\"sub\" and \"username\" claims not found on the authorization server response. At least one is required.",
        &handler_of(active_claims(&PhpArray::new())),
    );
}

/// The endpoint and the credentials belong to the client, so the request
/// only carries what RFC 7662 §2.1 asks the resource server for, and is
/// posted relative to its base URI.
#[rstest]
fn testPostsTheTokenRelativeToTheBaseUriOfTheClient() {
    let recorder = Recorder::default();
    let client = recorder.client(Some(ENDPOINT), |_| json_response(jdoe(&PhpArray::new())));

    create_handler(&client)
        .get_user_badge_from("a-secret-token")
        .unwrap();

    let request = &recorder.requests()[0];
    assert_eq!("POST", request.method);
    assert_eq!(ENDPOINT, request.url);
    assert_eq!(
        Some("Accept: application/json".to_owned()),
        request.header("accept")
    );
    assert!(Value::Array(request.body()).identical(&Value::Array(
        php_array!["token" => "a-secret-token", "token_type_hint" => "access_token"]
    )));
}

/// Anything the introspection request throws is an answer this resource
/// server could not read, so it reports bad credentials rather than letting
/// the exception reach the user as a 500.
#[rstest]
#[case::the_caller_is_refused("{\"error\":\"invalid_client\"}", php_array!["http_code" => 401])]
#[case::the_server_is_down("", php_array!["http_code" => 503])]
#[case::the_server_is_unreachable(
    "",
    php_array!["error" => "Could not resolve host: authorization-server.example.com"]
)]
#[case::the_body_is_not_json("<html>Bad Gateway</html>", PhpArray::new())]
#[case::the_body_is_empty("", PhpArray::new())]
#[case::the_body_is_not_an_object("\"nope\"", PhpArray::new())]
fn testTurnsAnErrorOfTheAuthorizationServerIntoBadCredentials(
    #[case] body: &str,
    #[case] info: PhpArray,
) {
    let client = client(vec![MockResponse::new(body, info)], Some(ENDPOINT));

    let e = create_handler(&client)
        .get_user_badge_from("a-secret-token")
        .unwrap_err();

    assert!(e.is_a("BadCredentialsException"));
    assert!(e.message.contains("Invalid credentials."));
}

/// RFC 7662 §2.2 reports an inactive token with nothing but `active`, and
/// makes it a boolean, so nothing but the boolean true describes a token
/// this resource server may use.
#[rstest]
#[case::inactive(php_array!["active" => false])]
#[case::missing(php_array!["sub" => "jdoe"])]
#[case::stringly_typed_false(php_array!["active" => "false", "sub" => "jdoe"])]
#[case::stringly_typed_true(php_array!["active" => "true", "sub" => "jdoe"])]
#[case::the_number_one(php_array!["active" => 1, "sub" => "jdoe"])]
#[case::no(php_array!["active" => "no", "sub" => "jdoe"])]
#[case::not_a_boolean_at_all(php_array!["active" => "bogus", "sub" => "jdoe"])]
fn testRejectsAnInactiveToken(#[case] claims: PhpArray) {
    assert_bad_credentials(INACTIVE, &handler_of(claims));
}

#[rstest]
#[case::a_boolean_true(Value::Bool(true), Some(true))]
#[case::a_boolean_false(Value::Bool(false), Some(false))]
#[case::a_stringly_typed_true(Value::from("true"), Some(true))]
#[case::a_stringly_typed_false(Value::from("false"), Some(false))]
#[case::no(Value::from("no"), Some(false))]
#[case::off(Value::from("off"), Some(false))]
#[case::anything_else(Value::from("maybe"), None)]
fn testOnlyKeepsARecognizableBooleanForTheVerifiedClaims(
    #[case] value: Value,
    #[case] expected: Option<bool>,
) {
    let badge = handler_of(jdoe(&php_array!["email_verified" => value]))
        .get_user_badge_from("a-secret-token")
        .unwrap();
    let user = badge.get_user().unwrap();
    let user = (&*user as &dyn PhpObject)
        .downcast_ref::<OAuth2User>()
        .unwrap();

    assert_eq!(
        expected.map_or(Value::Null, Value::Bool),
        at(&user.additional_claims, "emailVerified")
    );
}

#[rstest]
fn testIntrospectionDoesNotFollowRedirects() {
    // the options are asserted after the call: the handler turns every
    // exception the response factory raises into a BadCredentialsException,
    // a failed assertion included
    let recorder = Recorder::default();
    let client = recorder.client(None, |_| {
        MockResponse::new(
            "",
            php_array![
                "http_code" => 307,
                "response_headers" => php_array!["location" => "https://other.example.com/introspect"],
            ],
        )
    });

    let result = create_handler(&client).get_user_badge_from("a-secret-token");
    assert!(
        result.is_err_and(|e| e.is_a("BadCredentialsException")),
        "A BadCredentialsException should have been thrown."
    );

    assert_eq!(
        Value::Int(0),
        at(&recorder.requests()[0].options, "max_redirects")
    );
}

#[rstest]
#[case::expired(php_array!["exp" => NOW - 1], EXPIRED)]
#[case::not_yet_valid(
    php_array!["nbf" => NOW + 1],
    "The token reported by the authorization server is not valid yet."
)]
#[case::issued_in_the_future(php_array!["iat" => NOW + 1], FUTURE)]
#[case::a_string_exp(
    php_array!["exp" => "not-a-number"],
    "The \"exp\" claim reported by the authorization server is not a timestamp."
)]
#[case::an_array_exp(
    php_array!["exp" => PhpArray::new()],
    "The \"exp\" claim reported by the authorization server is not a timestamp."
)]
#[case::a_string_nbf(
    php_array!["nbf" => "soon"],
    "The \"nbf\" claim reported by the authorization server is not a timestamp."
)]
#[case::a_boolean_iat(
    php_array!["iat" => true],
    "The \"iat\" claim reported by the authorization server is not a timestamp."
)]
#[case::an_exp_no_integer_can_hold(
    php_array!["exp" => 1e20],
    "The \"exp\" claim reported by the authorization server is not a timestamp."
)]
#[case::an_nbf_no_integer_can_hold(
    php_array!["nbf" => 1e20],
    "The \"nbf\" claim reported by the authorization server is not a timestamp."
)]
fn testRejectsATokenTheServerReportsAsUnusable(#[case] claims: PhpArray, #[case] message: &str) {
    assert_bad_credentials(message, &handler_of(jdoe(&claims)));
}

#[rstest]
#[case::exp("exp")]
#[case::nbf("nbf")]
#[case::iat("iat")]
fn testReadsAJsonNullDateClaimAsAbsent(#[case] claim: &str) {
    let handler = handler_of(jdoe(&php_array![claim => Value::Null]));

    assert_eq!("jdoe", identifier(&handler));
}

#[rstest]
fn testReadsAStringlyTypedDateClaim() {
    let handler = handler_of(jdoe(&php_array!["exp" => "1719000001"]));

    assert_eq!("jdoe", identifier(&handler));
}

#[rstest]
fn testAcceptsATokenWithinTheAllowedTimeDrift() {
    let claims = jdoe(&php_array!["exp" => NOW - 5, "nbf" => NOW + 5]);
    let client = client(
        vec![json_response(claims.clone()), json_response(claims)],
        None,
    );

    assert_bad_credentials(EXPIRED, &create_handler(&client));
    assert_eq!(
        "jdoe",
        identifier(&create_handler_with(
            &client,
            Oauth2TokenHandlerOptions {
                allowed_time_drift: 10,
                ..Oauth2TokenHandlerOptions::default()
            }
        ))
    );
}

#[rstest]
fn testChecksTheIssuerOfTheToken() {
    let client = client(
        vec![
            json_response(jdoe(&php_array!["iss" => "https://evil.example.com/"])),
            json_response(jdoe(&php_array!["iss" => ISSUER])),
        ],
        None,
    );

    assert_bad_credentials(
        &format!(
            "The token was issued by \"https://evil.example.com/\", where \"{ISSUER}\" was expected."
        ),
        &create_handler_with(&client, issuer_options()),
    );
    assert_eq!(
        "jdoe",
        identifier(&create_handler_with(&client, issuer_options()))
    );
}

#[rstest]
fn testRequiresTheIssuerWhenOneIsExpected() {
    let client = client(vec![json_response(jdoe(&PhpArray::new()))], None);

    assert_bad_credentials(
        &format!("The token was issued by \"\", where \"{ISSUER}\" was expected."),
        &create_handler_with(&client, issuer_options()),
    );
}

/// `['https://other.example.net', ...]`.
fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|&v| Value::from(v))))
}

#[rstest]
#[case::string(Some(Value::from(AUDIENCE)), true)]
#[case::list(Some(list(&["https://other.example.net", AUDIENCE])), true)]
#[case::another_audience(Some(Value::from("https://other.example.net")), false)]
#[case::another_list(Some(list(&["https://other.example.net"])), false)]
#[case::missing(None, false)]
fn testChecksTheAudienceOfTheToken(#[case] audience: Option<Value>, #[case] accepted: bool) {
    let mut claims = jdoe(&PhpArray::new());
    if let Some(audience) = audience {
        claims.insert("aud", audience);
    }
    let handler = create_handler_with(
        &client(vec![json_response(claims)], None),
        audience_options(&[AUDIENCE]),
    );

    if accepted {
        assert_eq!("jdoe", identifier(&handler));
    } else {
        assert_bad_credentials(
            &format!("The token is not intended for any of the audiences \"{AUDIENCE}\"."),
            &handler,
        );
    }
}

/// A resource server answering for several identifiers accepts a token
/// minted for any of them.
#[rstest]
fn testChecksTheAudienceOfTheTokenAgainstSeveralIdentifiers() {
    let client = client(
        vec![
            json_response(jdoe(&php_array!["aud" => "https://other.example.net"])),
            json_response(jdoe(
                &php_array!["aud" => list(&["https://yet-another.example.net"])],
            )),
        ],
        None,
    );
    let audiences = [AUDIENCE, "https://other.example.net"];

    assert_eq!(
        "jdoe",
        identifier(&create_handler_with(&client, audience_options(&audiences)))
    );
    assert_bad_credentials(
        &format!(
            "The token is not intended for any of the audiences \"{}\".",
            audiences.join("\", \"")
        ),
        &create_handler_with(&client, audience_options(&audiences)),
    );
}

/// A lone identifier is taken as a string in PHP, which is a list of one
/// here.
#[rstest]
fn testTakesALoneAudienceAsAString() {
    let client = client(
        vec![
            json_response(jdoe(&php_array!["aud" => AUDIENCE])),
            json_response(jdoe(&php_array!["aud" => "https://other.example.net"])),
        ],
        None,
    );

    assert_eq!(
        "jdoe",
        identifier(&create_handler_with(&client, audience_options(&[AUDIENCE])))
    );
    assert_bad_credentials(
        &format!("The token is not intended for any of the audiences \"{AUDIENCE}\"."),
        &create_handler_with(&client, audience_options(&[AUDIENCE])),
    );
}

/// (The case `'a non-string'` cannot be written: an audience is a string.)
#[rstest]
#[case::an_empty_string(&[""])]
#[case::an_empty_string_among_others(&[AUDIENCE, ""])]
fn testRejectsAnAudienceNamingNothing(#[case] audiences: &[&str]) {
    let e = Oauth2TokenHandler::new(shared(&client(vec![], None)), audience_options(audiences))
        .err()
        .unwrap();

    assert!(e.is_a("InvalidArgumentException"));
    assert!(
        e.message
            .contains("must be a non-empty string or a list of non-empty strings"),
        "{}",
        e.message
    );
}

/// RFC 7662 §2.2 types `iss` and `aud` as strings, so a response carrying
/// anything else names neither an issuer nor an audience this resource
/// server can be compared against: an array would be juggled into the string
/// "Array", and a number into a string that the audience of a resource
/// server identified by digits would match.
#[rstest]
fn testRefusesANonStringIssuer() {
    let client = client(
        vec![json_response(jdoe(&php_array!["iss" => list(&[ISSUER])]))],
        Some(ENDPOINT),
    );

    assert_bad_credentials(
        &format!("The token was issued by \"\", where \"{ISSUER}\" was expected."),
        &create_handler_with(&client, issuer_options()),
    );
}

#[rstest]
fn testRefusesANonStringAudience() {
    let client = client(
        vec![json_response(jdoe(&php_array!["aud" => 123]))],
        Some(ENDPOINT),
    );

    assert_bad_credentials(
        "The token is not intended for any of the audiences \"123\".",
        &create_handler_with(&client, audience_options(&["123"])),
    );
}

/// `'introspection.'.hash('sha256', 'a-secret-token')`.
fn cache_key() -> Vec<u8> {
    use sha2::{Digest, Sha256};

    let digest = Sha256::digest(b"a-secret-token");
    let hash = php2rs_compatibility_tools::value::url::bin2hex(&digest);
    [b"introspection.".as_slice(), hash.as_ref()].concat()
}

/// `$item->getMetadata()[$item::METADATA_EXPIRY] - microtime(true)` is
/// about `seconds`.
fn assert_expires_in(cache: &ArrayAdapter, key: &[u8], seconds: f64) {
    let item = cache.get_item(key).unwrap();
    let Value::Float(expiry) = at(&item.get_metadata(), METADATA_EXPIRY) else {
        panic!("no expiry");
    };
    assert!((expiry - php2rs_compatibility_tools::value::clock::microtime() - seconds).abs() < 2.0);
}

/// The pool is keyed by the digest of the token, so it never holds a usable
/// credential.
#[rstest]
fn testCachesTheResponseOfAnActiveToken() {
    let claims = jdoe(&php_array!["exp" => NOW + 3600]);
    let client = client(vec![json_response(claims)], None);
    let mut handler = create_handler(&client);
    let cache = Arc::new(ArrayAdapter::new());
    handler
        .enable_cache(discovery_cache(&cache), "introspection.", 60)
        .unwrap();

    assert_eq!("jdoe", identifier(&handler));
    assert_eq!("jdoe", identifier(&handler));
    assert_eq!(1, client.get_requests_count());
    assert!(cache.has_item(&cache_key()).unwrap());
}

/// The two readings of `active` must agree: a response the handler refuses
/// is a response it must not cache, or arbitrary token values would fill the
/// pool of a resource server whose authorization server reports `active` as
/// a string.
#[rstest]
#[case::inactive(php_array!["active" => false])]
#[case::missing(php_array!["sub" => "jdoe"])]
#[case::stringly_typed_false(php_array!["active" => "false", "sub" => "jdoe"])]
#[case::stringly_typed_true(php_array!["active" => "true", "sub" => "jdoe"])]
#[case::the_number_one(php_array!["active" => 1, "sub" => "jdoe"])]
#[case::no(php_array!["active" => "no", "sub" => "jdoe"])]
#[case::not_a_boolean_at_all(php_array!["active" => "bogus", "sub" => "jdoe"])]
fn testDoesNotCacheTheResponseOfAnInactiveToken(#[case] claims: PhpArray) {
    let client = client(
        vec![json_response(claims.clone()), json_response(claims)],
        None,
    );
    let mut handler = create_handler(&client);
    let cache = Arc::new(ArrayAdapter::new());
    handler
        .enable_cache(discovery_cache(&cache), "introspection.", 60)
        .unwrap();

    assert_bad_credentials(INACTIVE, &handler);
    assert_bad_credentials(INACTIVE, &handler);
    assert_eq!(2, client.get_requests_count());
    assert!(!cache.has_item(&cache_key()).unwrap());
}

/// RFC 7662 §4 forbids caching a response beyond the `exp` it reports, so
/// the hour asked for here is cut down to the ten seconds the token still
/// has to live.
#[rstest]
fn testDoesNotCacheAResponseBeyondItsExpiration() {
    let mut handler = handler_of(jdoe(&php_array!["exp" => NOW + 10]));
    let cache = Arc::new(ArrayAdapter::new());
    handler
        .enable_cache(discovery_cache(&cache), "introspection.", 3600)
        .unwrap();

    assert_eq!("jdoe", identifier(&handler));

    assert_expires_in(&cache, &cache_key(), 10.0);
}

#[rstest]
fn testRejectsANonPositiveCacheLifetime() {
    let e = create_handler(&client(vec![], None))
        .enable_cache(Arc::new(ArrayAdapter::new()), "introspection.", 0)
        .unwrap_err();

    assert!(e.is_a("InvalidArgumentException"));
    assert_eq!(
        "The introspection cache lifetime must be a positive number of seconds, 0 given.",
        e.message
    );
}

/// RFC 9701 §4: the JWT response is served to a request announcing that
/// media type.
///
/// RFC 9701 §5 spells the `typ` header without the `application/` prefix RFC
/// 7515 §4.1.9 makes optional, and a media type is case-insensitive, so all
/// three spellings name the same type.
#[rstest]
#[case::the_spelling_of_rfc_9701("token-introspection+jwt")]
#[case::the_optional_application_prefix("application/token-introspection+jwt")]
#[case::another_case("Token-Introspection+JWT")]
fn testVerifiesASignedIntrospectionResponse(#[case] token_type: &'static str) {
    let recorder = Recorder::default();
    let client = recorder.client(Some(ENDPOINT), move |_| {
        JwtResponse {
            token_type: Some(token_type),
            ..JwtResponse::default()
        }
        .of(&json(&jdoe_payload()))
    });

    let user_badge = create_signed_response_handler(&client, true)
        .get_user_badge_from("a-secret-token")
        .unwrap();

    assert_eq!(
        Some("Accept: application/token-introspection+jwt".to_owned()),
        recorder.requests()[0].header("accept")
    );
    assert_eq!("jdoe", user_badge.get_user_identifier().unwrap());
    assert!(
        Value::Array(jdoe(&PhpArray::new()))
            .identical(&Value::Array(user_badge.get_attributes().unwrap().clone()))
    );
}

/// RFC 9701 §5 names one media type, so the JWT branch is taken on that type
/// and on nothing that merely starts with it, while the parameters and the
/// case a `Content-Type` may carry are read.
#[rstest]
#[case::the_media_type("application/token-introspection+jwt", true)]
#[case::with_a_parameter("application/token-introspection+jwt; charset=utf-8", true)]
#[case::another_case("Application/Token-Introspection+JWT", true)]
#[case::another_media_type_starting_with_it("application/token-introspection+jwtfoo", false)]
#[case::plain_json("application/json", false)]
fn testReadsTheMediaTypeOfTheResponseAtItsBoundary(
    #[case] content_type: &str,
    #[case] is_jwt: bool,
) {
    let handler = signed_response_handler_of(
        JwtResponse {
            content_type,
            ..JwtResponse::default()
        }
        .of(&json(&jdoe_payload())),
    );

    if is_jwt {
        assert_eq!("jdoe", identifier(&handler));
    } else {
        assert_bad_credentials(
            &format!(
                "A signed introspection response is required, but the authorization server answered with \"{}\".",
                content_type.to_lowercase()
            ),
            &handler,
        );
    }
}

/// `new JsonMockResponse(['keys' => [self::publicJwk()->all() + ['use' =>
/// 'sig']]], $info)`.
fn jwks_response(info: PhpArray) -> Arc<MockResponse> {
    let key = public_key(&ec_jwk(), &php_array!["use" => "sig"]);
    json_response_with(
        php_array!["keys" => PhpArray::list([Value::Array(key)])],
        info,
    )
}

/// The metadata of an authorization server.
fn metadata_response(issuer: &str, jwks_uri: &str) -> Arc<MockResponse> {
    json_response(php_array!["issuer" => issuer, "jwks_uri" => jwks_uri])
}

/// A handler that reads the keys from the metadata of `issuer`.
fn metadata_handler(
    client: &Arc<MockHttpClient>,
    issuer: &str,
    cache: &Arc<ArrayAdapter>,
) -> Oauth2TokenHandler {
    let mut handler = create_handler_with(client, server_options(issuer));
    handler.enable_signed_response(es256(), None, true);
    handler
        .enable_signed_response_discovery(discovery_cache(cache), shared(client), "metadata.")
        .unwrap();
    handler
}

/// RFC 8414 §3 inserts the well-known path between the host and the path of
/// the issuer, where OIDC Discovery 1.0 appends it, so a tenant issuer must
/// still reach the right document.
#[rstest]
#[case::a_bare_origin(
    "https://as.example.com",
    "https://as.example.com/.well-known/oauth-authorization-server"
)]
#[case::an_issuer_carrying_a_path(
    "https://as.example.com/tenant1",
    "https://as.example.com/.well-known/oauth-authorization-server/tenant1"
)]
fn testReadsTheKeysFromTheAuthorizationServerMetadata(
    #[case] issuer: &'static str,
    #[case] metadata_url: &str,
) {
    let recorder = Recorder::default();
    let client = recorder.client(Some(ENDPOINT), move |request| {
        if request.url.contains("/.well-known/") {
            metadata_response(issuer, "https://as.example.com/jwks")
        } else if request.url.contains("/jwks") {
            jwks_response(PhpArray::new())
        } else {
            jwt_response(&signed_response_payload(jdoe(&PhpArray::new()), issuer))
        }
    });

    let handler = metadata_handler(&client, issuer, &Arc::new(ArrayAdapter::new()));

    assert_eq!("jdoe", identifier(&handler));
    assert!(recorder.urls().iter().any(|url| url == metadata_url));
}

#[rstest]
fn testCachesTheMetadataKeysUntilTheirExpiresOnTheClock() {
    let client = Recorder::default().client(Some(ENDPOINT), |request| {
        if request.url.contains("/.well-known/") {
            metadata_response(ISSUER, "https://as.example.com/jwks")
        } else if request.url.contains("/jwks") {
            jwks_response(php_array![
                "response_headers" => php_array!["Expires" => "Fri, 21 Jun 2024 20:10:00 GMT"],
            ])
        } else {
            jwt_response(&jdoe_payload())
        }
    });

    let cache = Arc::new(ArrayAdapter::new());
    let handler = metadata_handler(&client, ISSUER, &cache);

    assert_eq!("jdoe", identifier(&handler));

    assert_expires_in(&cache, b"metadata.", 600.0);
}

#[rstest]
fn testResetReadsTheAuthorizationServerMetadataAgain() {
    let jwks_uri = Arc::new(Mutex::new("https://as.example.com/jwks-a"));
    let recorder = Recorder::default();
    let current = Arc::clone(&jwks_uri);
    let client = recorder.client(Some(ENDPOINT), move |request| {
        if request.url.contains("/.well-known/") {
            let uri = *current.lock().unwrap_or_else(PoisonError::into_inner);
            metadata_response(ISSUER, uri)
        } else if request.url.contains("/jwks") {
            jwks_response(PhpArray::new())
        } else {
            jwt_response(&jdoe_payload())
        }
    });

    let cache = Arc::new(ArrayAdapter::new());
    let handler = metadata_handler(&client, ISSUER, &cache);

    handler.get_user_badge_from("a-secret-token").unwrap();
    *jwks_uri.lock().unwrap() = "https://as.example.com/jwks-b";
    cache.clear();
    handler.reset();
    handler.get_user_badge_from("a-secret-token").unwrap();

    let requested: Vec<String> = recorder
        .urls()
        .into_iter()
        .filter(|url| url.contains("/jwks"))
        .collect();
    assert_eq!(
        vec![
            "https://as.example.com/jwks-a",
            "https://as.example.com/jwks-b"
        ],
        requested
    );
}

/// The options are asserted after the call: the handler turns every
/// exception the response factory raises into a `BadCredentialsException`, a
/// failed assertion included.
#[rstest]
fn testMetadataJwksDoesNotFollowRedirects() {
    let recorder = Recorder::default();
    let client = recorder.client(Some(ENDPOINT), |request| {
        if request.url.contains("/.well-known/") {
            metadata_response(ISSUER, "https://as.example.com/jwks")
        } else if request.url.contains("/jwks") {
            MockResponse::new(
                "",
                php_array![
                    "http_code" => 301,
                    "response_headers" => php_array!["location" => "https://other.example.com/jwks"],
                ],
            )
        } else {
            jwt_response(&jdoe_payload())
        }
    });

    let result = metadata_handler(&client, ISSUER, &Arc::new(ArrayAdapter::new()))
        .get_user_badge_from("a-secret-token");
    assert!(result.is_err_and(|e: Error| e.is_a("BadCredentialsException")));

    let requests = recorder.requests();
    let jwks_request = requests
        .iter()
        .find(|request| request.url.contains("/jwks"))
        .unwrap();
    assert_eq!(Value::Int(0), at(&jwks_request.options, "max_redirects"));
}

#[rstest]
fn testRejectsAnIntrospectionResponseSignedWithAnotherKey() {
    let response = JwtResponse {
        jwk: other_ec_jwk(),
        ..JwtResponse::default()
    }
    .of(&json(&jdoe_payload()));

    assert_bad_credentials(
        "The signature of the introspection response is invalid.",
        &signed_response_handler_of(response),
    );
}

/// RFC 9701 §8.1: without the `typ` check, an access token of the same
/// issuer would do.
#[rstest]
fn testRejectsAnIntrospectionResponseWithoutTheExpectedType() {
    let response = JwtResponse {
        token_type: Some("JWT"),
        ..JwtResponse::default()
    }
    .of(&json(&jdoe_payload()));

    assert_bad_credentials(
        "The \"typ\" header is invalid.",
        &signed_response_handler_of(response),
    );
}

/// RFC 9701 §8.1: the `typ` header is what tells an introspection response
/// from another JWT of the same issuer, so one carrying none is not an
/// introspection response either.
#[rstest]
fn testRejectsAnIntrospectionResponseWithoutAnyType() {
    let response = JwtResponse {
        token_type: None,
        ..JwtResponse::default()
    }
    .of(&json(&jdoe_payload()));

    assert_bad_credentials(
        "The following header parameters are mandatory: typ.",
        &signed_response_handler_of(response),
    );
}

/// RFC 9701 §5 wraps the members in a JSON object, so a payload that is not
/// one carries no claim to check: it is refused before the checkers, which
/// only ever read an array.
#[rstest]
fn testRejectsAnIntrospectionResponseWhosePayloadIsNotAnObject() {
    assert_bad_credentials(
        "The payload of the introspection response is not a JSON object.",
        &signed_response_handler_of(JwtResponse::default().of("\"nope\"")),
    );
}

/// RFC 9701 §5: the algorithm is the one the resource server declared, not
/// the one the response names.
#[rstest]
fn testRejectsAnIntrospectionResponseSignedWithAnotherAlgorithm() {
    let response = JwtResponse {
        jwk: Jwk::new(php_array![
            "kty" => "oct",
            "k" => "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE",
        ])
        .unwrap(),
        algorithm: Arc::new(Hs256),
        ..JwtResponse::default()
    }
    .of(&json(&jdoe_payload()));

    assert_bad_credentials(
        "The algorithm \"HS256\" is not supported.",
        &signed_response_handler_of(response),
    );
}

/// RFC 9701 §5: `iss`, `aud` and `iat` are mandatory at the top level.
#[rstest]
#[case::iss("iss")]
#[case::aud("aud")]
#[case::iat("iat")]
fn testRejectsAnIntrospectionResponseWithoutAMandatoryTopLevelClaim(#[case] claim: &str) {
    let payload = without(&jdoe_payload(), claim);

    assert_bad_credentials(
        &format!("The following claims are mandatory: {claim}."),
        &signed_response_handler_of(jwt_response(&payload)),
    );
}

/// The response whose payload has these other claims is refused.
fn assert_payload_rejected(changes: &PhpArray, message: &str) {
    let payload = merge(&jdoe_payload(), changes);

    assert_bad_credentials(message, &signed_response_handler_of(jwt_response(&payload)));
}

#[rstest]
fn testRejectsAnIntrospectionResponseMintedForAnotherAudience() {
    assert_payload_rejected(
        &php_array!["aud" => "https://other-api.example.com"],
        "The \"aud\" claim is invalid.",
    );
}

#[rstest]
fn testRejectsAnIntrospectionResponseIssuedInTheFuture() {
    assert_payload_rejected(
        &php_array!["iat" => NOW + 1],
        "The JWT is issued in the future.",
    );
}

#[rstest]
fn testRejectsAnIntrospectionResponseWhoseMembersAreNotAnObject() {
    assert_payload_rejected(
        &php_array!["token_introspection" => "active"],
        "The \"token_introspection\" claim of the introspection response is not a JSON object.",
    );
}

#[rstest]
fn testRejectsAnIntrospectionResponseWithoutTheTokenIntrospectionClaim() {
    let payload = without(&jdoe_payload(), "token_introspection");

    assert_bad_credentials(
        "The following claims are mandatory: token_introspection.",
        &signed_response_handler_of(jwt_response(&payload)),
    );
}

#[rstest]
fn testRejectsAnIntrospectionResponseFromAnotherIssuer() {
    assert_payload_rejected(
        &php_array!["iss" => "https://evil.example.com/"],
        "Unknown issuer.",
    );
}

#[rstest]
fn testChecksTheIssuerRepeatedInASignedResponse() {
    let introspection = jdoe(&php_array!["iss" => "https://evil.example.com/"]);

    assert_bad_credentials(
        &format!(
            "The token was issued by \"https://evil.example.com/\", where \"{ISSUER}\" was expected."
        ),
        &signed_response_handler_of(jwt_response(&signed_response_payload(
            introspection,
            ISSUER,
        ))),
    );
}

#[rstest]
fn testRejectsAPlainResponseWhenASignedOneIsEnforced() {
    assert_bad_credentials(
        "A signed introspection response is required, but the authorization server answered with \"application/json\".",
        &signed_response_handler_of(json_response(jdoe(&PhpArray::new()))),
    );
}

#[rstest]
fn testAcceptsAPlainResponseWhenASignedOneIsNotEnforced() {
    let recorder = Recorder::default();
    let client = recorder.client(Some(ENDPOINT), |_| {
        json_response(jdoe(&php_array!["iss" => ISSUER, "aud" => AUDIENCE]))
    });

    assert_eq!(
        "jdoe",
        identifier(&create_signed_response_handler(&client, false))
    );
    assert_eq!(
        Some("Accept: application/token-introspection+jwt, application/json".to_owned()),
        recorder.requests()[0].header("accept")
    );
}

#[rstest]
fn testRejectsASignedResponseWhenNoneIsExpected() {
    let client = client(vec![jwt_response(&jdoe_payload())], Some(ENDPOINT));

    assert_bad_credentials(
        "The authorization server returned a JWT introspection response, which this resource server is not configured to verify.",
        &create_handler(&client),
    );
}

#[rstest]
fn testChecksTheDatesAgainstTheSystemTimeWithoutAClock() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(NOW);

    let client = client(
        vec![
            jwt_response(&signed_response_payload(
                jdoe(&php_array!["exp" => NOW + 10]),
                ISSUER,
            )),
            jwt_response(&merge(&jdoe_payload(), &php_array!["iat" => NOW + 1])),
        ],
        Some(ENDPOINT),
    );
    let mut handler = Oauth2TokenHandler::new(shared(&client), server_options(ISSUER)).unwrap();
    handler.enable_signed_response(es256(), Some(public_jwk()), true);

    assert_eq!("jdoe", identifier(&handler));
    assert_bad_credentials("The JWT is issued in the future.", &handler);
}
