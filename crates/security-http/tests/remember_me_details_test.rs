//! Port of `Tests/RememberMe/RememberMeDetailsTest.php`. PHP's subclasses
//! become types built `From<RememberMeDetails>` (`new static`).
//!
//! Upstream: symfony/security-http Tests/RememberMe/RememberMeDetailsTest.php

use php2rs_compatibility_tools::value::base64;
use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, date_default_timezone_get};
use php2rs_rustfony_security_http::remember_me::RememberMeDetails;
use symfony_security_core::Error;
use symfony_security_core::authentication::remember_me::PersistentToken;

/// `class RememberMeDetailsChild extends RememberMeDetails` (with a
/// constructor of the parent's signature).
#[derive(Debug)]
struct RememberMeDetailsChild(RememberMeDetails);

impl From<RememberMeDetails> for RememberMeDetailsChild {
    fn from(details: RememberMeDetails) -> Self {
        Self(details)
    }
}

/// `class RememberMeDetailsChildWithoutConstructor extends
/// RememberMeDetails`.
#[derive(Debug)]
struct RememberMeDetailsChildWithoutConstructor(RememberMeDetails);

impl From<RememberMeDetails> for RememberMeDetailsChildWithoutConstructor {
    fn from(details: RememberMeDetails) -> Self {
        Self(details)
    }
}

/// The expected details of every test.
fn assert_details(remember_me_details: &RememberMeDetails) {
    assert_eq!("wouter", remember_me_details.get_user_identifier());
    assert_eq!(360, remember_me_details.get_expires());
    assert_eq!("series1:token_value", remember_me_details.get_value());
}

/// `getRememberMeCookieValue()`.
fn remember_me_cookie_value() -> String {
    base64::encode(
        RememberMeDetails::new("wouter", 360, "series1:token_value")
            .to_string()
            .as_bytes(),
    )
}

/// `getLegacyRememberMeCookieValue()`.
fn legacy_remember_me_cookie_value() -> String {
    let class = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser".replace('\\', ".");
    base64::encode(
        format!(
            "{class}{}",
            RememberMeDetails::new("wouter", 360, "series1:token_value")
        )
        .as_bytes(),
    )
}

fn persistent_token() -> PersistentToken {
    PersistentToken::new(
        "wouter",
        "series1",
        "token_value",
        &DateTimeImmutable::now(date_default_timezone_get()),
    )
    .unwrap()
}

#[test]
fn testFromRawCookie() {
    let remember_me_details =
        RememberMeDetails::from_raw_cookie(&remember_me_cookie_value()).unwrap();

    assert_details(&remember_me_details);
}

#[test]
fn testFromRawCookieChildClassWithNewConstructorSignature() {
    let remember_me_details: RememberMeDetailsChild =
        RememberMeDetails::from_raw_cookie_as(&remember_me_cookie_value()).unwrap();

    assert_details(&remember_me_details.0);
}

#[test]
fn testFromRawCookieChildClassWithoutConstructor() {
    let remember_me_details: RememberMeDetailsChildWithoutConstructor =
        RememberMeDetails::from_raw_cookie_as(&remember_me_cookie_value()).unwrap();

    assert_details(&remember_me_details.0);
}

#[test]
fn testFromLegacyRawCookie() {
    let remember_me_details =
        RememberMeDetails::from_raw_cookie(&legacy_remember_me_cookie_value()).unwrap();

    assert_details(&remember_me_details);
}

#[test]
fn testFromLegacyRawCookieChildClassWithNewConstructorSignature() {
    let remember_me_details: RememberMeDetailsChild =
        RememberMeDetails::from_raw_cookie_as(&legacy_remember_me_cookie_value()).unwrap();

    assert_details(&remember_me_details.0);
}

#[test]
fn testFromLegacyRawCookieChildClassWithoutConstructor() {
    let remember_me_details: RememberMeDetailsChildWithoutConstructor =
        RememberMeDetails::from_raw_cookie_as(&legacy_remember_me_cookie_value()).unwrap();

    assert_details(&remember_me_details.0);
}

#[test]
fn testFromPersistentToken() {
    let remember_me_details = RememberMeDetails::from_persistent_token(&persistent_token(), 360);

    assert_details(&remember_me_details);
}

#[test]
fn testFromPersistentTokenChildClassWithNewConstructorSignature() {
    let remember_me_details: RememberMeDetailsChild =
        RememberMeDetails::from_persistent_token_as(&persistent_token(), 360);

    assert_details(&remember_me_details.0);
}

#[test]
fn testFromPersistentTokenChildClassWithoutConstructor() {
    let remember_me_details: RememberMeDetailsChildWithoutConstructor =
        RememberMeDetails::from_persistent_token_as(&persistent_token(), 360);

    assert_details(&remember_me_details.0);
}

/// `RememberMeDetails::fromRawCookie("App.User:dXNlcg~~:$expires:value")`.
fn from_raw_cookie(expires: &str) -> Result<RememberMeDetails, Error> {
    RememberMeDetails::from_raw_cookie(&format!("App.User:dXNlcg~~:{expires}:value"))
}

fn assert_invalid_data(expires: &str) {
    let e = from_raw_cookie(expires).unwrap_err();
    assert!(e.is_a("AuthenticationException"), "{e:?}");
    assert_eq!("The cookie contains invalid data.", e.message);
}

#[test]
fn testFromRawCookieWithZeroExpires() {
    assert_eq!(0, from_raw_cookie("0").unwrap().get_expires());
}

#[test]
fn testFromRawCookieWithMaximumExpires() {
    let raw_cookie = base64::encode(format!("App.User:dXNlcg~~:{}:value", i64::MAX).as_bytes());
    let details = RememberMeDetails::from_raw_cookie(&raw_cookie).unwrap();

    assert_eq!(i64::MAX, details.get_expires());
}

#[test]
fn testFromRawCookieWithEmptyExpires() {
    assert_invalid_data("");
}

#[test]
fn testFromRawCookieWithNonNumericExpires() {
    assert_invalid_data("abc");
}

#[test]
fn testFromRawCookieWithFloatExpires() {
    assert_invalid_data("1.5");
}

#[test]
fn testFromRawCookieWithNegativeExpires() {
    assert_invalid_data("-1");
}

#[test]
fn testFromRawCookieWithOverflowingExpires() {
    assert_invalid_data("99999999999999999999");
}
