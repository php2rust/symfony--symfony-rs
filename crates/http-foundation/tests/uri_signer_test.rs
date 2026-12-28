//! UriSignerTest.php at symfony/http-foundation 934f61e2. Names, data and
//! assertions are PHPUnit's. `sleep(10)` is a mocked clock moved forward
//! (php-value's `clock::sleep`). The test of `arg_separator.output` has
//! no ini setting to change: the query is always joined with `&`, as
//! upstream passes it.
//!
//! Upstream: symfony/http-foundation Tests/UriSignerTest.php

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::needless_pass_by_value,
    reason = "test helpers; sign() takes the expiration as upstream's calls give it"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::vars::{MAX_INPUT_VARS, parse_str};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, clock};
use php2rs_rustfony_http_foundation::exception::{Class, Error};
use php2rs_rustfony_http_foundation::request::{Parameters, Request};
use php2rs_rustfony_http_foundation::uri_signer::{
    CLASS, DefaultExpiration, Expiration, Secrets, UriOrRequest, UriSigner,
};
use rstest::rstest;
use symfony_clock::MockClock;
use symfony_clock::php::{DateTimeImmutable, DateTimeZone};

fn signer() -> UriSigner {
    UriSigner::new("foobar", None, None, None).unwrap()
}

fn sign(signer: &UriSigner, uri: &str, expiration: Option<Expiration>) -> String {
    let uri = signer
        .sign(uri.as_bytes(), expiration.as_ref(), None)
        .unwrap();
    String::from_utf8(uri.as_bytes().to_vec()).unwrap()
}

fn check(signer: &UriSigner, uri: &str) -> bool {
    signer.check(uri.as_bytes(), None).unwrap()
}

fn date(text: &str) -> Expiration {
    Expiration::Date(DateTimeImmutable::new(text, None).unwrap())
}

fn utc(text: &str) -> Expiration {
    Expiration::Date(DateTimeImmutable::new(text, Some(&DateTimeZone::utc())).unwrap())
}

fn seconds(s: i64) -> Expiration {
    Expiration::Interval(DateInterval {
        s,
        ..DateInterval::default()
    })
}

#[test]
fn testSign() {
    let signer = signer();

    let one = || Some(Expiration::Timestamp(1));
    assert!(sign(&signer, "http://example.com/foo", one()).contains("?_expiration="));
    assert!(sign(&signer, "http://example.com/foo", one()).contains("&_hash="));
    assert!(sign(&signer, "http://example.com/foo?foo=bar", one()).contains("?_expiration="));
    assert!(sign(&signer, "http://example.com/foo?foo=bar", one()).contains("&_hash="));
    assert!(sign(&signer, "http://example.com/foo?foo=bar", one()).contains("&foo="));
}

#[test]
fn testSignWithoutExpiration() {
    let signer = signer();

    assert!(sign(&signer, "http://example.com/foo", None).contains("?_hash="));
    assert!(sign(&signer, "http://example.com/foo?foo=bar", None).contains("?_hash="));
    assert!(sign(&signer, "http://example.com/foo?foo=bar", None).contains("&foo="));
}

#[test]
fn testCheckWithExpirationAtTheUnixEpoch() {
    let signer = signer();

    // "0" is a real expiration date, not the absence of one
    let uri = sign(
        &signer,
        "http://example.com/foo",
        Some(Expiration::Timestamp(0)),
    );
    assert!(!check(&signer, &uri));
    let uri = sign(&signer, "http://example.com/foo", Some(date("@0")));
    assert!(!check(&signer, &uri));
}

