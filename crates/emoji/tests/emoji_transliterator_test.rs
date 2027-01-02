//! EmojiTransliteratorTest.php at symfony/emoji.
//!
//! Upstream: symfony/emoji Tests/EmojiTransliteratorTest.php

use std::path::PathBuf;

use php2rs_rustfony_emoji::{EmojiTransliterator, TransliterateError};
use rstest::rstest;

const SPECIAL_ARROW_INPUT: &str = "↔ - ↔️"; // The first arrow is particularly problematic!

#[rstest]
#[case::fr(
    "fr",
    "un 😺, 🐈‍⬛, et a 🦁 vont au 🏞️",
    "un chat qui sourit, chat noir, et a tête de lion vont au parc national"
)]
#[case::en(
    "en",
    "a 😺, 🐈‍⬛, and a 🦁 go to 🏞️... 😍 🎉 💛",
    "a grinning cat, black cat, and a lion go to national park... smiling face with heart-eyes party popper yellow heart"
)]
#[case::en_arrow("en", SPECIAL_ARROW_INPUT, "left-right arrow - left-right arrow")]
#[case::fr_arrow(
    "fr",
    SPECIAL_ARROW_INPUT,
    "flèche gauche droite - flèche gauche droite"
)]
#[case::github_arrow(
    "github",
    SPECIAL_ARROW_INPUT,
    ":left_right_arrow: - :left_right_arrow:"
)]
#[case::slack_arrow("slack", SPECIAL_ARROW_INPUT, "↔ - :left_right_arrow:")]
#[case::gitlab("gitlab", "🤼", ":wrestlers:")]
#[case::strip_fr(
    "strip",
    "un 😺, 🐈‍⬛, et a 🦁 vont au 🏞️ étoile",
    "un , , et a  vont au  étoile"
)]
#[case::strip_en(
    "strip",
    "a 😺, 🐈‍⬛, and a 🦁 go to 🏞️... 😍 🎉 💛",
    "a , , and a  go to ...   "
)]
#[case::strip_arrow("strip", SPECIAL_ARROW_INPUT, " - ")]
fn testTransliterate(#[case] locale: &str, #[case] input: &str, #[case] expected: &str) {
    let tr = EmojiTransliterator::create(&format!("emoji-{locale}"), EmojiTransliterator::FORWARD)
        .unwrap();

    assert_eq!(
        expected.as_bytes(),
        tr.transliterate(input.as_bytes(), 0, -1).unwrap()
    );
}

/// Over `provideFullyQualifiedEmoji()`.
#[rstest]
#[case("en", "I \u{2764}\u{FE0F} PHP", "I red heart PHP")]
#[case("en", "\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}", "rainbow flag")]
#[case("en", "\u{1F937}\u{200D}\u{2640}\u{FE0F}", "woman shrugging")]
#[case("en", "\u{2764}\u{FE0F}\u{2764}\u{FE0F}", "red heartred heart")]
#[case("github", "1\u{FE0F}\u{20E3}", ":one:")]
#[case("github", "\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}", ":rainbow_flag:")]
#[case("slack", "\u{2764}\u{FE0F}\u{200D}\u{1F525}", ":heart_on_fire:")]
#[case("en", "\u{A9}\u{FE0F} 1\u{FE0F}", "\u{A9}\u{FE0F} 1\u{FE0F}")]
fn testFullyQualifiedEmoji(#[case] locale: &str, #[case] input: &str, #[case] expected: &str) {
    let tr = EmojiTransliterator::create(&format!("emoji-{locale}"), EmojiTransliterator::FORWARD)
        .unwrap();
    assert_eq!(expected, tr.transliterate_str(input));
}

#[test]
fn testFullyQualifiedEmojiInSlice() {
    let tr = EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).unwrap();
    assert_eq!(
        "\u{2764}\u{FE0F} red heart".as_bytes(),
        tr.transliterate("\u{2764}\u{FE0F} \u{2764}\u{FE0F}".as_bytes(), 3, -1)
            .unwrap()
    );
}

