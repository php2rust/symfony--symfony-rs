//! TargetedCacheControlTest.php at symfony/http-foundation v8.2.3. Names and
//! assertions are PHPUnit's. The object borrows the response's headers, so
//! a test that reads them between two calls makes the object again.
//!
//! Upstream: symfony/http-foundation Tests/TargetedCacheControlTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_http_foundation::response::Response;
use rstest::rstest;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `$response->headers->get($name)`.
fn header(response: &Response, name: &str) -> Option<String> {
    response
        .headers()
        .get(name, None)
        .map(|value| value.to_string_lossy().into_owned())
}

fn cdn(response: &Response) -> Option<String> {
    header(response, "CDN-Cache-Control")
}

/// `[$directive => $value]`; `None` is `true`.
fn directives(pairs: &[(&str, Option<&str>)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in pairs {
        array.insert(
            Key::from_bytes(name.as_bytes()),
            value.map_or(Value::Bool(true), Value::from),
        );
    }
    array
}

#[test]
fn testItWritesATargetedHeader() -> TestResult {
    let mut response = Response::default();
    response.cache_control("CDN")?.set_max_age(3600)?;

    assert_eq!(Some("max-age=3600"), cdn(&response).as_deref());
    Ok(())
}

#[test]
fn testItLeavesTheDefaultCacheControlAlone() -> TestResult {
    let mut response = Response::default();
    response.set_max_age(60)?;
    response.set_private()?;
    response.cache_control("CDN")?.set_max_age(3600)?;

    assert_eq!(
        Some("max-age=60, private"),
        header(&response, "Cache-Control").as_deref()
    );
    assert_eq!(Some("max-age=3600"), cdn(&response).as_deref());
    Ok(())
}

#[test]
fn testTargetsAreIndependent() -> TestResult {
    let mut response = Response::default();
    response.cache_control("CDN")?.set_max_age(3600)?;
    response.cache_control("Varnish")?.set_max_age(60)?;

    assert_eq!(Some("max-age=3600"), cdn(&response).as_deref());
    assert_eq!(
        Some("max-age=60"),
        header(&response, "Varnish-Cache-Control").as_deref()
    );
    Ok(())
}

#[test]
fn testPublicAndPrivateReplaceEachOther() -> TestResult {
    let mut response = Response::default();

    response.cache_control("CDN")?.set_public()?;
    assert_eq!(Some("public"), cdn(&response).as_deref());

    response.cache_control("CDN")?.set_private()?;
    assert_eq!(Some("private"), cdn(&response).as_deref());

    response.cache_control("CDN")?.set_public()?;
    assert_eq!(Some("public"), cdn(&response).as_deref());
    Ok(())
}

#[test]
fn testImmutableAndNoStoreCanBeUnset() -> TestResult {
    let mut response = Response::default();
    response
        .cache_control("CDN")?
        .set_immutable(true)?
        .set_no_store(true)?;
    assert_eq!(Some("immutable, no-store"), cdn(&response).as_deref());

    response
        .cache_control("CDN")?
        .set_immutable(false)?
        .set_no_store(false)?;
    assert!(!response.headers().has("CDN-Cache-Control"));
    Ok(())
}

#[test]
fn testTheHeaderIsRemovedWhenTheLastDirectiveGoes() -> TestResult {
    let mut response = Response::default();
    response
        .cache_control("CDN")?
        .set_max_age(10)?
        .remove("max-age")?;

    assert!(!response.headers().has("CDN-Cache-Control"));
    Ok(())
}

#[test]
fn testArbitraryDirectives() -> TestResult {
    let mut response = Response::default();
    response
        .cache_control("CDN")?
        .set("stale-while-revalidate", "30")?
        .set("proprietary", true)?;

    assert_eq!(
        Some("proprietary, stale-while-revalidate=30"),
        cdn(&response).as_deref()
    );
    let cache_control = response.cache_control("CDN")?;
    assert!(cache_control.has("proprietary")?);
    assert_eq!(
        Value::from("30"),
        cache_control.get("stale-while-revalidate")?
    );
    assert_eq!(Value::Null, cache_control.get("max-age")?);
    assert_eq!(
        directives(&[
            ("proprietary", None),
            ("stale-while-revalidate", Some("30"))
        ]),
        cache_control.all()?
    );
    Ok(())
}

#[test]
fn testDirectiveNamesAreCaseInsensitive() -> TestResult {
    let mut response = Response::default();
    response.cache_control("CDN")?.set("Max-Age", "60")?;

    assert_eq!(Some("max-age=60"), cdn(&response).as_deref());
    let mut cache_control = response.cache_control("CDN")?;
    assert!(cache_control.has("MAX-AGE")?);
    assert_eq!(Value::from("60"), cache_control.get("Max-Age")?);

    cache_control.remove("MAX-Age")?;
    assert!(!response.headers().has("CDN-Cache-Control"));
    Ok(())
}

#[test]
fn testSettingADirectiveToFalseRemovesIt() -> TestResult {
    let mut response = Response::default();
    let mut cache_control = response.cache_control("CDN")?;
    cache_control.set_max_age(60)?.set("no-store", true)?;

    cache_control.set("no-store", false)?;
    assert!(!cache_control.has("no-store")?);
    assert_eq!(Some("max-age=60"), cdn(&response).as_deref());
    Ok(())
}

#[test]
fn testItReadsAHeaderSetByHand() -> TestResult {
    let mut response = Response::default();
    response
        .headers_mut()
        .set(b"CDN-Cache-Control", "max-age=120, public", true)?;

    let mut cache_control = response.cache_control("CDN")?;
    assert_eq!(Value::from("120"), cache_control.get("max-age")?);
    assert!(cache_control.has("public")?);

    cache_control.set_max_age(240)?;
    assert_eq!(Some("max-age=240, public"), cdn(&response).as_deref());
    Ok(())
}

#[test]
fn testItReadsAHeaderSetAsSeveralFieldLines() -> TestResult {
    let mut response = Response::default();
    let headers = response.headers_mut();
    headers.set(b"CDN-Cache-Control", "max-age=120", true)?;
    headers.set(b"CDN-Cache-Control", "public", false)?;

    let mut cache_control = response.cache_control("CDN")?;
    assert_eq!(
        directives(&[("max-age", Some("120")), ("public", None)]),
        cache_control.all()?
    );

    cache_control.set_immutable(true)?;
    assert_eq!(
        Some("immutable, max-age=120, public"),
        cdn(&response).as_deref()
    );
    Ok(())
}

#[test]
fn testTheTargetIsCaseInsensitiveForTheCache() -> TestResult {
    let mut response = Response::default();
    response.cache_control("cdn")?.set_max_age(60)?;

    // HTTP header names are case insensitive, so the header bag finds it either way
    assert_eq!(Some("max-age=60"), cdn(&response).as_deref());
    Ok(())
}

/// `provideInvalidTargets()`.
#[rstest]
#[case::empty("")]
#[case::space("my cdn")]
#[case::colon("CDN:")]
#[case::slash("CDN/1")]
#[case::trailing_newline("CDN\n")]
fn testItRejectsAnInvalidTarget(#[case] target: &str) -> TestResult {
    let mut response = Response::default();

    let error = response
        .cache_control(target)
        .err()
        .ok_or("expected an InvalidArgumentException")?;
    assert!(error.is_a("InvalidArgumentException"));
    let message: &PhpString = error.message();
    assert!(message.to_string_lossy().contains("is not a valid token"));
    Ok(())
}