#[test]
fn testCheck() {
    let signer = signer();

    assert!(!check(&signer, "http://example.com/foo"));
    assert!(!check(&signer, "http://example.com/foo?_hash=foo"));
    assert!(!check(&signer, "http://example.com/foo?foo=bar&_hash=foo"));
    assert!(!check(
        &signer,
        "http://example.com/foo?foo=bar&_hash=foo&bar=foo"
    ));

    assert!(!check(
        &signer,
        "http://example.com/foo?_expiration=4070908800"
    ));
    assert!(!check(
        &signer,
        "http://example.com/foo?_expiration=4070908800?_hash=foo"
    ));
    assert!(!check(
        &signer,
        "http://example.com/foo?_expiration=4070908800&foo=bar&_hash=foo"
    ));
    assert!(!check(
        &signer,
        "http://example.com/foo?_expiration=4070908800&foo=bar&_hash=foo&bar=foo"
    ));

    for uri in [
        "http://example.com/foo",
        "http://example.com/foo?foo=bar",
        "http://example.com/foo?foo=bar&0=integer",
    ] {
        assert!(
            check(
                &signer,
                &sign(&signer, uri, Some(date("2099-01-01 00:00:00")))
            ),
            "{uri}"
        );
    }

    assert_eq!(
        sign(
            &signer,
            "http://example.com/foo?foo=bar&bar=foo",
            Some(Expiration::Timestamp(1))
        ),
        sign(
            &signer,
            "http://example.com/foo?bar=foo&foo=bar",
            Some(Expiration::Timestamp(1))
        )
    );
}

#[test]
fn testCheckWithoutExpiration() {
    let signer = signer();

    for uri in [
        "http://example.com/foo",
        "http://example.com/foo?foo=bar",
        "http://example.com/foo?foo=bar&0=integer",
    ] {
        assert!(check(&signer, &sign(&signer, uri, None)), "{uri}");
    }

    assert_eq!(
        sign(&signer, "http://example.com/foo?foo=bar&bar=foo", None),
        sign(&signer, "http://example.com/foo?bar=foo&foo=bar", None)
    );
}

#[test]
fn testCheckDoesNotWarnAboutKeysNestedBeyondMaxInputNestingLevel() {
    let signer = signer();
    // max_input_nesting_level is 64
    let uri = format!("http://example.com/foo?a{}=1&x=2", "[b]".repeat(65));

    assert!(!check(&signer, &uri));
}

#[test]
fn testCheckWithNonStringHash() {
    let signer = signer();

    assert!(!check(&signer, "http://example.com/foo?_hash[]=y"));
    assert!(!check(&signer, "http://example.com/foo?_hash[k]=y"));
    assert!(!check(&signer, "http://example.com/foo?foo=bar&_hash[]="));
}

#[test]
fn testCheckRequestWithNonStringHash() {
    let signer = signer();

    for uri in [
        "http://example.com/foo?_path=x&_hash[]=y",
        "http://example.com/foo?_hash[k]=y",
    ] {
        assert!(
            !signer
                .check_request(&Request::create(uri).unwrap(), None)
                .unwrap(),
            "{uri}"
        );
    }
}

#[test]
fn testCheckWithDifferentArgSeparator() {
    let signer = signer();

    assert_eq!(
        sign(
            &signer,
            "http://example.com/foo?foo=bar&baz=bay",
            Some(utc("2038-01-01 00:00:00"))
        ),
        "http://example.com/foo?_expiration=2145916800&_hash=xLhnPMzV3KqqHaaUffBUJvtRDAZ4_Z9Y8Sw-gmS-82Q&baz=bay&foo=bar"
    );
    assert!(check(
        &signer,
        &sign(
            &signer,
            "http://example.com/foo?foo=bar&baz=bay",
            Some(date("2099-01-01 00:00:00"))
        )
    ));
}

#[test]
fn testCheckWithDifferentArgSeparatorWithoutExpiration() {
    let signer = signer();

    assert_eq!(
        sign(&signer, "http://example.com/foo?foo=bar&baz=bay", None),
        "http://example.com/foo?_hash=rIOcC_F3DoEGo_vnESjSp7uU9zA9S_-OLhxgMexoPUM&baz=bay&foo=bar"
    );
    assert!(check(
        &signer,
        &sign(&signer, "http://example.com/foo?foo=bar&baz=bay", None)
    ));
}

