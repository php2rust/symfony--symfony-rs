//! Port of Symfony\Component\HttpKernel\Tests\HttpCache\ResponseCacheStrategyTest.php
//! (`time-sensitive`: the clock is mocked, as `ClockMock` does).
//!
//! `new \DateTimeImmutable('-2 hour')` is the current time less 7200
//! seconds.
//!
//! Upstream: symfony/http-kernel Tests/HttpCache/ResponseCacheStrategyTest.php

use php2rs_compatibility_tools::value::clock::{self, MockClock};
use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_rustfony_http_kernel::http_cache::{
    ResponseCacheStrategy, ResponseCacheStrategyInterface,
};
use rstest::rstest;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::response::Response;

/// `@group time-sensitive`: the clock stands still.
fn mocked() -> MockClock {
    clock::mock(1_700_000_000)
}

fn new_response() -> Response {
    Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty()).unwrap()
}

fn at(seconds: i64) -> DateTimeImmutable {
    DateTimeImmutable::from_timestamp(clock::time() + seconds, 0, TimeZone::Offset(0))
}

fn directive(response: &Response, key: &str) -> Value {
    response.headers().get_cache_control_directive(key)
}

fn string(s: &str) -> Value {
    Value::string(s)
}

#[rstest]
fn testMinimumSharedMaxAgeWins() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut response1 = new_response();
    response1.set_shared_max_age(60).unwrap();
    cache_strategy.add(&response1).unwrap();

    let mut response2 = new_response();
    response2.set_shared_max_age(3600).unwrap();
    cache_strategy.add(&response2).unwrap();

    let mut response = new_response();
    response.set_shared_max_age(86400).unwrap();
    cache_strategy.update(&mut response).unwrap();

    assert!(string("60").identical(&directive(&response, "s-maxage")));
}

#[rstest]
fn testSharedMaxAgeNotSetIfNotSetInAnyEmbeddedRequest() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut response1 = new_response();
    response1.set_shared_max_age(60).unwrap();
    cache_strategy.add(&response1).unwrap();

    let response2 = new_response();
    cache_strategy.add(&response2).unwrap();

    let mut response = new_response();
    response.set_shared_max_age(86400).unwrap();
    cache_strategy.update(&mut response).unwrap();

    assert!(!response.headers().has_cache_control_directive("s-maxage"));
}

#[rstest]
fn testSharedMaxAgeNotSetIfNotSetInMainRequest() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut response1 = new_response();
    response1.set_shared_max_age(60).unwrap();
    cache_strategy.add(&response1).unwrap();

    let mut response2 = new_response();
    response2.set_shared_max_age(3600).unwrap();
    cache_strategy.add(&response2).unwrap();

    let mut response = new_response();
    cache_strategy.update(&mut response).unwrap();

    assert!(!response.headers().has_cache_control_directive("s-maxage"));
}

#[rstest]
fn testExpiresHeaderUpdatedFromMaxAge() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut response1 = new_response();
    response1.set_expires(Some(&at(3600))).unwrap();
    response1.set_public().unwrap();
    cache_strategy.add(&response1).unwrap();

    let mut response = new_response();
    response.set_max_age(0).unwrap();
    response.set_shared_max_age(86400).unwrap();
    cache_strategy.update(&mut response).unwrap();

    assert!(string("0").identical(&directive(&response, "max-age")));
    assert!(string("3600").identical(&directive(&response, "s-maxage")));

    // Expires header must be same as Date header because "max-age" is 0.
    assert_eq!(
        response.headers().get("Date", None),
        response.headers().get("Expires", None)
    );
}

fn http_date(seconds: i64) -> PhpString {
    PhpString::from(format!("{} GMT", at(seconds).format("D, d M Y H:i:s")))
}

#[rstest]
fn testMaxAgeUpdatedFromExpiresHeader() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut response1 = new_response();
    response1.set_expires(Some(&at(3600))).unwrap();
    response1.set_public().unwrap();
    cache_strategy.add(&response1).unwrap();

    let mut response = new_response();
    response.set_max_age(86400).unwrap();
    cache_strategy.update(&mut response).unwrap();

    assert!(string("3600").identical(&directive(&response, "max-age")));
    assert!(directive(&response, "s-maxage").identical(&Value::Null));
    assert_eq!(
        Some(http_date(3600)),
        response.headers().get("Expires", None)
    );
}

