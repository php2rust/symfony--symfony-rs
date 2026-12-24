//! Port of symfony/string's `AsciiSluggerTest` (with ext-intl). The
//! emoji tests (`testSlugEmoji`, `testSlugEmojiWithSetLocale`,
//! `testHyphenatedLocaleUsesParentEmojiTransliterator`) need
//! symfony/emoji (feature `emoji`).
//!
//! Upstream: symfony/string Tests/Slugger/AsciiSluggerTest.php

use php2rs_rustfony_string::slugger::{AsciiSlugger, SluggerInterface, SymbolsMap};
use symfony_translation_contracts::LocaleAwareInterface;

fn slug(slugger: &AsciiSlugger, string: &str, separator: &str, locale: Option<&str>) -> String {
    slugger
        .slug(string, separator, locale)
        .unwrap_or_else(|e| panic!("slug {string:?}: {e}"))
        .into_string()
}

fn map(locale: &str, pairs: &[(&str, &str)]) -> SymbolsMap {
    SymbolsMap::Map(vec![(
        locale.to_owned(),
        pairs
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect(),
    )])
}

#[test]
fn testSlug() {
    // provideSlugTests(), with transliterator_transliterate()
    for (expected, string, separator, locale) in [
        ("", "", "-", None),
        ("foo", " foo ", "-", None),
        ("foo-bar", "foo bar", "-", None),
        ("foo-bar", "foo@bar", "-", None),
        ("foo-at-bar", "foo@bar", "-", Some("en")),
        ("e-a", "é$!à", "-", None),
        ("e_a", "é$!à", "_", None),
        ("a", "ä", "-", None),
        ("a", "ä", "-", Some("fr")),
        ("ae", "ä", "-", Some("de")),
        // Ensure we get the parent locale
        ("ae", "ä", "-", Some("de_fr")),
        ("ae", "ä", "-", Some("de-FR")),
        ("g", "ғ", "-", None),
        ("gh", "ғ", "-", Some("uz")),
        // Ensure we get the parent locale
        ("gh", "ғ", "-", Some("uz_fr")),
    ] {
        let slugger = AsciiSlugger::default();

        assert_eq!(
            expected,
            slug(&slugger, string, separator, locale),
            "{string} {locale:?}"
        );
    }
}

#[test]
fn testSluggingParentLocaleDoesNotDependOnPreviousCalls() {
    let slugger = AsciiSlugger::default();

    assert_eq!("g", slug(&slugger, "ғ", "-", Some("uz_Latn_UZ")));
    assert_eq!("gh", slug(&slugger, "ғ", "-", Some("uz_Latn")));
    assert_eq!("g", slug(&slugger, "ғ", "-", Some("uz_Latn_UZ")));
    assert_eq!("gh", slug(&slugger, "ғ", "-", Some("uz_Latn")));
}

#[test]
fn testHyphenatedLocaleUsesParentTransliterator() {
    let slugger = AsciiSlugger::default();

    assert_eq!(
        slug(&slugger, "ғ", "-", Some("uz_fr")),
        slug(&slugger, "ғ", "-", Some("uz-FR"))
    );
}

#[test]
fn testParentSymbolsMapPreservesHyphens() {
    let slugger = AsciiSlugger::new(None, Some(map("en-US", &[("@", "custom")])));

    assert_eq!(
        "foo-custom-bar",
        slug(&slugger, "foo@bar", "-", Some("en-US_POSIX"))
    );
}

#[test]
fn testHyphenatedParentSymbolsMap() {
    let slugger = AsciiSlugger::new(None, Some(map("en-US", &[("@", "custom")])));

    assert_eq!(
        "foo-custom-bar",
        slug(&slugger, "foo@bar", "-", Some("en-US-POSIX"))
    );
}

#[test]
fn testHyphenatedLocaleUsesScriptTransliterator() {
    let slugger = AsciiSlugger::default();
    let expected = slug(&slugger, "љђ", "-", Some("sr_Cyrl"));

    assert_eq!(expected, slug(&slugger, "љђ", "-", Some("sr-Cyrl")));
    assert_eq!(expected, slug(&slugger, "љђ", "-", Some("sr-Cyrl-RS")));
}

#[test]
fn testHyphenatedArabicLocaleUsesParentSymbolsMap() {
    let slugger = AsciiSlugger::new(None, Some(map("ar", &[("@", "at")])));

    assert_eq!("foo-at-bar", slug(&slugger, "foo@bar", "-", Some("ar-TN")));
}