/// `provideLocaleTest()`: every map but `emoji-strip`.
#[rstest]
fn testAllTransliterator(
    #[files("data/*.tsv")]
    #[exclude("emoji-strip")]
    file: PathBuf,
) {
    let locale = file.file_stem().unwrap().to_str().unwrap();
    let tr = EmojiTransliterator::create(locale, EmojiTransliterator::FORWARD).unwrap();

    assert_ne!(
        Vec::<u8>::new(),
        tr.transliterate("😀".as_bytes(), 0, -1).unwrap()
    );
}

#[test]
fn testTransliterateWithInvalidLocale() {
    let e = EmojiTransliterator::create("invalid", EmojiTransliterator::FORWARD).unwrap_err();

    // The port follows PHP 8.4 (PHP_VERSION_ID < 80500).
    assert!(e.message.contains(
        "transliterator_create: unable to open ICU transliterator with id \"emoji-invalid\":"
    ));
}

#[test]
fn testListIds() {
    let ids = EmojiTransliterator::list_ids();
    assert!(ids.iter().any(|id| id == "emoji-en_ca") && !ids.iter().any(|id| id == ".."));
}

#[test]
fn testSlice() {
    let tr = EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).unwrap();
    assert_eq!(
        "😀grinning face".as_bytes(),
        tr.transliterate("😀😀".as_bytes(), 2, -1).unwrap()
    );
}

#[test]
fn testEmptySlice() {
    let tr = EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).unwrap();
    assert_eq!(
        "😀😀".as_bytes(),
        tr.transliterate("😀😀".as_bytes(), 2, 2).unwrap()
    );
}

#[test]
fn testSliceEndingInsideASurrogatePair() {
    let tr = EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).unwrap();
    assert_eq!(
        "grinning face😀".as_bytes(),
        tr.transliterate("😀😀".as_bytes(), 0, 1).unwrap()
    );
    assert_eq!(
        "😀grinning face".as_bytes(),
        tr.transliterate("😀😀".as_bytes(), 2, 3).unwrap()
    );
}

/// `loadMap()`: the rows of `data/<id>.tsv`, longest keys first.
fn load_map(id: &str) -> Vec<(String, String)> {
    let path = format!("{}/data/{id}.tsv", env!("CARGO_MANIFEST_DIR"));
    let unescape = |field: &str| {
        field
            .replace("\\t", "\t")
            .replace("\\n", "\n")
            .replace("\\r", "\r")
            .replace("\\\\", "\\")
    };
    let mut map: Vec<(String, String)> = std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once('\t'))
        .map(|(key, value)| (unescape(key), unescape(value)))
        .collect();
    map.sort_by_key(|(key, _)| std::cmp::Reverse(key.len()));
    map
}