#[rstest]
fn testMaxAgeAndSharedMaxAgeUpdatedFromExpiresHeader() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut response1 = new_response();
    response1.set_expires(Some(&at(86400))).unwrap();
    response1.set_public().unwrap();
    cache_strategy.add(&response1).unwrap();

    let mut response = new_response();
    response.set_max_age(3600).unwrap();
    response.set_shared_max_age(86400).unwrap();
    cache_strategy.update(&mut response).unwrap();

    assert!(string("3600").identical(&directive(&response, "max-age")));
    assert!(string("86400").identical(&directive(&response, "s-maxage")));
    assert_eq!(
        Some(http_date(3600)),
        response.headers().get("Expires", None)
    );
}

#[rstest]
fn testMainResponseNotCacheableWhenEmbeddedResponseRequiresValidation() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut embedded_response = new_response();
    embedded_response.set_last_modified(Some(&at(0))).unwrap();
    cache_strategy.add(&embedded_response).unwrap();

    let mut main_response = new_response();
    main_response.set_shared_max_age(3600).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(
        main_response
            .headers()
            .has_cache_control_directive("no-cache")
    );
    assert!(
        main_response
            .headers()
            .has_cache_control_directive("must-revalidate")
    );
    assert!(!main_response.is_fresh().unwrap());
}

#[rstest]
fn testValidationOnMainResponseIsNotPossibleWhenItContainsEmbeddedResponses() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    // This main response uses the "validation" model
    let mut main_response = new_response();
    main_response.set_last_modified(Some(&at(0))).unwrap();
    main_response.set_etag(Some(b"foo"), false).unwrap();

    // Embedded response uses "expiry" model
    let embedded_response = new_response();
    main_response.set_shared_max_age(3600).unwrap();
    cache_strategy.add(&embedded_response).unwrap();

    cache_strategy.update(&mut main_response).unwrap();

    assert!(!main_response.is_validateable());
    assert!(!main_response.headers().has("Last-Modified"));
    assert!(!main_response.headers().has("ETag"));
    assert!(
        main_response
            .headers()
            .has_cache_control_directive("no-cache")
    );
    assert!(
        main_response
            .headers()
            .has_cache_control_directive("must-revalidate")
    );
}

#[rstest]
fn testMainResponseWithValidationIsUnchangedWhenThereIsNoEmbeddedResponse() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_last_modified(Some(&at(0))).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(main_response.is_validateable());
}

#[rstest]
fn testMainResponseWithExpirationIsUnchangedWhenThereIsNoEmbeddedResponse() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_shared_max_age(3600).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(main_response.is_fresh().unwrap());
}

#[rstest]
fn testLastModifiedIsMergedWithEmbeddedResponse() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_last_modified(Some(&at(-7200))).unwrap();

    let embedded_date = at(-3600);
    let mut embedded_response = new_response();
    embedded_response
        .set_last_modified(Some(&embedded_date))
        .unwrap();

    cache_strategy.add(&embedded_response).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(main_response.headers().has("Last-Modified"));
    assert_eq!(
        embedded_date.timestamp(),
        main_response
            .get_last_modified()
            .unwrap()
            .unwrap()
            .timestamp()
    );
}

#[rstest]
fn testLastModifiedIsRemovedWhenEmbeddedResponseHasNoLastModified() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_last_modified(Some(&at(-7200))).unwrap();

    let embedded_response = new_response();

    cache_strategy.add(&embedded_response).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(!main_response.headers().has("Last-Modified"));
}

#[rstest]
fn testLastModifiedIsNotAddedWhenMainResponseHasNoLastModified() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();

    let mut embedded_response = new_response();
    embedded_response
        .set_last_modified(Some(&at(-7200)))
        .unwrap();

    cache_strategy.add(&embedded_response).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(!main_response.headers().has("Last-Modified"));
}

#[rstest]
fn testMainResponseIsNotCacheableWhenEmbeddedResponseIsNotCacheable() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_shared_max_age(3600).unwrap(); // Public, cacheable

    // This response has no validation or expiration information.
    // That makes it uncacheable, it is always stale.
    // (It does *not* make this private, though.)
    let embedded_response = new_response();
    assert!(!embedded_response.is_fresh().unwrap()); // not fresh, as no lifetime is provided

    cache_strategy.add(&embedded_response).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(
        main_response
            .headers()
            .has_cache_control_directive("no-cache")
    );
    assert!(
        main_response
            .headers()
            .has_cache_control_directive("must-revalidate")
    );
    assert!(!main_response.is_fresh().unwrap());
}