#[test]
fn testCheckWithRequest() {
    let signer = signer();

    for uri in [
        "http://example.com/foo",
        "http://example.com/foo?foo=bar",
        "http://example.com/foo?foo=bar&0=integer",
    ] {
        let signed_uri = sign(&signer, uri, Some(date("2099-01-01 00:00:00")));
        assert!(
            signer
                .check_request(&Request::create(&signed_uri).unwrap(), None)
                .unwrap(),
            "{signed_uri}"
        );
    }
}

#[test]
fn testCheckWithRequestWithoutExpiration() {
    let signer = signer();

    for uri in [
        "http://example.com/foo",
        "http://example.com/foo?foo=bar",
        "http://example.com/foo?foo=bar&0=integer",
    ] {
        let signed_uri = sign(&signer, uri, None);
        assert!(
            signer
                .check_request(&Request::create(&signed_uri).unwrap(), None)
                .unwrap(),
            "{signed_uri}"
        );
    }
}

#[test]
fn testCheckWithDifferentParameter() {
    let signer = UriSigner::new("foobar", Some("qux"), Some("abc"), None).unwrap();

    assert_eq!(
        sign(
            &signer,
            "http://example.com/foo?foo=bar&baz=bay",
            Some(utc("2038-01-01 00:00:00"))
        ),
        "http://example.com/foo?abc=2145916800&baz=bay&foo=bar&qux=kE4rK2MzeiwrYAKy-_GKvKA6bnzqCbACBdpC3yGnPVU"
    );
    assert!(check(
        &signer,
        &sign(
            &signer,
            "http://example.com/foo?foo=bar&baz=bay",
            Some(date("2099-01-01 00:00:00"))
        )
    ));
}

#[test]
fn testCheckWithDifferentParameterWithoutExpiration() {
    let signer = UriSigner::new("foobar", Some("qux"), Some("abc"), None).unwrap();

    assert_eq!(
        sign(&signer, "http://example.com/foo?foo=bar&baz=bay", None),
        "http://example.com/foo?baz=bay&foo=bar&qux=rIOcC_F3DoEGo_vnESjSp7uU9zA9S_-OLhxgMexoPUM"
    );
    assert!(check(
        &signer,
        &sign(&signer, "http://example.com/foo?foo=bar&baz=bay", None)
    ));
}

#[test]
fn testSignerWorksWithFragments() {
    let signer = signer();

    assert_eq!(
        sign(
            &signer,
            "http://example.com/foo?bar=foo&foo=bar#foobar",
            Some(utc("2038-01-01 00:00:00"))
        ),
        "http://example.com/foo?_expiration=2145916800&_hash=jTdrIE9MJSorNpQmkX6tmOtocxXtHDzIJawcAW4IFYo&bar=foo&foo=bar#foobar"
    );

    assert!(check(
        &signer,
        &sign(
            &signer,
            "http://example.com/foo?bar=foo&foo=bar#foobar",
            Some(date("2099-01-01 00:00:00"))
        )
    ));
}

#[test]
fn testSignerWorksWithFragmentsWithoutExpiration() {
    let signer = signer();

    assert_eq!(
        sign(
            &signer,
            "http://example.com/foo?bar=foo&foo=bar#foobar",
            None
        ),
        "http://example.com/foo?_hash=EhpAUyEobiM3QTrKxoLOtQq5IsWyWedoXDPqIjzNj5o&bar=foo&foo=bar#foobar"
    );

    assert!(check(
        &signer,
        &sign(
            &signer,
            "http://example.com/foo?bar=foo&foo=bar#foobar",
            None
        )
    ));
}

#[test]
fn testSignWithUriExpiration() {
    let signer = signer();

    assert_eq!(
        sign(
            &signer,
            "http://example.com/foo?foo=bar&bar=foo",
            Some(utc("2038-01-01 00:00:00"))
        ),
        sign(
            &signer,
            "http://example.com/foo?bar=foo&foo=bar",
            Some(Expiration::Timestamp(2_145_916_800))
        )
    );
}

