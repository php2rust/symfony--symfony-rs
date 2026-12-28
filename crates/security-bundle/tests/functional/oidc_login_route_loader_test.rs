//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\OidcLoginRouteLoaderTest.php.
//!
//! Each test's results are also compared with PHP's
//! (`data/functional/OidcLoginRouteLoaderTest.json`): the routes, the
//! authorization request with its random values as `RANDOM`, and the
//! OAuth 2.0 attributes of the session's token.
//!
//! Upstream: symfony/security-bundle Tests/Functional/OidcLoginRouteLoaderTest.php

use php2rs_compatibility_tools::value::json::{JSON_UNESCAPED_SLASHES, encode};
use php2rs_compatibility_tools::value::serialize::Classes;
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::services::token_storage_of;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_deprecation_contracts::collect;
use symfony_framework_bundle::test::SharedClient;
use symfony_http_kernel::program;
use symfony_routing::dependency_injection::router_object::RouterObject;
use symfony_security_core::php::{unserialize, unserialized_token};

use super::app::with_test_case;
use super::oidc_bundle;
use super::scenario::{Outcome, Step, assert_recorded, private_service, request, run};
use super::steps::{login_user, session_value, with};
use super::tokens::{mock_provider, time};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\OidcLoginRouteLoaderTest";

/// Runs the scenario `name` of the `OidcLoginRouteLoader` test case: the
/// last result.
fn scenario(name: &str, root_config: &str, steps: Vec<Step>) -> Option<Outcome> {
    program::declare(oidc_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run(case, "OidcLoginRouteLoader", root_config, steps);
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })?
    .pop()
}

/// A value as a string.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The route collection: of each route its name, path and defaults.
fn routes(client: &SharedClient) -> Vec<String> {
    let router = RouterObject::of(&private_service(client, "router")).expect("a router");
    let collection = router.lock().get_route_collection().expect("the routes");
    let collection = collection.lock();
    collection
        .all()
        .into_iter()
        .map(|(name, route)| {
            let defaults = Value::Array(route.defaults().clone());
            let defaults = encode(&defaults, JSON_UNESCAPED_SLASHES, 512)
                .expect("JSON")
                .json
                .expect("JSON");
            format!(
                "{} {} {}",
                name.to_string_lossy(),
                route.path().to_string_lossy(),
                defaults
            )
        })
        .collect()
}

/// The names of the routes that [`routes`] gave.
fn names(outcome: &Outcome) -> Vec<&str> {
    let Outcome::Texts(routes) = outcome else {
        panic!("not a list of routes: {outcome:?}");
    };
    routes
        .iter()
        .filter_map(|route| route.split(' ').next())
        .collect()
}

#[test]
fn testRouteLoaderCanBeImportedWithoutOidcLoginFirewall() {
    let Some(outcome) = scenario(
        "testRouteLoaderCanBeImportedWithoutOidcLoginFirewall",
        "config.yml",
        vec![with(|client| Outcome::Texts(routes(client)))],
    ) else {
        return;
    };
    let names = names(&outcome);
    assert!(names.contains(&"_logout_main"));
    assert!(!names.contains(&"_oidc_login_callback_oidc"));
}

#[test]
fn testLogoutRouteLoaderServiceIsDeprecated() {
    let Some(outcome) = scenario(
        "testLogoutRouteLoaderServiceIsDeprecated",
        "config_legacy_logout_route_loader.yml",
        vec![with(|client| {
            let (mut lines, deprecations) = collect(|| routes(client));
            lines.extend(
                deprecations
                    .iter()
                    .map(|d| String::from_utf8_lossy(&d.message).into_owned()),
            );
            Outcome::Texts(lines)
        })],
    ) else {
        return;
    };
    let Outcome::Texts(lines) = &outcome else {
        panic!("not a list: {outcome:?}");
    };
    assert_eq!("_logout_main /logout []", lines[0]);
    assert_eq!(
        "Since symfony/security-bundle 8.2: The \"security.route_loader.logout\" service is deprecated, use \"security.route_loader\" instead.",
        lines[1]
    );
}