fn get(response: &Response, name: &str) -> Option<String> {
    response
        .headers()
        .get(name, None)
        .map(|value| value.to_string_lossy().into_owned())
}

#[rstest]
#[case(301)]
#[case(308)]
fn testPermanentRedirectWithoutCacheControlIsMergedAsHeuristicallyCacheable(#[case] status: i64) {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_shared_max_age(3600).unwrap();

    let redirect = RedirectResponse::new("/target", status, Vec::<(&str, &str)>::new()).unwrap();
    cache_strategy.add(&redirect).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert_eq!(
        Some("no-cache, private".to_owned()),
        get(&main_response, "Cache-Control")
    );
}

#[rstest]
fn testEmbeddingPrivateResponseMakesMainResponsePrivate() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_shared_max_age(3600).unwrap(); // public, cacheable

    // The embedded response might for example contain per-user data that remains valid for 60 seconds
    let mut embedded_response = new_response();
    embedded_response.set_private().unwrap();
    embedded_response.set_max_age(60).unwrap(); // this would implicitly set "private" as well, but let's be explicit

    cache_strategy.add(&embedded_response).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(
        main_response
            .headers()
            .has_cache_control_directive("private")
    );
    assert!(
        !main_response
            .headers()
            .has_cache_control_directive("public")
    );
}

#[rstest]
#[case(Some("private, max-age=60"), "private, s-maxage=60")]
#[case(Some("no-store"), "must-revalidate, no-cache, no-store, private")]
#[case(None, "must-revalidate, no-cache, private")]
fn testEmbeddingPrivateOrNotCacheableResponseRestrictsTargetedFields(
    #[case] embedded_cache_control: Option<&str>,
    #[case] expected_cache_control: &str,
) {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_shared_max_age(600).unwrap();
    main_response
        .cache_control("CDN")
        .unwrap()
        .set_max_age(3600)
        .unwrap();
    main_response
        .headers_mut()
        .set(b"Cloudflare-CDN-Cache-Control", "max-age=7200", true)
        .unwrap();

    let mut embedded_response = new_response();
    if let Some(embedded_cache_control) = embedded_cache_control {
        embedded_response
            .headers_mut()
            .set(b"Cache-Control", embedded_cache_control, true)
            .unwrap();
    }

    cache_strategy.add(&embedded_response).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    for name in [
        "Cache-Control",
        "CDN-Cache-Control",
        "Cloudflare-CDN-Cache-Control",
    ] {
        assert_eq!(
            Some(expected_cache_control.to_owned()),
            get(&main_response, name),
            "{name}"
        );
    }
}

#[rstest]
#[case("public, s-maxage=600")]
#[case("private, max-age=600")]
#[case("no-store")]
fn testTargetedFieldsOfMainResponseAreKeptWhenEmbeddedResponsesArePublic(
    #[case] main_cache_control: &str,
) {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response
        .headers_mut()
        .set(b"Cache-Control", main_cache_control, true)
        .unwrap();
    main_response
        .cache_control("CDN")
        .unwrap()
        .set_max_age(3600)
        .unwrap();

    let mut embedded_response = new_response();
    embedded_response.set_public().unwrap();
    embedded_response.set_shared_max_age(60).unwrap();

    cache_strategy.add(&embedded_response).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert_eq!(
        Some("max-age=3600".to_owned()),
        get(&main_response, "CDN-Cache-Control")
    );
}

#[rstest]
fn testEmbeddingPublicResponseDoesNotMakeMainResponsePublic() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_private().unwrap(); // this is the default, but let's be explicit
    main_response.set_max_age(100).unwrap();

    let mut embedded_response = new_response();
    embedded_response.set_public().unwrap();
    embedded_response.set_shared_max_age(100).unwrap();

    cache_strategy.add(&embedded_response).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(
        main_response
            .headers()
            .has_cache_control_directive("private")
    );
    assert!(
        !main_response
            .headers()
            .has_cache_control_directive("public")
    );
}