/// A signer whose clock is at 2000-01-01 00:00:00 UTC.
fn signer_with_default(expiration: DefaultExpiration) -> UriSigner {
    let now = DateTimeImmutable::new("2000-01-01 00:00:00", Some(&DateTimeZone::utc())).unwrap();
    let clock = Arc::new(MockClock::new(now, None).unwrap());
    UriSigner::new("foobar", None, None, Some(clock))
        .unwrap()
        .with_default_expiration(Some(expiration))
}

#[test]
fn testSignWithDefaultExpiration() {
    let signer = signer_with_default(DefaultExpiration::Interval(DateInterval {
        h: 1,
        ..DateInterval::default()
    }));

    let uri = sign(&signer, "http://example.com/foo", None);
    assert!(uri.contains("_expiration=946688400"), "{uri}");
    assert!(check(&signer, &uri));

    let uri = sign(
        &signer,
        "http://example.com/foo",
        Some(Expiration::Timestamp(946_684_800)),
    );
    assert!(uri.contains("_expiration=946684800"), "{uri}");
}

#[test]
fn testSignWithDefaultExpirationInSeconds() {
    let signer = signer_with_default(DefaultExpiration::Seconds(3600));

    let uri = sign(&signer, "http://example.com/foo", None);
    assert!(uri.contains("_expiration=946688400"), "{uri}");
    assert!(check(&signer, &uri));
}

#[test]
fn testSignWithoutExpirationIsDeprecated() {
    let (_, deprecations) =
        symfony_deprecation_contracts::collect(|| sign(&signer(), "http://example.com/foo", None));

    let messages: Vec<_> = deprecations.into_iter().map(|d| d.message).collect();
    assert_eq!(
        messages,
        [format!(
            "Since symfony/http-foundation 8.2: Not passing an expiration to \"{CLASS}::sign()\" is deprecated and will be required in 9.0; pass one explicitly, or set a default via the \"$defaultExpiration\" argument of \"{CLASS}::__construct()\"."
        )
        .into_bytes()]
    );
}

fn assert_logic(result: Result<php2rs_compatibility_tools::value::PhpString, Error>) {
    let error = result.expect_err("a LogicException");
    assert_eq!(error.class(), Class::Logic);
    assert!(error.is_a("LogicException"));
}

#[test]
fn testSignWithoutExpirationAndWithReservedHashParameter() {
    assert_logic(signer().sign(b"http://example.com/foo?_hash=bar", None, None));
}

#[test]
fn testSignWithoutExpirationAndWithReservedParameter() {
    assert_logic(signer().sign(b"http://example.com/foo?_expiration=4070908800", None, None));
}

#[test]
fn testSignWithExpirationAndWithReservedHashParameter() {
    assert_logic(signer().sign(
        b"http://example.com/foo?_hash=bar",
        Some(&date("2099-01-01 00:00:00")),
        None,
    ));
}

#[test]
fn testSignDoesNotExposeVersion() {
    let signer = signer();
    let uri = sign_version(&signer, "v1");

    let query = uri.split_once('?').unwrap().1;
    assert!(
        parse_str(query.as_bytes())
            .get(&Key::from("_version"))
            .is_none()
    );
    assert_ne!(
        sign(&signer, "http://example.com/foo", Some(far_future())),
        uri
    );
}

#[test]
fn testSignWithExpirationAndWithReservedParameter() {
    assert_logic(signer().sign(
        b"http://example.com/foo?_expiration=4070908800",
        Some(&date("2099-01-01 00:00:00")),
        None,
    ));
}