#[test]
fn testRouteLoaderDeclaresTheCallbackAndStartRoutes() {
    let Some(outcome) = scenario(
        "testRouteLoaderDeclaresTheCallbackAndStartRoutes",
        "config_oidc.yml",
        vec![with(|client| Outcome::Texts(routes(client)))],
    ) else {
        return;
    };
    let Outcome::Texts(routes) = &outcome else {
        panic!("not a list: {outcome:?}");
    };
    assert!(routes.contains(&"_oidc_login_callback_oidc /oidc/callback []".to_owned()));
    assert!(routes.contains(
        &"_oidc_login_start_oidc /oidc/start {\"_controller\":\"security.authenticator.oidc_login.start_controller\",\"firewallName\":\"oidc\"}".to_owned()
    ));
}

/// The start route: the status, the endpoint and the query of the
/// redirection to the provider, with `RANDOM` for each random value.
fn start(client: &SharedClient) -> Outcome {
    mock_provider(client, PhpArray::new(), 200);
    let response = request(client, "GET", "/oidc/start", RequestOptions::default());
    let location = response.location().expect("a location");
    let (endpoint, query) = location.split_once('?').expect("a query");
    let query = parse_str(query.as_bytes());
    let mut lines = vec![response.status().to_string(), endpoint.to_owned()];
    lines.extend(query.iter().map(|(name, value)| {
        let name = String::from_utf8_lossy(&name.bytes()).into_owned();
        let value = string(value);
        let random = ["state", "nonce", "code_challenge"].contains(&name.as_str());
        match (random, value.is_empty()) {
            (true, true) => format!("{name}=EMPTY"),
            (true, false) => format!("{name}=RANDOM"),
            (false, _) => format!("{name}={value}"),
        }
    }));
    Outcome::Texts(lines)
}

/// The lines of [`start`] have each of `expected`.
fn assert_start(outcome: Option<Outcome>, expected: &[&str]) {
    let Some(outcome) = outcome else {
        return;
    };
    let Outcome::Texts(lines) = &outcome else {
        panic!("not a list: {outcome:?}");
    };
    assert_eq!("302", lines[0]);
    assert_eq!("https://accounts.example.com/authorize", lines[1]);
    for line in expected {
        assert!(lines.iter().any(|l| l == line), "{line}: {lines:?}");
    }
}

#[test]
fn testStartRouteRedirectsToTheProvider() {
    let outcome = scenario(
        "testStartRouteRedirectsToTheProvider",
        "config_oidc.yml",
        vec![with(start)],
    );
    assert_start(
        outcome,
        &[
            "response_type=code",
            "client_id=client_id",
            "redirect_uri=http://localhost/oidc/callback",
            "scope=openid",
            "state=RANDOM",
            "nonce=RANDOM",
            "code_challenge=RANDOM",
            "code_challenge_method=S256",
        ],
    );
}

#[test]
fn testTheAuthorizationRequestEventCanTailorTheParams() {
    let outcome = scenario(
        "testTheAuthorizationRequestEventCanTailorTheParams",
        "config_oidc_event.yml",
        vec![with(start)],
    );
    assert_start(outcome, &["prompt=login", "ui_locales=fr-FR"]);
}

#[test]
fn testTheStartRouteNamesTheDpopKey() {
    let outcome = scenario(
        "testTheStartRouteNamesTheDpopKey",
        "config_oidc_dpop.yml",
        vec![with(start)],
    );
    assert_start(
        outcome,
        &["dpop_jkt=-ZESB2kZi6bpH94sLMThCpme8Qsylq6zNUFe9t3o8dQ"],
    );
}

/// A login whose access token has expired, then a request while the
/// provider's token endpoint answers `response`: the token attributes in
/// the session after it, or `None` once the user is logged out.
fn next_request(
    name: &str,
    root_config: &str,
    token_response: PhpArray,
    status: i64,
) -> Option<Outcome> {
    let attributes = php_array![
        "oauth2_access_token" => "access-123",
        "oauth2_refresh_token" => "refresh-123",
        "oauth2_access_token_expires_at" => time() - 1,
    ];
    let request_step = with(move |client: &SharedClient| {
        mock_provider(client, token_response, status);
        token_storage_of(&private_service(client, "security.token_storage"))
            .expect("a token storage")
            .set_token(None)
            .expect("setToken(null)");
        request(client, "GET", "/oidc/start", RequestOptions::default());
        let token = session_value(client, "_security_oidc");
        if token.is_null() {
            return Outcome::None;
        }
        let token = token.to_php_string().expect("a string");
        let token = unserialize(token.as_bytes(), &Classes::new())
            .expect("unserialize")
            .expect("a token");
        let token = unserialized_token(&token).expect("a token");
        let attribute = |name: &str| token.get_attribute(name).expect(name);
        let expires_at = php2rs_compatibility_tools::value::ops::to_int(&attribute(
            "oauth2_access_token_expires_at",
        ));
        Outcome::Texts(vec![
            string(&attribute("oauth2_access_token")),
            string(&attribute("oauth2_refresh_token")),
            if expires_at > time() {
                "renewed".to_owned()
            } else {
                "expired".to_owned()
            },
        ])
    });
    scenario(
        name,
        root_config,
        vec![
            login_user("john", Some("test"), "oidc", attributes),
            request_step,
        ],
    )
}

