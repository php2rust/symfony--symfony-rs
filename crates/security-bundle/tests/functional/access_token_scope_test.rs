//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\AccessTokenTest.php:
//! the protected resource metadata, the scopes, `DPoP`, the decorated and
//! the introspection token handlers, and `loginUser()` on a stateless
//! firewall (the other tests are in `access_token_test.rs`).
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/AccessTokenTest.json`; the cookies' values aside).
//!
//! Upstream: symfony/security-bundle Tests/Functional/AccessTokenTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_framework_bundle::test::SharedClient;
use symfony_http_kernel::program;

use super::access_token_bundle::{self, INTROSPECTION_RESPONSE_FACTORY, normalized_header};
use super::access_token_test::{INVALID_TOKEN, decoded, get, message, server};
use super::app::with_test_case;
use super::scenario::{Outcome, Step, assert_recorded, request, run_with};
use super::steps::{login_user, restart, service, status, with};
use super::tokens::dpop_server;

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\AccessTokenTest";

/// Runs the scenario `name`, with the environment variable `env` while
/// the client is made.
fn scenario_with(
    name: &str,
    root_config: &str,
    debug: bool,
    env: Option<(&str, &str)>,
    mut steps: Vec<Step>,
) -> Vec<Outcome> {
    program::declare(access_token_bundle::program());
    with_test_case(CLASS, name, |case| {
        let globals = case.globals_handle();
        if let Some((name, value)) = env {
            globals
                .lock()
                .expect("the globals")
                .env
                .insert(name, Value::from(value));
            let name = name.to_owned();
            steps.insert(
                0,
                with(move |_| {
                    let mut globals = globals.lock().expect("the globals");
                    globals.env.remove(&Key::from(name.as_str()));
                    Outcome::None
                }),
            );
        }
        let mut outcomes = run_with(case, "AccessToken", &[root_config], debug, steps);
        if env.is_some() {
            outcomes.remove(0);
        }
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })
    .unwrap_or_default()
}

/// [`scenario_with`] without the `debug` option.
fn scenario(name: &str, root_config: &str, steps: Vec<Step>) -> Vec<Outcome> {
    scenario_with(name, root_config, false, None, steps)
}

/// `['HTTP_AUTHORIZATION' => 'Bearer '.$token]`.
fn bearer(token: &str) -> PhpArray {
    server("HTTP_AUTHORIZATION", &format!("Bearer {token}"))
}

/// `$client->request('GET', $path, [], [], ['HTTP_AUTHORIZATION' =>
/// 'Bearer '.$token])`: the response and its `WWW-Authenticate` header.
fn with_token(
    name: &str,
    root_config: &str,
    path: &'static str,
    token: &str,
) -> Option<(Outcome, Outcome)> {
    let outcomes = scenario(name, root_config, get(path, bearer(token)));
    match outcomes.as_slice() {
        [response, header, ..] => Some((response.clone(), header.clone())),
        [] => None,
        other => panic!("no response: {other:?}"),
    }
}

/// A header as an outcome.
fn text(value: &str) -> Outcome {
    Outcome::Text(value.to_owned())
}

/// The challenge of a token without the scopes; `scopes` is the text
/// between the quotes.
fn insufficient_scope(scopes: &str) -> Outcome {
    Outcome::Text(format!(
        "Bearer realm=\"My API\",error=\"insufficient_scope\",error_description=\"The request requires higher privileges than provided by the access token.\",scope=\"{scopes}\""
    ))
}

#[test]
fn testProtectedResourceMetadataIsServedAndAdvertised() {
    let content_type = || Step::Header("Content-Type");
    let mut steps = get("/foo", bearer("INVALID_ACCESS_TOKEN"));
    steps.push(content_type());
    steps.extend(get("/foo", PhpArray::new()));
    steps.push(content_type());
    steps.push(Step::Request(
        "GET",
        "/.well-known/oauth-protected-resource",
        PhpArray::new(),
        PhpArray::new(),
    ));
    steps.push(content_type());
    let outcomes = scenario(
        "testProtectedResourceMetadataIsServedAndAdvertised",
        "config_resource_metadata.yml",
        steps,
    );
    let [
        invalid,
        invalid_header,
        invalid_type,
        missing,
        missing_header,
        missing_type,
        document,
        document_type,
    ] = outcomes.as_slice()
    else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    let plain = text("text/plain; charset=UTF-8");
    assert_eq!(401, invalid.status());
    assert_eq!(
        &text(&format!(
            "{INVALID_TOKEN},resource_metadata=\"http://localhost/.well-known/oauth-protected-resource\""
        )),
        invalid_header
    );
    assert_eq!(&plain, invalid_type);
    assert_eq!("Invalid credentials.", invalid.content());

    // the primary RFC 9728 discovery flow: a client without a token is
    // told where the document is, by the entry point of the firewall
    assert_eq!(401, missing.status());
    assert_eq!(
        &text(
            "Bearer realm=\"My API\",resource_metadata=\"http://localhost/.well-known/oauth-protected-resource\""
        ),
        missing_header
    );
    assert_eq!(&plain, missing_type);
    assert_eq!("Not privileged to request the resource.", missing.content());

    assert_eq!(200, document.status());
    assert_eq!(&text("application/json"), document_type);
    assert_eq!(
        Value::Array(php_array![
            "resource" => "http://localhost",
            "authorization_servers" => php_array!["https://accounts.example.com"],
            "scopes_supported" => php_array!["profile", "email"],
            "bearer_methods_supported" => php_array!["header", "query"],
            "resource_name" => "My API",
            "resource_documentation" => "https://api.example.com/docs",
        ]),
        decoded(document)
    );
}

#[test]
fn testTheProtectedResourceMetadataCanBeReadFromAnyOrigin() {
    let path = "/.well-known/oauth-protected-resource";
    let preflight = php_array![
        "HTTP_ORIGIN" => "https://client.example.org",
        "HTTP_ACCESS_CONTROL_REQUEST_METHOD" => "GET",
        "HTTP_ACCESS_CONTROL_REQUEST_HEADERS" => "mcp-protocol-version",
    ];
    let origin = server("HTTP_ORIGIN", "https://client.example.org");
    let outcomes = scenario(
        "testTheProtectedResourceMetadataCanBeReadFromAnyOrigin",
        "config_resource_metadata.yml",
        vec![
            Step::Request("OPTIONS", path, PhpArray::new(), preflight),
            Step::Header("Access-Control-Allow-Origin"),
            Step::Header("Access-Control-Allow-Headers"),
            Step::Request("GET", path, PhpArray::new(), origin),
            Step::Header("Access-Control-Allow-Origin"),
        ],
    );
    let [options, options_origin, options_headers, document, origin] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(204, options.status());
    assert_eq!(&text("*"), options_origin);
    assert_eq!(&text("*"), options_headers);
    assert_eq!(200, document.status());
    assert_eq!(&text("*"), origin);
}

#[test]
fn testNoProtectedResourceMetadataRouteWithoutTheConfiguration() {
    let outcomes = scenario(
        "testNoProtectedResourceMetadataRouteWithoutTheConfiguration",
        "config_header_default.yml",
        vec![status(
            "GET",
            "/.well-known/oauth-protected-resource",
            PhpArray::new(),
        )],
    );
    let [status] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(&Outcome::Int(404), status);
}

#[rstest]
#[case::url(
    "testTheEnvVarsOfTheResourceAreResolvedWhenTheContainerIsCompiled #0",
    "config_resource_metadata_env.yml",
    ("RESOURCE_URL", "http://localhost/foo")
)]
#[case::host(
    "testTheEnvVarsOfTheResourceAreResolvedWhenTheContainerIsCompiled #1",
    "config_resource_metadata_env_host.yml",
    ("RESOURCE_HOST", "localhost")
)]
fn testTheEnvVarsOfTheResourceAreResolvedWhenTheContainerIsCompiled(
    #[case] name: &str,
    #[case] root_config: &str,
    #[case] env: (&str, &str),
) {
    let mut steps = vec![Step::DisableReboot];
    steps.extend(get("/foo", PhpArray::new()));
    steps.push(Step::Request(
        "GET",
        "/.well-known/oauth-protected-resource/foo",
        PhpArray::new(),
        PhpArray::new(),
    ));
    let outcomes = scenario_with(name, root_config, true, Some(env), steps);
    let [_, _, header, document] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(
        &text(
            "Bearer resource_metadata=\"http://localhost/.well-known/oauth-protected-resource/foo\""
        ),
        header
    );
    assert_eq!(200, document.status());
    assert_eq!(
        Some(&Value::from("http://localhost/foo")),
        decoded(document)
            .as_array()
            .and_then(|d| d.get(&Key::from("resource")))
    );
}