/// The URIs that have expired, then those that expire 3 seconds from now
/// once `sleep` has moved the clock 10 seconds on.
fn check_uri_expiration(signer: &UriSigner, sleep: impl FnOnce()) {
    let uris = [
        "http://example.com/foo",
        "http://example.com/foo?foo=bar",
        "http://example.com/foo?foo=bar&0=integer",
    ];
    for uri in uris {
        assert!(!check(
            signer,
            &sign(signer, uri, Some(date("2000-01-01 00:00:00")))
        ));
        // 2000-01-01
        assert!(!check(
            signer,
            &sign(signer, uri, Some(Expiration::Timestamp(1_577_836_800)))
        ));
    }

    let relative: Vec<String> = uris
        .iter()
        .map(|uri| sign(signer, uri, Some(seconds(3))))
        .collect();
    sleep();

    for uri in relative {
        assert!(!check(signer, &uri), "{uri}");
    }
}

#[test]
fn testCheckWithUriExpiration() {
    let _clock = clock::mock(clock::time());
    check_uri_expiration(&signer(), || clock::sleep(10));
}

#[test]
fn testCheckWithUriExpirationWithClock() {
    let clock = Arc::new(MockClock::new("now", None).unwrap());
    let signer = UriSigner::new("foobar", None, None, Some(clock.clone())).unwrap();
    check_uri_expiration(&signer, || clock.sleep(10).unwrap());
}

/// `sign('http://example.com/foo', new \DateTimeImmutable('2099-01-01
/// 00:00:00'), $version)`.
fn sign_version(signer: &UriSigner, version: &str) -> String {
    let uri = signer
        .sign(
            b"http://example.com/foo",
            Some(&far_future()),
            Some(version.as_bytes()),
        )
        .unwrap();
    String::from_utf8(uri.as_bytes().to_vec()).unwrap()
}

fn check_version(signer: &UriSigner, uri: &str, version: &str) -> bool {
    signer
        .check(uri.as_bytes(), Some(version.as_bytes()))
        .unwrap()
}

fn check_request_version(signer: &UriSigner, uri: &str, version: Option<&str>) -> bool {
    signer
        .check_request(&Request::create(uri).unwrap(), version.map(str::as_bytes))
        .unwrap()
}

#[test]
fn testCheckWithUriVersion() {
    let signer = signer();

    assert!(check_version(
        &signer,
        &sign_version(&signer, "valid"),
        "valid"
    ));
    assert!(!check_version(
        &signer,
        &sign_version(&signer, "valid"),
        "invalid"
    ));
    assert!(!check(&signer, &sign_version(&signer, "missing-on-check")));
}

#[test]
fn testCheckRequestWithUriVersion() {
    let signer = signer();

    let uri = sign_version(&signer, "valid");
    assert!(check_request_version(&signer, &uri, Some("valid")));
    assert!(!check_request_version(&signer, &uri, Some("invalid")));
    let uri = sign_version(&signer, "missing-on-check");
    assert!(!check_request_version(&signer, &uri, None));
}

#[test]
fn testUnversionedUriFailsWhenVersionExpected() {
    let signer = signer();
    let uri = sign(&signer, "http://example.com/foo", Some(far_future()));

    assert!(check(&signer, &uri));
    assert!(!check_version(&signer, &uri, "any"));
    assert!(!check_request_version(&signer, &uri, Some("any")));
}

#[test]
fn testNonUrlSafeBase64() {
    let signer = signer();
    assert!(check(
        &signer,
        "http://example.com/foo?_hash=rIOcC%2FF3DoEGo%2FvnESjSp7uU9zA9S%2F%2BOLhxgMexoPUM%3D&baz=bay&foo=bar"
    ));
}

fn verify_error(signer: &UriSigner, uri: &str) -> Error {
    signer
        .verify(UriOrRequest::Uri(uri.as_bytes()), None)
        .expect_err("a SignedUriException")
}

#[test]
fn testVerifyUnSignedUri() {
    let error = verify_error(&signer(), "http://example.com/foo");
    assert_eq!(error.class(), Class::UnsignedUri);
    assert_eq!(error.message().as_bytes(), b"The URI is not signed.");
}