/// The three texts of [`next_request`].
fn tokens(access: &str, refresh: &str, expiry: &str) -> Outcome {
    Outcome::Texts(vec![
        access.to_owned(),
        refresh.to_owned(),
        expiry.to_owned(),
    ])
}

/// The provider's answer with a new access token.
fn renewed() -> PhpArray {
    php_array![
        "access_token" => "access-456",
        "refresh_token" => "refresh-456",
        "expires_in" => 300,
    ]
}

#[test]
fn testTheAccessTokenIsRenewedOnTheNextRequest() {
    let Some(outcome) = next_request(
        "testTheAccessTokenIsRenewedOnTheNextRequest",
        "config_oidc_refresh.yml",
        renewed(),
        200,
    ) else {
        return;
    };
    assert_eq!(tokens("access-456", "refresh-456", "renewed"), outcome);
}

#[test]
fn testTheAccessTokenIsRenewedOnALazyFirewall() {
    let Some(outcome) = next_request(
        "testTheAccessTokenIsRenewedOnALazyFirewall",
        "config_oidc_refresh_lazy.yml",
        renewed(),
        200,
    ) else {
        return;
    };
    assert_eq!(tokens("access-456", "refresh-456", "renewed"), outcome);
}

#[test]
fn testTheUserIsLoggedOutWhenTheProviderRejectsTheRefreshToken() {
    let Some(outcome) = next_request(
        "testTheUserIsLoggedOutWhenTheProviderRejectsTheRefreshToken",
        "config_oidc_refresh.yml",
        php_array!["error" => "invalid_grant"],
        400,
    ) else {
        return;
    };
    assert_eq!(Outcome::None, outcome);
}

#[test]
fn testTheUserIsLoggedOutOnALazyFirewallWhenTheProviderRejectsTheRefreshToken() {
    let Some(outcome) = next_request(
        "testTheUserIsLoggedOutOnALazyFirewallWhenTheProviderRejectsTheRefreshToken",
        "config_oidc_refresh_lazy.yml",
        php_array!["error" => "invalid_grant"],
        400,
    ) else {
        return;
    };
    assert_eq!(Outcome::None, outcome);
}

#[test]
fn testTheAccessTokenIsNotRenewedWithoutTheOption() {
    let Some(outcome) = next_request(
        "testTheAccessTokenIsNotRenewedWithoutTheOption",
        "config_oidc.yml",
        php_array!["access_token" => "access-456"],
        200,
    ) else {
        return;
    };
    assert_eq!(tokens("access-123", "refresh-123", "expired"), outcome);
}

#[test]
fn testTheAccessTokenIsRenewedWithADpopProof() {
    let Some(outcome) = next_request(
        "testTheAccessTokenIsRenewedWithADpopProof",
        "config_oidc_dpop.yml",
        php_array!["access_token" => "access-456", "token_type" => "DPoP", "expires_in" => 300],
        200,
    ) else {
        return;
    };
    assert_eq!(tokens("access-456", "refresh-123", "renewed"), outcome);
}

#[test]
fn testARenewedAccessTokenTheProviderDidNotBindIsRefused() {
    let Some(outcome) = next_request(
        "testARenewedAccessTokenTheProviderDidNotBindIsRefused",
        "config_oidc_dpop.yml",
        php_array!["access_token" => "access-456", "token_type" => "Bearer", "expires_in" => 300],
        200,
    ) else {
        return;
    };
    assert_eq!(tokens("access-123", "refresh-123", "expired"), outcome);
}