#[rstest]
#[case::localhost(
    "testAResourcePathIsResolvedAgainstTheOriginOfTheRequest #0",
    "http://localhost",
    "http://localhost/foo",
    "http://localhost/.well-known/oauth-protected-resource/foo"
)]
#[case::api(
    "testAResourcePathIsResolvedAgainstTheOriginOfTheRequest #1",
    "https://api.example.com",
    "https://api.example.com/foo",
    "https://api.example.com/.well-known/oauth-protected-resource/foo"
)]
fn testAResourcePathIsResolvedAgainstTheOriginOfTheRequest(
    #[case] name: &str,
    #[case] origin: &str,
    #[case] resource: &'static str,
    #[case] metadata: &'static str,
) {
    let mut steps = get(resource, PhpArray::new());
    steps.push(Step::Request(
        "GET",
        metadata,
        PhpArray::new(),
        PhpArray::new(),
    ));
    let outcomes = scenario_with(name, "config_resource_metadata_path.yml", true, None, steps);
    let [response, header, document] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(401, response.status());
    assert_eq!(
        &Outcome::Text(format!(
            "Bearer resource_metadata=\"{origin}/.well-known/oauth-protected-resource/foo\""
        )),
        header
    );
    assert_eq!(200, document.status());
    assert_eq!(
        Value::Array(php_array![
            "resource" => format!("{origin}/foo"),
            "authorization_servers" => php_array!["https://accounts.example.com"],
            "bearer_methods_supported" => php_array!["header"],
        ]),
        decoded(document)
    );
}