#[rstest]
fn testResponseIsExiprableWhenEmbeddedResponseCombinesExpiryAndValidation() {
    let _clock = mocked();
    // When "expiration wins over validation" (https://symfony.com/doc/current/http_cache/validation.html)
    // and both the main and embedded response provide s-maxage, then the more restricting value of both
    // should be fine, regardless of whether the embedded response can be validated later on or must be
    // completely regenerated.
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_shared_max_age(3600).unwrap();

    let mut embedded_response = new_response();
    embedded_response.set_shared_max_age(60).unwrap();
    embedded_response.set_etag(Some(b"foo"), false).unwrap();

    cache_strategy.add(&embedded_response).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(string("60").identical(&directive(&main_response, "s-maxage")));
}

#[rstest]
fn testResponseIsExpirableButNotValidateableWhenMainResponseCombinesExpirationAndValidation() {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    let mut main_response = new_response();
    main_response.set_shared_max_age(3600).unwrap();
    main_response.set_etag(Some(b"foo"), false).unwrap();
    main_response.set_last_modified(Some(&at(0))).unwrap();

    let mut embedded_response = new_response();
    embedded_response.set_shared_max_age(60).unwrap();

    cache_strategy.add(&embedded_response).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert!(string("60").identical(&directive(&main_response, "s-maxage")));
    assert!(!main_response.is_validateable());
}

/// A `$config` key of `cacheControlMergingProvider()`, in its order.
#[derive(Clone, Copy)]
enum C {
    Age(&'static str),
    Expires(i64),
    MaxAge(i64),
    SMaxage(i64),
    Private,
    Public,
    /// `addCacheControlDirective($key, true)`.
    Flag(&'static str),
}

/// An `$expects` entry.
#[derive(Clone, Copy)]
enum E {
    Expires(i64),
    Age(i64),
    Has(&'static str),
    HasNot(&'static str),
    Is(&'static str, Option<&'static str>),
}

/// `$buildResponse($config)`.
fn build_response(config: &[C]) -> Response {
    let mut response = new_response();

    for entry in config {
        match *entry {
            C::Age(value) => {
                response.headers_mut().set(b"Age", value, true).unwrap();
            }
            C::Expires(value) => {
                let date = response.get_date().unwrap().unwrap();
                let expires = DateTimeImmutable::from_timestamp(
                    date.timestamp() + value,
                    date.microsecond(),
                    date.timezone(),
                );
                response.set_expires(Some(&expires)).unwrap();
            }
            C::MaxAge(value) => {
                response.set_max_age(value).unwrap();
            }
            C::SMaxage(value) => {
                response.set_shared_max_age(value).unwrap();
            }
            C::Private => {
                response.set_private().unwrap();
            }
            C::Public => {
                response.set_public().unwrap();
            }
            C::Flag(key) => {
                response
                    .headers_mut()
                    .add_cache_control_directive(key, Value::Bool(true))
                    .unwrap();
            }
        }
    }

    response
}

#[rstest]
#[case::result_is_public_if_all_responses_are_public(
    &[E::HasNot("private"), E::Has("public")], &[C::Public], vec![vec![C::Public]])]
#[case::result_is_private_by_default(
    &[E::Has("private"), E::HasNot("public")], &[C::Public], vec![vec![]])]
#[case::combines_public_and_private_responses(
    &[E::HasNot("must-revalidate"), E::Has("private"), E::HasNot("public")], &[C::Public], vec![vec![C::Private]])]
#[case::inherits_no_cache_from_surrogates(
    &[E::Has("no-cache"), E::HasNot("public")], &[C::Public], vec![vec![C::Flag("no-cache")]])]
#[case::inherits_no_store_from_surrogate(
    &[E::Has("no-store"), E::HasNot("public")], &[C::Public], vec![vec![C::Flag("no-store")]])]
#[case::resolve_to_lowest_possible_max_age(
    &[E::HasNot("public"), E::Has("private"), E::HasNot("s-maxage"), E::Is("max-age", Some("60"))],
    &[C::Public, C::MaxAge(3600)],
    vec![vec![C::Private, C::MaxAge(60)]])]
#[case::resolves_multiple_max_age(
    &[E::HasNot("public"), E::Has("private"), E::HasNot("s-maxage"), E::Is("max-age", Some("60"))],
    &[C::Private, C::MaxAge(100)],
    vec![vec![C::Private, C::MaxAge(3600)], vec![C::Public, C::MaxAge(60), C::SMaxage(60)], vec![C::Private, C::MaxAge(60)]])]