#[test]
fn testVerifyUnverifiedUri() {
    let error = verify_error(&signer(), "http://example.com/foo?_hash=invalid");
    assert_eq!(error.class(), Class::UnverifiedSignedUri);
    assert_eq!(error.message().as_bytes(), b"The URI signature is invalid.");
}

#[test]
fn testVerifyExpiredUri() {
    let signer = signer();
    let uri = sign(
        &signer,
        "http://example.com/foo",
        Some(Expiration::Timestamp(123_456)),
    );

    let error = verify_error(&signer, &uri);
    assert_eq!(error.class(), Class::ExpiredSignedUri);
    assert!(error.is_a("Symfony\\Component\\HttpFoundation\\Exception\\SignedUriException"));
    assert_eq!(error.message().as_bytes(), b"The URI has expired.");
}

#[test]
fn testVerifyWithMatchingVersion() {
    let signer = signer();
    let uri = sign_version(&signer, "valid");

    signer
        .verify(UriOrRequest::Uri(uri.as_bytes()), Some(b"valid"))
        .unwrap();
}

#[test]
fn testVerifyWithVersionMismatch() {
    let signer = signer();
    let uri = sign_version(&signer, "valid");

    let error = signer
        .verify(UriOrRequest::Uri(uri.as_bytes()), Some(b"invalid"))
        .unwrap_err();
    assert_eq!(error.class(), Class::UnverifiedSignedUri);
}

fn signer_with(secrets: &[&str]) -> UriSigner {
    UriSigner::new(secrets, None, None, None).unwrap()
}

#[test]
fn testSignWithTheFirstOfSeveralSecrets() {
    let sign = |signer| sign(&signer, "http://example.com/foo", Some(far_future()));

    assert_eq!(
        sign(signer_with(&["new-secret"])),
        sign(signer_with(&["new-secret", "old-secret"]))
    );
}

#[test]
fn testCheckWithAnyOfSeveralSecrets() {
    let signer = signer_with(&["new-secret", "old-secret"]);
    let uri = sign_version(&signer_with(&["old-secret"]), "v1");

    assert!(check_version(&signer, &uri, "v1"));
    assert!(check_request_version(&signer, &uri, Some("v1")));
    assert!(!check_version(&signer, &uri, "v2"));
    let uri = sign(
        &signer_with(&["other-secret"]),
        "http://example.com/foo",
        Some(far_future()),
    );
    assert!(!check(&signer, &uri));
}

#[test]
fn testVerifyExpiredUriSignedWithAPreviousSecret() {
    let uri = sign(
        &signer_with(&["old-secret"]),
        "http://example.com/foo",
        Some(Expiration::Timestamp(123_456)),
    );

    let error = verify_error(&signer_with(&["new-secret", "old-secret"]), &uri);
    assert_eq!(error.class(), Class::ExpiredSignedUri);
}

/// `provideEmptySecrets()`.
#[rstest]
#[case::empty_string("".into())]
#[case::empty_list(Vec::<Vec<u8>>::new().into())]
#[case::empty_string_in_a_list(["secret", ""].as_slice().into())]
fn testConstructorRejectsEmptySecrets(#[case] secret: Secrets) {
    let error = UriSigner::new(secret, None, None, None).unwrap_err();

    assert!(error.is_a("InvalidArgumentException"));
    assert_eq!(
        error.message().as_bytes(),
        b"A non-empty secret is required."
    );
}

#[test]
fn testSignPreservesNetworkPath() {
    let signer = signer();
    let signed_uri = sign(&signer, "//example.com/foo?foo=bar", Some(far_future()));

    assert!(signed_uri.starts_with("//example.com/foo?"), "{signed_uri}");
    assert!(check(&signer, &signed_uri));
}

fn far_future() -> Expiration {
    date("2099-01-01 00:00:00")
}