#[test]
fn testAccessControlGrantedOnTheScopesTheTokenCarries() {
    let Some((response, header)) = with_token(
        "testAccessControlGrantedOnTheScopesTheTokenCarries",
        "config_scope.yml",
        "/foo",
        "SCOPED_ACCESS_TOKEN",
    ) else {
        return;
    };
    assert_eq!(200, response.status());
    assert_eq!(message("Welcome @dunglas!"), decoded(&response));
    assert_eq!(Outcome::None, header);
}

#[test]
fn testTheInsufficientScopeChallengeAdvertisesTheResourceMetadata() {
    let Some((response, header)) = with_token(
        "testTheInsufficientScopeChallengeAdvertisesTheResourceMetadata",
        "config_scope_metadata.yml",
        "/foo",
        "VALID_ACCESS_TOKEN",
    ) else {
        return;
    };
    assert_eq!(403, response.status());
    let Outcome::Text(challenge) = insufficient_scope("openid profile:read") else {
        return;
    };
    assert_eq!(
        Outcome::Text(format!(
            "{challenge},resource_metadata=\"http://localhost/.well-known/oauth-protected-resource\""
        )),
        header
    );
}

#[test]
fn testAccessControlDeniedOnAMissingScope() {
    let mut steps = get("/foo", bearer("VALID_ACCESS_TOKEN"));
    steps.push(Step::Header("Content-Type"));
    let outcomes = scenario(
        "testAccessControlDeniedOnAMissingScope",
        "config_scope.yml",
        steps,
    );
    let [response, header, content_type] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(403, response.status());
    assert_eq!(&insufficient_scope("openid profile:read"), header);
    assert_eq!(&text("text/plain; charset=UTF-8"), content_type);
    assert_eq!(
        "The request requires higher privileges than provided by the access token.",
        response.content()
    );
}

#[test]
fn testTheApplicationWideAccessDeniedUrlStillApplies() {
    let Some((response, header)) = with_token(
        "testTheApplicationWideAccessDeniedUrlStillApplies",
        "config_scope_denied_url.yml",
        "/foo",
        "VALID_ACCESS_TOKEN",
    ) else {
        return;
    };
    assert_eq!(200, response.status());
    assert_eq!(message("Welcome anonymous!"), decoded(&response));
    assert_eq!(Outcome::None, header);
}

#[test]
fn testTheApplicationWideAccessDeniedHandlerStillAnswersTheDenialsItUsedTo() {
    let mut steps = get("/bar", bearer("VALID_ACCESS_TOKEN"));
    steps.extend(get("/foo", bearer("VALID_ACCESS_TOKEN")));
    let outcomes = scenario(
        "testTheApplicationWideAccessDeniedHandlerStillAnswersTheDenialsItUsedTo",
        "config_scope_app_handler.yml",
        steps,
    );
    let [role, role_header, scope, scope_header] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(403, role.status());
    assert_eq!(message("Denied by the application."), decoded(role));
    assert_eq!(&Outcome::None, role_header);
    assert_eq!(403, scope.status());
    assert_eq!(&insufficient_scope("openid profile:read"), scope_header);
}