#[case::merge_max_age_and_s_maxage(
    &[E::Has("public"), E::Is("max-age", None), E::Is("s-maxage", Some("60"))],
    &[C::Public, C::SMaxage(3600)],
    vec![vec![C::Public, C::MaxAge(60)]])]
#[case::s_maxage_may_be_set_to_0(
    &[E::Has("public"), E::Is("s-maxage", Some("0")), E::Is("max-age", None)],
    &[C::Public, C::SMaxage(0)],
    vec![vec![C::Public, C::SMaxage(60)]])]
#[case::s_maxage_may_be_set_to_0_and_works_independently_from_maxage(
    &[E::Has("public"), E::Is("s-maxage", Some("0")), E::Is("max-age", Some("30"))],
    &[C::Public, C::SMaxage(0), C::MaxAge(30)],
    vec![vec![C::Public, C::MaxAge(60)]])]
#[case::public_subresponse_without_lifetime_does_not_remove_lifetime_for_main_response(
    &[E::Has("public"), E::Is("s-maxage", Some("30")), E::Is("max-age", None)],
    &[C::Public, C::SMaxage(30)],
    vec![vec![C::Public]])]
#[case::lifetime_for_subresponse_is_kept_when_main_response_has_no_lifetime(
    &[E::Has("public"), E::Is("max-age", Some("30"))],
    &[C::Public],
    vec![vec![C::Public, C::MaxAge(30)]])]
#[case::s_maxage_on_the_subresponse_implies_public_so_the_result_is_public_as_well(
    &[E::Has("public"), E::Is("max-age", Some("10")), E::Is("s-maxage", None)],
    &[C::Public, C::MaxAge(10)],
    vec![vec![C::MaxAge(30), C::SMaxage(20)]])]
#[case::result_is_private_when_combining_private_responses(
    &[E::HasNot("no-cache"), E::HasNot("must-revalidate"), E::Has("private")],
    &[C::SMaxage(60), C::Private],
    vec![vec![C::SMaxage(60), C::Private]])]
#[case::result_can_have_s_maxage_and_max_age(
    &[E::Has("public"), E::HasNot("private"), E::Is("s-maxage", Some("60")), E::Is("max-age", Some("30"))],
    &[C::SMaxage(100), C::MaxAge(2000)],
    vec![vec![C::SMaxage(1000), C::MaxAge(30)], vec![C::SMaxage(500), C::MaxAge(500)], vec![C::SMaxage(60), C::MaxAge(1000)]])]
#[case::does_not_set_headers_without_value(
    &[E::Is("max-age", None), E::Is("s-maxage", None), E::Is("public", None)],
    &[C::Private],
    vec![vec![C::Private]])]
#[case::max_age_0_is_sent_to_the_client(
    &[E::Has("private"), E::Is("max-age", Some("0"))],
    &[C::MaxAge(0), C::Private],
    vec![vec![C::MaxAge(60), C::Private]])]
#[case::max_age_is_relative_to_age(
    &[E::Is("max-age", Some("240")), E::Age(60)],
    &[C::MaxAge(180)],
    vec![vec![C::MaxAge(600), C::Age("60")]])]
#[case::retains_lowest_age_of_all_responses(
    &[E::Is("max-age", Some("160")), E::Age(60)],
    &[C::MaxAge(600), C::Age("60")],
    vec![vec![C::MaxAge(120), C::Age("20")]])]
#[case::max_age_can_be_less_than_age_essentially_expiring_the_response(
    &[E::Age(120), E::Is("max-age", Some("90"))],
    &[C::MaxAge(90), C::Age("120")],
    vec![vec![C::MaxAge(120), C::Age("60")]])]
#[case::max_age_is_0_regardless_of_age(
    &[E::Is("max-age", Some("0"))],
    &[C::MaxAge(60)],
    vec![vec![C::MaxAge(0), C::Age("60")]])]
#[case::max_age_is_not_negative(
    &[E::Is("max-age", Some("0"))],
    &[C::MaxAge(0)],
    vec![vec![C::MaxAge(0), C::Age("60")]])]
#[case::calculates_lowest_expires_header(
    &[E::Expires(60)],
    &[C::Expires(60)],
    vec![vec![C::Expires(120)]])]
