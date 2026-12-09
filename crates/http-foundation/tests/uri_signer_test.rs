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

use php_value::clock;
use php_value::date_interval::DateInterval;
use symfony_clock::MockClock;
use symfony_clock::php::{DateTimeImmutable, DateTimeZone};
use symfony_http_foundation::exception::{Class, Error};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::uri_signer::{Expiration, UriOrRequest, UriSigner};

fn signer() -> UriSigner {
    UriSigner::new("foobar", None, None, None).unwrap()
}

fn sign(signer: &UriSigner, uri: &str, expiration: Option<Expiration>) -> String {
    let uri = signer.sign(uri.as_bytes(), expiration.as_ref()).unwrap();
    String::from_utf8(uri.as_bytes().to_vec()).unwrap()
}

fn check(signer: &UriSigner, uri: &str) -> bool {
    signer.check(uri.as_bytes()).unwrap()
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

    assert!(sign(&signer, "http://example.com/foo", None).contains("?_hash="));
    assert!(sign(&signer, "http://example.com/foo?foo=bar", None).contains("?_hash="));
    assert!(sign(&signer, "http://example.com/foo?foo=bar", None).contains("&foo="));

    let one = || Some(Expiration::Timestamp(1));
    assert!(sign(&signer, "http://example.com/foo", one()).contains("?_expiration="));
    assert!(sign(&signer, "http://example.com/foo", one()).contains("&_hash="));
    assert!(sign(&signer, "http://example.com/foo?foo=bar", one()).contains("?_expiration="));
    assert!(sign(&signer, "http://example.com/foo?foo=bar", one()).contains("&_hash="));
    assert!(sign(&signer, "http://example.com/foo?foo=bar", one()).contains("&foo="));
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
        assert!(check(&signer, &sign(&signer, uri, None)), "{uri}");
        assert!(
            check(
                &signer,
                &sign(&signer, uri, Some(date("2099-01-01 00:00:00")))
            ),
            "{uri}"
        );
    }

    assert_eq!(
        sign(&signer, "http://example.com/foo?foo=bar&bar=foo", None),
        sign(&signer, "http://example.com/foo?bar=foo&foo=bar", None)
    );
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
                .check_request(&Request::create(uri).unwrap())
                .unwrap(),
            "{uri}"
        );
    }
}

#[test]
fn testCheckWithDifferentArgSeparator() {
    let signer = signer();

    assert_eq!(
        sign(&signer, "http://example.com/foo?foo=bar&baz=bay", None),
        "http://example.com/foo?_hash=rIOcC_F3DoEGo_vnESjSp7uU9zA9S_-OLhxgMexoPUM&baz=bay&foo=bar"
    );
    assert!(check(
        &signer,
        &sign(&signer, "http://example.com/foo?foo=bar&baz=bay", None)
    ));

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
fn testCheckWithRequest() {
    let signer = signer();

    for uri in [
        "http://example.com/foo",
        "http://example.com/foo?foo=bar",
        "http://example.com/foo?foo=bar&0=integer",
    ] {
        for expiration in [None, Some(date("2099-01-01 00:00:00"))] {
            let signed_uri = sign(&signer, uri, expiration);
            assert!(
                signer
                    .check_request(&Request::create(&signed_uri).unwrap())
                    .unwrap(),
                "{signed_uri}"
            );
        }
    }
}

#[test]
fn testCheckWithDifferentParameter() {
    let signer = UriSigner::new("foobar", Some("qux"), Some("abc"), None).unwrap();

    assert_eq!(
        sign(&signer, "http://example.com/foo?foo=bar&baz=bay", None),
        "http://example.com/foo?baz=bay&foo=bar&qux=rIOcC_F3DoEGo_vnESjSp7uU9zA9S_-OLhxgMexoPUM"
    );
    assert!(check(
        &signer,
        &sign(&signer, "http://example.com/foo?foo=bar&baz=bay", None)
    ));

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
fn testSignerWorksWithFragments() {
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

fn assert_logic(result: Result<php_value::PhpString, Error>) {
    let error = result.expect_err("a LogicException");
    assert_eq!(error.class(), Class::Logic);
    assert!(error.is_a("LogicException"));
}

#[test]
fn testSignWithoutExpirationAndWithReservedHashParameter() {
    assert_logic(signer().sign(b"http://example.com/foo?_hash=bar", None));
}

#[test]
fn testSignWithoutExpirationAndWithReservedParameter() {
    assert_logic(signer().sign(b"http://example.com/foo?_expiration=4070908800", None));
}

#[test]
fn testSignWithExpirationAndWithReservedHashParameter() {
    assert_logic(signer().sign(
        b"http://example.com/foo?_hash=bar",
        Some(&date("2099-01-01 00:00:00")),
    ));
}

#[test]
fn testSignWithExpirationAndWithReservedParameter() {
    assert_logic(signer().sign(
        b"http://example.com/foo?_expiration=4070908800",
        Some(&date("2099-01-01 00:00:00")),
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
        .verify(UriOrRequest::Uri(uri.as_bytes()))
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