#[test]
fn testAllowIfDeniedOnTheScopesItsChecksRequire() {
    let Some((response, header)) = with_token(
        "testAllowIfDeniedOnTheScopesItsChecksRequire",
        "config_scope_expression.yml",
        "/foo",
        "SCOPED_ACCESS_TOKEN",
    ) else {
        return;
    };
    assert_eq!(403, response.status());
    assert_eq!(insufficient_scope("profile:write admin:manage"), header);
}

#[test]
fn testIsGrantedDeniedOnAMissingScope() {
    let Some((response, header)) = with_token(
        "testIsGrantedDeniedOnAMissingScope",
        "config_scope.yml",
        "/scoped",
        "SCOPED_ACCESS_TOKEN",
    ) else {
        return;
    };
    assert_eq!(403, response.status());
    assert_eq!(insufficient_scope("profile:write"), header);
}

#[test]
fn testIsGrantedDeniedOnOneOfTheScopesAnAttributeRequires() {
    let Some((response, header)) = with_token(
        "testIsGrantedDeniedOnOneOfTheScopesAnAttributeRequires",
        "config_scope.yml",
        "/all-scopes",
        "SCOPED_ACCESS_TOKEN",
    ) else {
        return;
    };
    assert_eq!(403, response.status());
    assert_eq!(insufficient_scope("openid profile:write"), header);
}

#[test]
fn testADenialNoScopeTookPartInKeepsThePlainForbiddenResponse() {
    // the error page: its status only
    let outcomes = scenario(
        "testADenialNoScopeTookPartInKeepsThePlainForbiddenResponse",
        "config_scope.yml",
        vec![
            with(|client| {
                Outcome::Int(get_foo(client, "/bar", bearer("VALID_ACCESS_TOKEN")).status())
            }),
            Step::Header("WWW-Authenticate"),
        ],
    );
    let [status, header] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(&Outcome::Int(403), status);
    assert_eq!(&Outcome::None, header);
}

/// `$client->request('GET', $path, [], [], $server)`.
fn get_foo(client: &SharedClient, path: &str, server: PhpArray) -> Outcome {
    let options = RequestOptions {
        server,
        ..RequestOptions::default()
    };
    request(client, "GET", path, options)
}

/// The response's `WWW-Authenticate` header, or an empty text.
fn challenge(client: &SharedClient) -> String {
    client.with(|browser| {
        browser.get_response().expect("getResponse").with(|r| {
            r.headers()
                .get("WWW-Authenticate", None)
                .map_or_default(|h| h.to_string_lossy().into_owned())
        })
    })
}

#[test]
fn testDpopBoundTokenIsAcceptedOnceWithItsProof() {
    let outcomes = scenario(
        "testDpopBoundTokenIsAcceptedOnceWithItsProof",
        "config_dpop.yml",
        vec![with(|client| {
            let server = dpop_server("DPoP");
            let mut results = Vec::new();
            for _ in 0..2 {
                let response = get_foo(client, "/foo", server.clone());
                results.push(response.status().to_string());
                results.push(response.content().to_owned());
                results.push(challenge(client));
            }
            Outcome::Texts(results)
        })],
    );
    let [Outcome::Texts(results)] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!("200", results[0]);
    assert_eq!("{\"message\":\"Welcome @dunglas!\"}", results[1]);
    assert_eq!("401", results[3]);
    assert_eq!(
        "DPoP realm=\"My API\",error=\"invalid_dpop_proof\",error_description=\"Invalid credentials.\",algs=\"ES256 RS256\"",
        results[5]
    );
}

/// A token that is bound to a `DPoP` key, sent as a bearer token: the
/// status and the challenge.
fn dpop_as_bearer(name: &str, root_config: &str, expected: &str) {
    let outcomes = scenario(
        name,
        root_config,
        vec![with(|client| {
            let response = get_foo(client, "/foo", dpop_server("Bearer"));
            Outcome::Texts(vec![response.status().to_string(), challenge(client)])
        })],
    );
    let [Outcome::Texts(results)] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!("401", results[0]);
    assert_eq!(expected, results[1]);
}

#[test]
fn testDpopFirewallDoesNotReadABearerToken() {
    dpop_as_bearer(
        "testDpopFirewallDoesNotReadABearerToken",
        "config_dpop.yml",
        "DPoP realm=\"My API\",algs=\"ES256 RS256\"",
    );
}