/// `provideUrisWithZeroComponents()`: what is before and after the added
/// parameters.
#[rstest]
#[case::user("http://0@example.com/", "http://0@example.com/?", "")]
#[case::user_and_pass("http://0:0@example.com/", "http://0:0@example.com/?", "")]
#[case::pass("http://:0@example.com/", "http://:0@example.com/?", "")]
#[case::host("http://0/", "http://0/?", "")]
#[case::port("http://example.com:0/", "http://example.com:0/?", "")]
#[case::path("http://example.com/0", "http://example.com/0?", "")]
#[case::query("http://example.com/?0", "http://example.com/?0=&", "")]
#[case::fragment("http://example.com/#0", "http://example.com/?", "#0")]
fn testSignKeepsZeroComponents(#[case] uri: &str, #[case] before: &str, #[case] after: &str) {
    let signer = signer();
    let signed_uri = sign(&signer, uri, Some(far_future()));

    let added = signed_uri
        .strip_prefix(before)
        .and_then(|rest| rest.strip_suffix(after))
        .unwrap_or_else(|| panic!("{signed_uri}"));
    let (expiration, hash) = added
        .strip_prefix("_expiration=")
        .and_then(|rest| rest.split_once("&_hash="))
        .unwrap_or_else(|| panic!("{signed_uri}"));
    assert!(expiration.parse::<i64>().is_ok(), "{signed_uri}");
    assert!(!hash.is_empty() && !hash.contains('#'), "{signed_uri}");
    assert!(check(&signer, &signed_uri));
}

/// `provideControlCharacters()`.
#[rstest]
fn testCheckRejectsAControlCharacterInAParameterName(
    #[values("\x01", "\x09", "\x1f", "\x7f")] byte: &str,
) {
    let signer = signer();
    let signed_uri = sign(
        &signer,
        "http://example.com/foo?user_id=1",
        Some(far_future()),
    );
    let query = signed_uri.split_once('?').unwrap().1;

    let query_string = format!(
        "user_id=2&{}",
        query.replace("user_id=1", &format!("user{byte}id=1"))
    );
    let mut server = PhpArray::new();
    server.insert("HTTP_HOST", Value::string("example.com"));
    server.insert("SERVER_PORT", Value::Int(80));
    server.insert("REQUEST_URI", Value::string(format!("/foo?{query_string}")));
    server.insert("QUERY_STRING", Value::string(query_string.as_str()));
    let request = Request::new(Parameters {
        query: parse_str(query_string.as_bytes()),
        server,
        ..Parameters::default()
    })
    .unwrap();

    assert_eq!(
        Value::string("2"),
        request.query().get("user_id", Value::Null).unwrap()
    );
    assert!(!check(
        &signer,
        &format!("http://example.com/foo?{query_string}")
    ));
    assert!(!signer.check_request(&request, None).unwrap());
}

#[test]
fn testCheckRejectsAControlCharacterInThePath() {
    let signer = signer();
    let signed_uri = sign(&signer, "http://example.com/files/a_b", Some(far_future()));

    assert!(check(&signer, &signed_uri));
    assert!(!check(&signer, &signed_uri.replace("a_b", "a\x01b")));
}

#[test]
fn testCheckRejectsAParameterNameAlias() {
    let signer = signer();
    let signed_uri = sign(
        &signer,
        "http://example.com/unsubscribe?user_id=1",
        Some(far_future()),
    );

    for alias in [
        "user.id=2",
        "user%20id=2",
        "user+id=2",
        "user%5Bid=2",
        "user%2Eid=2",
    ] {
        assert!(!check(&signer, &format!("{signed_uri}&{alias}")), "{alias}");
    }

    let alias_of_the_hash = signed_uri.replace("_hash=", ".hash=x&_hash=");
    assert!(!check(&signer, &alias_of_the_hash));
    assert!(check(&signer, &signed_uri));
}

