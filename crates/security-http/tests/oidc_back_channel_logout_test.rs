//! `Tests\Oidc\OidcBackChannelLogoutTest`.
//!
//! Upstream: symfony/security-http Tests/Oidc/OidcBackChannelLogoutTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::authenticator::oidc::OidcSignatureVerifier;
use php2rs_rustfony_security_http::authenticator::oidc::oidc_signature_verifier::OidcSignatureVerifierOptions;
use php2rs_rustfony_security_http::oidc::oidc_logout_token::EVENT;
use php2rs_rustfony_security_http::oidc::{
    OidcBackChannelLogout, OidcEndedSessions, OidcLogoutToken,
};
use psr_log::{ContextValue, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_security_core::Error;

use crate::common::RecordingLogger;
use crate::oidc_support::{
    client, ec_jwk, es256, json, jwks_response, merge, mock_clock, provider_discovery,
    published_jwk, shared, sign,
};

const ISSUER: &str = "https://provider.example.com";
const CLIENT_ID: &str = "client-id";
const NOW: i64 = 1_758_350_000;

fn create_ended_sessions() -> Arc<OidcEndedSessions> {
    Arc::new(OidcEndedSessions::new(
        ArrayAdapter::default(),
        "main",
        86400,
    ))
}

fn create_back_channel_logout(
    ended_sessions: &Arc<OidcEndedSessions>,
    logger: Option<Arc<dyn LoggerInterface>>,
) -> OidcBackChannelLogout {
    let clock = mock_clock(&format!("@{}", NOW + 10)).unwrap();
    let discovery =
        provider_discovery(php_array!["issuer" => ISSUER, "jwks_uri" => format!("{ISSUER}/jwks")]);
    let jwks = jwks_response(php_array![published_jwk()]);

    OidcBackChannelLogout::new(
        Arc::new(OidcSignatureVerifier::new(
            Arc::clone(&discovery),
            Arc::new(ArrayAdapter::default()),
            shared(&client(vec![jwks], None)),
            OidcSignatureVerifierOptions {
                algorithms: vec!["ES256".to_owned()],
                clock: Some(Arc::clone(&clock)),
                ..OidcSignatureVerifierOptions::default()
            },
        )),
        OidcLogoutToken::new(clock, 0),
        discovery,
        CLIENT_ID,
        Arc::clone(ended_sessions),
        logger,
    )
}

fn build_logout_token(claims: &PhpArray) -> String {
    let defaults = php_array![
        "iss" => ISSUER,
        "sub" => "user-42",
        "aud" => CLIENT_ID,
        "iat" => NOW,
        "exp" => NOW + 3600,
        "jti" => "a9c6f0e0-0d3e-4f0e-9a1e-2f5f3a0b7c11",
        "events" => php_array![EVENT => StdClass::object(PhpArray::new())],
        "sid" => "session-42",
    ];

    sign(
        &json(&merge(&defaults, claims)),
        php_array!["alg" => "ES256", "kid" => "signing-key", "typ" => "logout+jwt"],
        &ec_jwk(),
        es256(),
    )
}

/// The logout is refused, and no session ended.
fn assert_refused(logout_token: &str) -> Error {
    let ended_sessions = create_ended_sessions();
    let e = create_back_channel_logout(&ended_sessions, None)
        .logout(logout_token)
        .unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert!(!ended_sessions.has("session-42").unwrap());
    e
}

#[rstest]
fn testLogoutRecordsTheEndOfTheSessionTheProviderNames() {
    let ended_sessions = create_ended_sessions();

    create_back_channel_logout(&ended_sessions, None)
        .logout(&build_logout_token(&PhpArray::new()))
        .unwrap();

    assert!(ended_sessions.has("session-42").unwrap());
}

#[rstest]
fn testLogoutRecordsTheSessionAndNotTheUserItNamesToo() {
    let ended_sessions = create_ended_sessions();

    create_back_channel_logout(&ended_sessions, None)
        .logout(&build_logout_token(&php_array!["sid" => "another-session"]))
        .unwrap();

    assert!(ended_sessions.has("another-session").unwrap());
    assert!(!ended_sessions.has("user-42").unwrap());
    assert!(!ended_sessions.has("session-42").unwrap());
}

#[rstest]
fn testLogoutTakesTheSameTokenTwice() {
    let ended_sessions = create_ended_sessions();
    let logout = create_back_channel_logout(&ended_sessions, None);
    let token = build_logout_token(&PhpArray::new());

    logout.logout(&token).unwrap();
    logout.logout(&token).unwrap();

    assert!(ended_sessions.has("session-42").unwrap());
}

#[rstest]
fn testLogoutRejectsATokenTheProviderDidNotSign() {
    let token = build_logout_token(&PhpArray::new());
    let (unsigned, _) = token.rsplit_once('.').unwrap();

    let e = assert_refused(&format!("{unsigned}."));

    assert_eq!("The logout token could not be verified.", e.message);
    let previous = e.previous.expect("a previous exception").to_string();
    assert!(
        previous.contains("The ID token signature is invalid."),
        "{previous}"
    );
}

#[rstest]
fn testLogoutRejectsATokenWhoseClaimsDoNotHold() {
    let e = assert_refused(&build_logout_token(&php_array!["aud" => "another-client"]));

    assert!(e.message.starts_with("Invalid logout token"), "{e:?}");
}

#[rstest]
fn testLogoutLogsATokenWhoseClaimsDoNotHold() {
    let logger = Arc::new(RecordingLogger::default());

    let e = create_back_channel_logout(&create_ended_sessions(), Some(logger.clone()))
        .logout(&build_logout_token(&php_array!["sid" => Value::Null]))
        .unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert!(
        e.message
            .contains("the \"sid\" claim must be a non-empty string"),
        "{e:?}"
    );
    assert_eq!(
        vec!["The back-channel logout token was refused."],
        logger.messages(LogLevel::Warning)
    );
    let records = logger.records.lock().unwrap();
    let logged = records[0].2.iter().any(|(name, value)| {
        name == "exception"
            && matches!(value, ContextValue::Exception(e) if e.to_string().contains("sid"))
    });
    assert!(logged, "{records:?}");
}