#[test]
fn testBearerFirewallRefusesADpopBoundToken() {
    dpop_as_bearer(
        "testBearerFirewallRefusesADpopBoundToken",
        "config_oidc.yml",
        INVALID_TOKEN,
    );
}

#[rstest]
#[case::oidc(
    "testOidcDiscoveryHandlerDecoratedWithoutResetSurvivesServicesReset #0",
    "config_oidc_discovery_decorated.yml"
)]
#[case::oidc_user_info(
    "testOidcDiscoveryHandlerDecoratedWithoutResetSurvivesServicesReset #1",
    "config_oidc_user_info_discovery_decorated.yml"
)]
fn testOidcDiscoveryHandlerDecoratedWithoutResetSurvivesServicesReset(
    #[case] name: &str,
    #[case] root_config: &str,
) {
    let mut steps = vec![Step::DisableReboot];
    steps.extend(get("/foo", bearer("INVALID_ACCESS_TOKEN")));
    steps.extend(get("/foo", bearer("INVALID_ACCESS_TOKEN")));
    let outcomes = scenario(name, root_config, steps);
    let [_, first, _, second, _] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(401, first.status());
    assert_eq!(401, second.status());
}

/// The first request of the introspection endpoint: method, URL, the
/// `Authorization` and `Accept` header lines, and the body.
fn introspection_request(client: &SharedClient) -> Outcome {
    let endpoint = service(client, INTROSPECTION_RESPONSE_FACTORY);
    let requests = endpoint
        .as_object()
        .and_then(|o| o.properties().get(&Key::from("requests")).cloned())
        .expect("the requests");
    let first = requests
        .as_array()
        .and_then(|r| r.values().next())
        .and_then(Value::as_array)
        .expect("a request");
    let text = |array: &PhpArray, name: &str| {
        array
            .get(&Key::from(name))
            .and_then(Value::to_php_string)
            .map_or_default(|s| s.to_string_lossy().into_owned())
    };
    let options = first
        .get(&Key::from("options"))
        .and_then(Value::as_array)
        .expect("the options");
    let header = |name: &str| normalized_header(options, name).unwrap_or_default();
    Outcome::Texts(vec![
        text(first, "method"),
        text(first, "url"),
        header("authorization"),
        header("accept"),
        text(options, "body"),
    ])
}

#[test]
fn testOAuth2IntrospectionSuccess() {
    let mut steps = get("/foo", bearer("VALID_ACCESS_TOKEN"));
    steps.push(with(introspection_request));
    let outcomes = scenario("testOAuth2IntrospectionSuccess", "config_oauth2.yml", steps);
    let [response, _, Outcome::Texts(request)] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(200, response.status());
    assert_eq!(message("Welcome @dunglas!"), decoded(response));
    assert_eq!("POST", request[0]);
    assert_eq!(
        "https://authorization-server.example.com/token/introspect",
        request[1]
    );
    assert_eq!("Authorization: Basic Y2xpZW50OnBhc3N3b3Jk", request[2]);
    assert_eq!(
        "token=VALID_ACCESS_TOKEN&token_type_hint=access_token",
        request[4]
    );
}

#[test]
fn testOAuth2IntrospectionFailureOnAnInactiveToken() {
    let Some((response, header)) = with_token(
        "testOAuth2IntrospectionFailureOnAnInactiveToken",
        "config_oauth2.yml",
        "/foo",
        "INVALID_ACCESS_TOKEN",
    ) else {
        return;
    };
    assert_eq!(401, response.status());
    assert_eq!(Outcome::Text(INVALID_TOKEN.to_owned()), header);
}

#[test]
fn testOAuth2IntrospectionSuccessWithASignedResponse() {
    let mut steps = get("/foo", bearer("SIGNED_ACCESS_TOKEN"));
    steps.push(with(introspection_request));
    let outcomes = scenario(
        "testOAuth2IntrospectionSuccessWithASignedResponse",
        "config_oauth2_signed.yml",
        steps,
    );
    let [response, _, Outcome::Texts(request)] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(200, response.status());
    assert_eq!(message("Welcome @dunglas!"), decoded(response));
    assert_eq!("Accept: application/token-introspection+jwt", request[3]);
}