#[case::calculates_expires_header_relative_to_age(
    &[E::Expires(210), E::Age(120)],
    &[C::Expires(90)],
    vec![vec![C::Expires(600), C::Age("120")]])]
fn testCacheControlMerging(
    #[case] expects: &[E],
    #[case] main: &[C],
    #[case] surrogates: Vec<Vec<C>>,
) {
    let _clock = mocked();
    let mut cache_strategy = ResponseCacheStrategy::new();

    for config in &surrogates {
        cache_strategy.add(&build_response(config)).unwrap();
    }

    let mut response = build_response(main);
    cache_strategy.update(&mut response).unwrap();

    for expect in expects {
        match *expect {
            E::Expires(value) => assert_eq!(
                value,
                response.get_expires().unwrap().unwrap().timestamp()
                    - response.get_date().unwrap().unwrap().timestamp()
            ),
            E::Age(value) => assert_eq!(value, response.get_age().unwrap()),
            E::Has(key) => assert!(
                response.headers().has_cache_control_directive(key),
                "Cache-Control header must have \"{key}\" flag"
            ),
            E::HasNot(key) => assert!(
                !response.headers().has_cache_control_directive(key),
                "Cache-Control header must NOT have \"{key}\" flag"
            ),
            E::Is(key, value) => {
                let expected = value.map_or(Value::Null, string);
                assert!(
                    expected.identical(&directive(&response, key)),
                    "Cache-Control flag \"{key}\" should be \"{value:?}\""
                );
            }
        }
    }
}

/// `new Response()` with `s-maxage=60` and `setVary($vary)`.
fn shared_varying(vary: &[&str]) -> Response {
    let mut response = new_response();
    response.set_shared_max_age(60).unwrap();
    response.set_vary(vary.to_vec(), true).unwrap();
    response
}

fn vary(response: &Response) -> Vec<String> {
    response
        .get_vary()
        .iter()
        .map(|v| v.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn testVaryOfEmbeddedResponsesIsAddedToMainResponse() {
    let mut cache_strategy = ResponseCacheStrategy::default();
    cache_strategy.add(&shared_varying(&["Cookie"])).unwrap();
    cache_strategy
        .add(&shared_varying(&["accept-language", "X-Foo"]))
        .unwrap();

    let mut main_response = shared_varying(&["Accept-Language"]);
    cache_strategy.update(&mut main_response).unwrap();

    assert_eq!(
        ["Accept-Language", "Cookie", "X-Foo"],
        *vary(&main_response)
    );
}

#[test]
fn testVaryOfMainResponseIsUnchangedWhenEmbeddedResponsesAddNone() {
    let mut cache_strategy = ResponseCacheStrategy::default();
    cache_strategy.add(&shared_varying(&["accept"])).unwrap();

    let mut embedded_response = new_response();
    embedded_response.set_shared_max_age(60).unwrap();
    cache_strategy.add(&embedded_response).unwrap();

    let mut main_response = new_response();
    main_response.set_shared_max_age(60).unwrap();
    main_response
        .headers_mut()
        .set(b"Vary", "Accept User-Agent", true)
        .unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert_eq!(
        Some(PhpString::from("Accept User-Agent")),
        main_response.headers().get("Vary", None)
    );
}

#[test]
fn testVaryWildcardOfEmbeddedResponseIsAddedToMainResponse() {
    let mut cache_strategy = ResponseCacheStrategy::default();
    cache_strategy.add(&shared_varying(&["*"])).unwrap();

    let mut main_response = shared_varying(&["Accept-Language"]);
    cache_strategy.update(&mut main_response).unwrap();

    assert_eq!(["*"], *vary(&main_response));
}

#[test]
fn testVaryOfNotCacheableEmbeddedResponseIsAddedToMainResponse() {
    let mut cache_strategy = ResponseCacheStrategy::default();

    let mut embedded_response = new_response();
    embedded_response
        .headers_mut()
        .set(b"Cache-Control", "no-cache", true)
        .unwrap();
    embedded_response.set_vary(vec!["Cookie"], true).unwrap();
    cache_strategy.add(&embedded_response).unwrap();

    let mut main_response = new_response();
    main_response.set_shared_max_age(60).unwrap();
    cache_strategy.update(&mut main_response).unwrap();

    assert_eq!(["Cookie"], *vary(&main_response));
}