#[test]
fn testGetLocaleDefaultsToEmptyString() {
    let mut slugger = AsciiSlugger::default();

    assert_eq!("", slugger.get_locale());

    slugger.set_locale("en");
    assert_eq!("en", slugger.get_locale());
}

#[cfg(feature = "emoji")]
#[test]
fn testHyphenatedLocaleUsesParentEmojiTransliterator() {
    let slugger = AsciiSlugger::default().with_emoji(true).unwrap();

    assert_eq!(
        slug(&slugger, "😺", "-", Some("zh_Hant_HK")),
        slug(&slugger, "😺", "-", Some("zh-Hant-HK"))
    );
}

/// `provideSlugEmojiTests()`.
#[cfg(feature = "emoji")]
#[rstest::rstest]
#[case::fr(
    "un-chat-qui-sourit-chat-noir-et-un-tete-de-lion-vont-au-parc-national",
    "un 😺, 🐈‍⬛, et un 🦁 vont au 🏞️",
    Some("fr"),
    php2rs_rustfony_string::slugger::Emoji::SameLocale
)]
#[case::en(
    "a-grinning-cat-black-cat-and-a-lion-go-to-national-park-smiling-face-with-heart-eyes-party-popper-yellow-heart",
    "a 😺, 🐈‍⬛, and a 🦁 go to 🏞️... 😍 🎉 💛",
    Some("en"),
    php2rs_rustfony_string::slugger::Emoji::SameLocale
)]
#[case::no_locale(
    "a-and-a-go-to",
    "a 😺, 🐈‍⬛, and a 🦁 go to 🏞️... 😍 🎉 💛",
    None,
    php2rs_rustfony_string::slugger::Emoji::SameLocale
)]
#[case::slack(
    "a-smiley-cat-black-cat-and-a-lion-face-go-to-national-park-heart-eyes-tada-yellow-heart",
    "a 😺, 🐈‍⬛, and a 🦁 go to 🏞️... 😍 🎉 💛",
    None,
    "slack".into()
)]
#[case::github(
    "a-smiley-cat-black-cat-and-a-lion-go-to-national-park-heart-eyes-tada-yellow-heart",
    "a 😺, 🐈‍⬛, and a 🦁 go to 🏞️... 😍 🎉 💛",
    None,
    "github".into()
)]
#[case::en_github(
    "a-smiley-cat-black-cat-and-a-lion-go-to-national-park-heart-eyes-tada-yellow-heart",
    "a 😺, 🐈‍⬛, and a 🦁 go to 🏞️... 😍 🎉 💛",
    Some("en"),
    "github".into()
)]
#[case::parent_locale(
    "un-chat-qui-sourit-chat-noir-et-un-tete-de-lion-vont-au-parc-national",
    "un 😺, 🐈‍⬛, et un 🦁 vont au 🏞️",
    Some("fr_XX"), // Fallback on parent locale
    php2rs_rustfony_string::slugger::Emoji::SameLocale
)]
#[case::undefined_locale(
    "un-et-un-vont-au",
    "un 😺, 🐈‍⬛, et un 🦁 vont au 🏞️",
    Some("undefined_locale"), // Behaves the same as if emoji support is disabled
    php2rs_rustfony_string::slugger::Emoji::SameLocale
)]
fn testSlugEmoji(
    #[case] expected: &str,
    #[case] string: &str,
    #[case] locale: Option<&str>,
    #[case] emoji: php2rs_rustfony_string::slugger::Emoji,
) {
    let slugger = AsciiSlugger::default();
    let slugger = slugger.with_emoji(emoji).unwrap();

    assert_eq!(expected, slug(&slugger, string, "-", locale));
}

/// `setlocale(LC_ALL, 'C.UTF-8')` changes nothing the slugger reads: the
/// slug has no locale.
#[cfg(feature = "emoji")]
#[test]
fn testSlugEmojiWithSetLocale() {
    let slugger = AsciiSlugger::default();
    let slugger = slugger.with_emoji(true).unwrap();

    assert_eq!(
        "a-and-a-go-to",
        slug(
            &slugger,
            "a 😺, 🐈‍⬛, and a 🦁 go to 🏞️... 😍 🎉 💛",
            "-",
            None
        )
    );
}