#[test]
fn testOAuth2IntrospectionFailureOnAnUnsignedResponse() {
    let Some((response, header)) = with_token(
        "testOAuth2IntrospectionFailureOnAnUnsignedResponse",
        "config_oauth2_signed.yml",
        "/foo",
        "VALID_ACCESS_TOKEN",
    ) else {
        return;
    };
    assert_eq!(401, response.status());
    assert_eq!(Outcome::Text(INVALID_TOKEN.to_owned()), header);
}

#[test]
fn testOAuth2IntrospectionFailureOnAForeignIssuer() {
    let Some((response, header)) = with_token(
        "testOAuth2IntrospectionFailureOnAForeignIssuer",
        "config_oauth2.yml",
        "/foo",
        "FOREIGN_ISSUER_ACCESS_TOKEN",
    ) else {
        return;
    };
    assert_eq!(401, response.status());
    assert_eq!(Outcome::Text(INVALID_TOKEN.to_owned()), header);
}

#[test]
fn testOAuth2IntrospectionFailureOnAUserTheUserProviderDoesNotKnow() {
    let Some((response, header)) = with_token(
        "testOAuth2IntrospectionFailureOnAUserTheUserProviderDoesNotKnow",
        "config_oauth2.yml",
        "/foo",
        "UNKNOWN_USER_ACCESS_TOKEN",
    ) else {
        return;
    };
    assert_eq!(401, response.status());
    assert_eq!(Outcome::Text(INVALID_TOKEN.to_owned()), header);
}

/// `$client->loginUser(new InMemoryUser($name, null, ['ROLE_USER']),
/// 'api', $attributes)`.
fn login(name: &'static str, attributes: PhpArray) -> Step {
    login_user(name, None, "api", attributes)
}

/// Runs `steps` after `loginUser()` of `name`.
fn logged_in(name: &str, user: &'static str, steps: Vec<Step>) -> Vec<Outcome> {
    let mut all = vec![login(user, PhpArray::new())];
    all.extend(steps);
    scenario(name, "config_login_user.yml", all)
}

#[test]
fn testLoginUserOnAStatelessFirewallSurvivesKernelReboots() {
    let mut steps = get("/foo", PhpArray::new());
    steps.extend(get("/foo", PhpArray::new()));
    let outcomes = logged_in(
        "testLoginUserOnAStatelessFirewallSurvivesKernelReboots",
        "dunglas",
        steps,
    );
    let [_, first, _, second, _] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    for response in [first, second] {
        assert_eq!(200, response.status());
        assert_eq!(message("Welcome @dunglas!"), decoded(response));
    }
}

#[test]
fn testLoginUserOnAStatelessFirewallGivesTheTokenAttributes() {
    let attributes = |scope: &str| php_array!["oauth2_scope" => php_array![scope]];
    let mut steps = vec![login("dunglas", attributes("profile:write"))];
    steps.extend(get("/scoped", PhpArray::new()));
    steps.push(login("dunglas", attributes("profile:read")));
    steps.extend(get("/scoped", PhpArray::new()));
    let outcomes = scenario(
        "testLoginUserOnAStatelessFirewallGivesTheTokenAttributes",
        "config_login_user.yml",
        steps,
    );
    let [_, granted, _, _, denied, header] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(200, granted.status());
    assert_eq!(403, denied.status());
    assert_eq!(&insufficient_scope("profile:write"), header);
}

#[test]
fn testLoginUserOnAStatelessFirewallLoadsTheUserFromItsUserProvider() {
    let outcomes = logged_in(
        "testLoginUserOnAStatelessFirewallLoadsTheUserFromItsUserProvider",
        "unknown",
        get("/foo", PhpArray::new()),
    );
    let [_, response, _] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(401, response.status());
}

#[test]
fn testAnAccessTokenSentWithTheRequestPrevailsOverLoginUser() {
    let outcomes = logged_in(
        "testAnAccessTokenSentWithTheRequestPrevailsOverLoginUser",
        "dunglas",
        get("/foo", bearer("INVALID_ACCESS_TOKEN")),
    );
    let [_, response, _] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(401, response.status());
}

#[test]
fn testRestartLogsOutOfAStatelessFirewall() {
    let mut steps = get("/foo", PhpArray::new());
    steps.push(restart());
    steps.extend(get("/foo", PhpArray::new()));
    let outcomes = logged_in("testRestartLogsOutOfAStatelessFirewall", "dunglas", steps);
    let [_, before, _, _, after, _] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(200, before.status());
    assert_eq!(401, after.status());
}
