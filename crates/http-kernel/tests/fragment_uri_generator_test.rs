//! FragmentUriGeneratorTest.php at symfony/http-kernel v8.2.3, on
//! `FragmentUriGenerator`. Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/http-kernel Tests/Fragment/FragmentUriGeneratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{Handle, PhpArray};
use php2rs_rustfony_http_kernel::controller_reference::ControllerReference;
use php2rs_rustfony_http_kernel::fragment::{FragmentUriGenerator, FragmentUriGeneratorInterface};
use regex::Regex;
use rstest::rstest;
use symfony_clock::php::DateTimeImmutable;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_clock::{Clock, Seconds};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::uri_signer::{Expiration, UriSigner, add_interval};

/// `new UriSigner('foo', '_hash', '_expiration', new Clock())`.
fn signer() -> UriSigner {
    UriSigner::new(
        "foo",
        Some("_hash"),
        Some("_expiration"),
        Some(Arc::new(Clock::new(None, None))),
    )
    .unwrap()
}

fn generator() -> FragmentUriGenerator {
    FragmentUriGenerator::new("/_fragment", Some(signer()), None)
}

fn interval(spec: &str) -> DateInterval {
    DateInterval::new(spec.as_bytes()).unwrap().unwrap()
}

fn generate(generator: &FragmentUriGenerator, absolute: bool) -> String {
    generator
        .generate(
            &mut ControllerReference::new("main_controller", PhpArray::new(), PhpArray::new()),
            Some(&Handle::new(Request::create("/").unwrap())),
            absolute,
            true,
            true,
        )
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn get_expiration(uri: &str) -> i64 {
    Regex::new(r"[?&]_expiration=(-?\d+)")
        .unwrap()
        .captures(uri)
        .unwrap()[1]
        .parse()
        .unwrap()
}

#[test]
fn testSignedUriDoesNotChangeEverySecond() {
    let _clock = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time("2026-01-01 00:00:00 UTC").unwrap();
    let generator = generator();

    let uri = generate(&generator, false);
    clock.sleep(Seconds::Int(1)).unwrap();

    assert_eq!(uri, generate(&generator, false));
}

#[rstest]
#[case("2026-01-01 00:00:00 UTC", "PT1H")]
#[case("2026-01-01 00:00:01 UTC", "PT1H")]
#[case("2026-01-01 00:59:59 UTC", "PT1H")]
#[case("2019-12-30 00:00:00 UTC", "P5Y")]
#[case("2027-12-18 00:00:00 UTC", "P1Y")]
#[case("2026-07-16 00:00:00 UTC", "P2M")]
fn testExpirationIsNotShorterThanTheInterval(#[case] now: &str, #[case] spec: &str) {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time(now).unwrap();
    let generator = generator().with_expiration(Expiration::Interval(interval(spec)));

    let expiration = get_expiration(&generate(&generator, false));
    let add = |date: &str| {
        add_interval(
            &DateTimeImmutable::new(date, None).unwrap(),
            &interval(spec),
        )
        .unwrap()
        .get_timestamp()
    };
    let minimum = add(now);

    assert!(expiration >= minimum);
    assert!(expiration < minimum + add("@0"));
}

#[test]
fn testSignedUriChangesOncePerInterval() {
    let _clock = ClockSensitiveTrait::before_test();
    let generator = generator().with_expiration(Expiration::Interval(interval("PT1H")));

    ClockSensitiveTrait::mock_time("2026-01-01 00:00:01 UTC").unwrap();
    let first = generate(&generator, false);
    ClockSensitiveTrait::mock_time("2026-01-01 01:00:00 UTC").unwrap();
    assert_eq!(first, generate(&generator, false));
    ClockSensitiveTrait::mock_time("2026-01-01 01:00:01 UTC").unwrap();
    assert_ne!(first, generate(&generator, false));
}

#[test]
fn testSignedUriIsValidForASignerOnTheGlobalClock() {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time("+1 day").unwrap();
    let generator = generator().with_expiration(Expiration::Interval(interval("PT1H")));

    assert!(
        signer()
            .check(generate(&generator, true).as_bytes(), None)
            .unwrap()
    );
}

#[test]
fn testAbsoluteExpirationIsKept() {
    let _clock = ClockSensitiveTrait::before_test();
    let generator = generator().with_expiration(Expiration::Timestamp(1_767_225_700));

    assert_eq!(1_767_225_700, get_expiration(&generate(&generator, false)));
}

#[test]
fn testEmptyIntervalIsKept() {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time("2026-01-01 00:00:00 UTC").unwrap();
    let generator = generator().with_expiration(Expiration::Interval(interval("PT0S")));

    assert_eq!(1_767_225_600, get_expiration(&generate(&generator, false)));
}

#[rstest]
#[case::p200000000000y(200_000_000_000, "6311390401767225600")]
#[case::p292277024596y(292_277_024_596, "-9223372036063580416")]
fn testIntervalTooLongToBeRoundedIsKept(#[case] years: i64, #[case] timestamp: &str) {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time("2026-01-01 00:00:00 UTC").unwrap();
    let expiration = Expiration::Interval(DateInterval {
        y: years,
        ..DateInterval::default()
    });
    let generator = generator().with_expiration(expiration.clone());

    let expected = signer()
        .sign(
            b"http://localhost/_fragment?_path=_format%3Dhtml%26_locale%3Den%26_controller%3Dmain_controller",
            Some(&expiration),
            None,
        )
        .unwrap();
    let expected = expected.to_string_lossy();
    assert_eq!(expected, generate(&generator, true));
    // the timestamp that PHP gives
    assert!(
        expected.contains(&format!("?_expiration={timestamp}&")),
        "{expected}"
    );
}