/// `provideUnsignedPairs()`: PHP ignores the first ones, and lets the
/// signed pair replace the others.
#[rstest]
#[case::value_without_name("=x")]
#[case::name_that_starts_with_a_bracket("[x]=1")]
#[case::space("+")]
#[case::encoded_space("%20")]
#[case::name_after_a_nul_byte("%00x=1")]
#[case::duplicated_key("foo=baz")]
#[case::duplicated_hash("_hash=x")]
#[case::duplicated_expiration("_expiration=1")]
#[case::duplicated_key_of_an_array("ids=2")]
fn testCheckRejectsAPairThatIsNotSigned(#[case] pair: &str) {
    let signer = signer();
    let signed_uri = sign(
        &signer,
        "http://example.com/foo?foo=bar&ids[]=1",
        Some(far_future()),
    );

    let uri = signed_uri.replace('?', &format!("?{pair}&"));
    assert!(!check(&signer, &uri));
    assert!(
        !signer
            .check_request(&Request::create(&uri).unwrap(), None)
            .unwrap()
    );
}

/// `provideIgnoredPairs()`.
#[rstest]
#[case::value_without_name("=x")]
#[case::name_that_starts_with_a_bracket("[x]=1")]
fn testCheckRejectsPairsPastMaxInputVars(#[case] pair: &str) {
    let signer = signer();
    let signed_uri = sign(
        &signer,
        "http://example.com/foo?foo=bar",
        Some(far_future()),
    );

    // PHP stops reading after max_input_vars pairs, the ones it ignores included
    let ignored = format!("&{pair}").repeat(MAX_INPUT_VARS);

    assert!(!check(&signer, &format!("{signed_uri}{ignored}&admin=1")));
}

#[test]
fn testCheckRequestRejectsPairsPastMaxInputVarsWhenTheRequestIsCreatedFromAUri() {
    let signer = signer();
    let signed_uri = sign(
        &signer,
        "http://example.com/_fragment?_path=_controller%3Dfoo",
        Some(far_future()),
    );

    // Request::create() decodes HTML entities before it parses the query: "&lt;" extends the last
    // value that PHP reads, while it starts one more pair in the query string that is checked
    let ignored = "=&".repeat(MAX_INPUT_VARS - 1 - signed_uri.matches('&').count());
    let uri = signed_uri.replace('?', &format!("?{ignored}"));
    let request = Request::create(format!("{uri}&lt;%26_controller%3Dbar")).unwrap();

    assert_eq!(
        Value::string("_controller=foo<&_controller=bar"),
        request.query().get("_path", Value::Null).unwrap()
    );
    assert!(!signer.check_request(&request, None).unwrap());
}

/// `provideUrisToSign()`.
#[rstest]
#[case::no_query("http://example.com/foo")]
#[case::array_parameters("http://example.com/foo?a[z]=1&a[b]=2&ids[]=3&ids[]=1&f[a][b][]=c")]
#[case::empty_values("http://example.com/foo?foo=&bar&baz[]=")]
#[case::duplicated_keys("http://example.com/foo?foo=1&foo=2&bar[k]=1&bar=2")]
#[case::pairs_that_php_ignores("http://example.com/foo?=x&[x]=1&+&%00x=1&foo=bar&&")]
#[case::names_that_php_rewrites("http://example.com/foo?foo.bar=1&foo+baz=2&a[b=3")]
#[case::encoded_names_and_values("http://example.com/foo?a%26b=c%3Dd&e=f%20g+h&%C3%A9=%E2%9C%93")]
fn testCheckAcceptsWhatSignReturns(#[case] uri: &str) {
    let signer = signer();
    let signed_uri = sign(&signer, uri, Some(far_future()));

    assert!(check(&signer, &signed_uri));
    assert!(
        signer
            .check_request(&Request::create(&signed_uri).unwrap(), None)
            .unwrap()
    );
}

#[test]
fn testCheckAcceptsAFragmentThatHoldsPairs() {
    let signer = signer();
    let uri = "http://example.com/foo?foo=bar#baz=1&baz=2&=x";

    assert!(check(&signer, &sign(&signer, uri, Some(far_future()))));
}
