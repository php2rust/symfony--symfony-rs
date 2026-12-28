//! Port of Symfony\Component\HttpKernel\Tests\Attribute\CacheTest.php.
//!
//! The `$target` argument is given to `Cache::with_target()`, as a list of
//! strings: the cases of `provideInvalidTargets()` with an integer and with
//! `null` do not compile in Rust.
//!
//! Upstream: symfony/http-kernel Tests/Attribute/CacheTest.php

use php2rs_rustfony_http_kernel::cache_attribute::{CLASS, Cache};
use rstest::rstest;

/// The message of the `\InvalidArgumentException` for `$target`.
fn error(cache: Cache, target: &[&str]) -> String {
    let e = cache.with_target(target).unwrap_err();
    assert_eq!("InvalidArgumentException", e.class);
    e.message.to_string()
}

#[test]
fn testNoTargetByDefault() {
    let cache = Cache {
        expires: Some("tomorrow".to_owned()),
        smaxage: Some(3600.into()),
        vary: vec!["Accept-Encoding".to_owned()],
        last_modified: Some("post.getUpdatedAt()".into()),
        etag: Some("post.getId()".into()),
        max_stale: Some(60.into()),
        ..Cache::default()
    };

    assert_eq!(Vec::<String>::new(), cache.target);
}

#[test]
fn testTargetIsNormalizedToAList() {
    let cache = Cache {
        maxage: Some(3600.into()),
        public: Some(true),
        must_revalidate: true,
        stale_while_revalidate: Some(60.into()),
        stale_if_error: Some(60.into()),
        no_store: Some(false),
        r#if: "true".into(),
        ..Cache::default()
    }
    .with_target(&["CDN"])
    .unwrap();

    assert_eq!(vec!["CDN"], cache.target);
}

#[test]
fn testDuplicateTargetsAreRemovedCaseInsensitively() {
    let cache = Cache::default()
        .with_target(&["CDN", "Fastly", "cdn", "Fastly"])
        .unwrap();

    assert_eq!(vec!["CDN", "Fastly"], cache.target);
}

#[rstest]
#[case(&[""])]
#[case(&["CDN", ""])]
fn testTargetRejectsEmptyOrNonStringTargets(#[case] target: &[&str]) {
    let cache = Cache {
        maxage: Some(3600.into()),
        ..Cache::default()
    };

    assert_eq!(
        format!(
            "The \"$target\" argument of \"{CLASS}\" must be a non-empty string or a list of non-empty strings."
        ),
        error(cache, target)
    );
}

#[rstest]
#[case("expires", Cache { expires: Some("tomorrow".to_owned()), ..Cache::default() })]
#[case("smaxage", Cache { smaxage: Some(3600.into()), ..Cache::default() })]
#[case("vary", Cache { vary: vec!["Accept-Encoding".to_owned()], ..Cache::default() })]
#[case("lastModified", Cache { last_modified: Some("post.getUpdatedAt()".into()), ..Cache::default() })]
#[case("etag", Cache { etag: Some("post.getId()".into()), ..Cache::default() })]
#[case("maxStale", Cache { max_stale: Some(60.into()), ..Cache::default() })]
fn testTargetRejectsArgumentsThatAreNotCacheDirectivesOfTheTarget(
    #[case] argument: &str,
    #[case] cache: Cache,
    #[values(&["CDN"], &["CDN", "Fastly"])] target: &[&str],
) {
    assert_eq!(
        format!(
            "The \"${argument}\" argument of \"{CLASS}\" cannot be used with \"$target\". Only \"$maxage\", \"$public\", \"$mustRevalidate\", \"$staleWhileRevalidate\", \"$staleIfError\" and \"$noStore\" apply to a targeted cache."
        ),
        error(cache, target)
    );
}
