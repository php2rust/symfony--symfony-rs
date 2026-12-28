//! Port of `Tests/Authenticator/Passport/Badge/UserBadgeTest.php`.
//!
//! Of `provideUserIdentifierNormalizationData()`, "Username with prefix"
//! is not ported: it needs `AsciiSlugger::slug()` and
//! `UnicodeString::ascii()`, which need ICU transliterators the string
//! crate does not have. The two intl data sets ("Greek to ASCII",
//! "Katakana to ASCII") are skipped, as upstream skips them without the
//! intl extension.
//!
//! Upstream: symfony/security-http Tests/Authenticator/Passport/Badge/UserBadgeTest.php

use std::sync::Arc;

use php2rs_rustfony_security_http::authenticator::passport::badge::UserBadge;
use php2rs_rustfony_security_http::authenticator::passport::badge::user_badge::{
    IdentifierNormalizer, UserLoader,
};
use rstest::rstest;
use symfony_string::{AbstractString, u};

/// `Normalizer::NFKC`.
const NFKC: i64 = 32;

/// `static fn () => null` as the loader.
fn null_loader() -> UserLoader {
    Arc::new(|_, _| Ok(None))
}

#[test]
fn testUserNotFound() {
    let badge = UserBadge::new("dummy", Some(null_loader()), None, None).unwrap();

    let error = badge.get_user().expect_err("a UserNotFoundException");

    assert!(error.is_a("UserNotFoundException"), "{error:?}");
}

#[test]
fn testEmptyUserIdentifier() {
    let error =
        UserBadge::new("", Some(null_loader()), None, None).expect_err("a BadCredentialsException");

    assert!(error.is_a("BadCredentialsException"), "{error:?}");
}

/// `u($identifier)->normalize(UnicodeString::NFKC)->lower()->toString()`.
fn lower_and_nfkc() -> IdentifierNormalizer {
    Arc::new(|identifier| u(identifier).normalize(NFKC).unwrap().lower().to_string())
}

#[rstest]
#[case::simple_lower_conversion("SmiTh", "smith")]
#[case::normalize_fi_to_fi_other_unicode_characters_are_preserved(
    "рrinсeѕѕ.ﬁonа",
    "рrinсeѕѕ.fionа"
)]
#[case::greek_characters("ΝιΚόΛΑος", "νικόλαος")]
fn testUserIdentifierNormalization(
    #[case] identifier: &str,
    #[case] expected_normalized_identifier: &str,
) {
    let badge = UserBadge::new(
        identifier,
        Some(null_loader()),
        None,
        Some(lower_and_nfkc()),
    )
    .unwrap();

    assert_eq!(
        expected_normalized_identifier,
        badge.get_user_identifier().unwrap()
    );
}

#[test]
fn testUserIdentifierNormalizationEnforcesMaxLength() {
    let normalizer: IdentifierNormalizer =
        Arc::new(|_| "a".repeat(UserBadge::MAX_USERNAME_LENGTH + 1));
    let badge = UserBadge::new("valid_input", None, None, Some(normalizer)).unwrap();

    let error = badge
        .get_user_identifier()
        .expect_err("a BadCredentialsException");

    assert!(error.is_a("BadCredentialsException"), "{error:?}");
    assert_eq!("Username too long.", error.message);
}
