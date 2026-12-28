//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\OidcBackChannelLogoutTest.php.
//!
//! Each test's results are also compared with PHP's
//! (`data/functional/OidcBackChannelLogoutTest.json`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/OidcBackChannelLogoutTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::services::token_storage_of;
use rstest::rstest;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use symfony_framework_bundle::test::SharedClient;
use symfony_http_kernel::program;
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::UserRef;
use symfony_security_http::authenticator::token::PostAuthenticationToken;

use super::app::with_test_case;
use super::oidc_bundle;
use super::scenario::{Outcome, Step, assert_recorded, private_service, request, run};
use super::steps::{session_value, with};
use super::tokens::{logout_token, mock_provider};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\OidcBackChannelLogoutTest";

/// The user is logged in to the firewall context: by the provider's
/// session `sid`, or by another authenticator.
fn log_in(client: &SharedClient, context: &str, sid: Option<&str>) {
    let roles = vec!["ROLE_USER".to_owned()];
    let user: UserRef = Arc::new(
        InMemoryUser::new(Some("john"), Some("test"), roles.clone(), true).expect("a user"),
    );
    let Some(sid) = sid else {
        client
            .with_mut(|browser| browser.login_user(user, context, PhpArray::new()))
            .expect("loginUser");
        return;
    };
    let token = PostAuthenticationToken::new(user, "oidc", roles)
        .expect("a token")
        .into_ref();
    token
        .set_attribute("oidc_sid", Value::from(sid))
        .expect("setAttribute");
    let token = php2rs_compatibility_tools::value::serialize::try_serialize(&token_value(&token))
        .expect("serialize");
    let session = client
        .with_mut(KernelBrowserMethods::get_session)
        .expect("getSession")
        .expect("a session");
    session
        .set(&format!("_security_{context}"), Value::String(token))
        .expect("set");
    session.save().expect("save");
}

/// The provider ends its session `session-42` through the back channel,
/// then the browser requests `path`: whether the endpoint answered 200,
/// its response is not stored, the login is gone, and the session is the
/// same.
fn end_provider_session(
    client: &SharedClient,
    context: &str,
    sid: Option<&str>,
    path: &str,
) -> Outcome {
    log_in(client, context, sid);
    mock_provider(client, PhpArray::new(), 200);
    if sid.is_none() {
        token_storage_of(&private_service(client, "security.token_storage"))
            .expect("a token storage")
            .set_token(None)
            .expect("setToken(null)");
    }
    // the provider's request carries no cookie of the browser
    let cookie = client.with_mut(|browser| {
        let jar = browser.get_cookie_jar();
        let cookie = jar.get("MOCKSESSID", "/", None).expect("a cookie");
        jar.clear();
        cookie
    });
    let response = request(
        client,
        "POST",
        "/oidc/backchannel-logout",
        RequestOptions {
            parameters: php_array!["logout_token" => logout_token("session-42")],
            ..RequestOptions::default()
        },
    );
    let no_store = client.with(|browser| {
        browser.get_response().expect("getResponse").with(|r| {
            r.headers()
                .get("Cache-Control", None)
                .is_some_and(|c| c.to_string_lossy().contains("no-store"))
        })
    });
    client.with_mut(|browser| browser.get_cookie_jar().set(cookie.clone()));
    let page = request(client, "GET", path, RequestOptions::default());
    if sid.is_none() {
        assert_eq!("protected", page.content());
    }
    let logged_out = session_value(client, &format!("_security_{context}")).is_null();
    let id = client
        .with(|browser| browser.get_request().expect("getRequest").clone())
        .with_mut(|r| r.get_session().expect("getSession").get_id());
    Outcome::Bools(vec![
        response.status() == 200,
        no_store,
        logged_out,
        cookie.get_value().to_string_lossy() == id,
    ])
}

/// Runs the scenario `name`.
fn scenario(
    name: &str,
    root_config: &str,
    context: &'static str,
    sid: Option<&'static str>,
    path: &'static str,
) -> Option<Outcome> {
    program::declare(oidc_bundle::program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run(
            case,
            "OidcLoginRouteLoader",
            root_config,
            vec![
                Step::DisableReboot,
                with(move |client| end_provider_session(client, context, sid, path)),
            ],
        );
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })?
    .pop()
}

#[rstest]
#[case::own_context(
    "testTheLoginOfAnEndedProviderSessionIsDeauthenticatedOnTheNextRequest own context",
    "config_oidc_backchannel.yml",
    "oidc"
)]
#[case::shared_context(
    "testTheLoginOfAnEndedProviderSessionIsDeauthenticatedOnTheNextRequest context shared with a firewall declared first",
    "config_oidc_backchannel_shared_context.yml",
    "shared"
)]
fn testTheLoginOfAnEndedProviderSessionIsDeauthenticatedOnTheNextRequest(
    #[case] name: &str,
    #[case] root_config: &str,
    #[case] context: &'static str,
) {
    let Some(outcome) = scenario(
        name,
        root_config,
        context,
        Some("session-42"),
        "/oidc/start",
    ) else {
        return;
    };
    // The application's listener ended the session.
    assert_eq!(Outcome::Bools(vec![true, true, true, false]), outcome);
}

#[test]
fn testTheLoginIsAlsoRefusedOnAnotherFirewallOfTheContext() {
    let Some(outcome) = scenario(
        "testTheLoginIsAlsoRefusedOnAnotherFirewallOfTheContext",
        "config_oidc_backchannel_shared_context.yml",
        "shared",
        Some("session-42"),
        "/admin/protected",
    ) else {
        return;
    };
    assert_eq!(Outcome::Bools(vec![true, true, true, true]), outcome);
}

#[test]
fn testTheLoginOfAnotherProviderSessionIsKept() {
    let Some(outcome) = scenario(
        "testTheLoginOfAnotherProviderSessionIsKept",
        "config_oidc_backchannel.yml",
        "oidc",
        Some("session-43"),
        "/oidc/start",
    ) else {
        return;
    };
    assert_eq!(Outcome::Bools(vec![true, true, false, true]), outcome);
}

#[test]
fn testALoginOfAnotherAuthenticatorOfTheContextIsLeftAlone() {
    let Some(outcome) = scenario(
        "testALoginOfAnotherAuthenticatorOfTheContextIsLeftAlone",
        "config_oidc_backchannel_shared_context.yml",
        "shared",
        None,
        "/admin/protected",
    ) else {
        return;
    };
    assert_eq!(Outcome::Bools(vec![true, true, false, true]), outcome);
}