/// PHP's `strtr($input, $map)`.
fn strtr(input: &str, map: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(c) = rest.chars().next() {
        if let Some((key, value)) = map.iter().find(|(key, _)| rest.starts_with(key.as_str())) {
            out.push_str(value);
            rest = &rest[key.len()..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

#[rstest]
fn testTransliterateGivesTheSameResultAsStrtr(
    #[values(
        "emoji-en",
        "emoji-ja",
        "emoji-strip",
        "emoji-github",
        "text-emoji",
        "github-emoji",
        "slack-emoji"
    )]
    id: &str,
) {
    let dense = "👨\u{200D}👩\u{200D}👧\u{200D}👦 👍🏽 ".repeat(20);
    let inputs = [
        ("one emoji", "Great job 👍 see you"),
        ("adjacent emoji", "👍👍🎉👍"),
        ("skin tones", "👋🏽 👋 🏽 👍🏿👍"),
        (
            "families",
            "👨\u{200D}👩\u{200D}👧\u{200D}👦👨\u{200D}👩\u{200D}👧 👨\u{200D}👩",
        ),
        ("flags", "🇪🇸🇫🇷 🇪 🇺🇳🇺"),
        (
            "tags",
            "🏴\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F} 🏴",
        ),
        (
            "keycaps",
            "1\u{20E3} #\u{20E3}2\u{20E3} *\u{20E3} 10\u{20E3} 9 \u{20E3}",
        ),
        ("text presentation", "↔ ↔ © ® ™"),
        (
            "no emoji",
            "It’s a “great” day \u{2013} isn’t it… 10 € «oui»",
        ),
        ("Japanese", "今日はいい天気〰ですね〽"),
        (
            "shortcodes",
            "At 10:30 :thumbsup: :+1::tada: :tada:thumbsup: :not_a_shortcode: :",
        ),
        ("dense", &dense),
    ];
    let map = load_map(id);
    let tr = EmojiTransliterator::create(id, EmojiTransliterator::FORWARD).unwrap();
    for (name, input) in inputs {
        assert_eq!(strtr(input, &map), tr.transliterate_str(input), "{name}");
    }
}

#[test]
fn testNotUtf8() {
    let tr = EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).unwrap();

    // intl.use_exceptions 0: false and intl_get_error_message().
    let Err(TransliterateError::Intl(error)) = tr.transliterate(b"Not \xE9 UTF-8", 0, -1) else {
        panic!("expected an intl error");
    };
    assert_eq!(
        "String conversion of string to UTF-16 failed: U_INVALID_CHAR_FOUND",
        error.error_message()
    );

    // intl.use_exceptions 1: the IntlException.
    assert!(
        error
            .exception()
            .message
            .contains("String conversion of string to UTF-16 failed")
    );
}

#[test]
fn testBadOffsets() {
    let tr = EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).unwrap();

    let Err(TransliterateError::Intl(error)) = tr.transliterate(b"Abc", 1, 5) else {
        panic!("expected an intl error");
    };
    assert_eq!(
        "transliterator_transliterate: Neither \"start\" nor the \"end\" arguments can exceed the number of UTF-16 code units (in this case, 3): U_ILLEGAL_ARGUMENT_ERROR",
        error.error_message()
    );
    assert!(error.exception().message.contains(
        "transliterator_transliterate: Neither \"start\" nor the \"end\" arguments can exceed the number of UTF-16 code units (in this case, 3)"
    ));
}

#[test]
fn testReverse() {
    let tr = EmojiTransliterator::create("emoji-github", EmojiTransliterator::REVERSE).unwrap();
    assert_eq!("github-emoji", tr.id());
    assert_eq!("🎉".as_bytes(), tr.transliterate(b":tada:", 0, -1).unwrap());
    assert_eq!(
        "👍 👍 💥 💥",
        tr.transliterate_str(":+1: :thumbsup: :boom: :collision:")
    );

    let tr = EmojiTransliterator::create("emoji-gitlab", EmojiTransliterator::REVERSE).unwrap();
    assert_eq!("gitlab-emoji", tr.id());
    assert_eq!("🎉".as_bytes(), tr.transliterate(b":tada:", 0, -1).unwrap());
    assert_eq!(
        "👍 👍 😆 😆",
        tr.transliterate_str(":+1: :thumbsup: :satisfied: :laughing:")
    );

    let tr = EmojiTransliterator::create("emoji-slack", EmojiTransliterator::FORWARD).unwrap();
    assert_eq!("emoji-slack", tr.id());
    assert_eq!(
        b":tada:".as_slice(),
        tr.transliterate("🎉".as_bytes(), 0, -1).unwrap()
    );

    let tr = tr.create_inverse().unwrap();
    assert_eq!("slack-emoji", tr.id());
    assert_eq!("🎉".as_bytes(), tr.transliterate(b":tada:", 0, -1).unwrap());

    assert!(EmojiTransliterator::create("emoji-en", EmojiTransliterator::REVERSE).is_err());
}

#[test]
fn testGetErrorCodeWithUninitializedTransliterator() {
    let transliterator =
        EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).unwrap();

    assert_eq!(0, transliterator.get_error_code());
}

#[test]
fn testGetErrorMessageWithUninitializedTransliterator() {
    let transliterator =
        EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).unwrap();

    assert_eq!("", transliterator.get_error_message());
}
