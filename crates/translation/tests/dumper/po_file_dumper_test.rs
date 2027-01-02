//! Port of Symfony\Component\Translation\Tests\Dumper\PoFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/PoFileDumperTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_translation::dumper::PoFileDumper;
use php2rs_rustfony_translation::{INTL_DOMAIN_SUFFIX, MessageCatalogue, PoFileLoader};
use rstest::rstest;

use super::{assert_equals_fixture, catalogue_with, format};
use crate::common::{load_contents, messages};

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

#[test]
fn testFormatCatalogue() {
    let catalogue = catalogue_with(
        "en",
        &[
            ("foo", "bar"),
            ("bar", "foo"),
            ("foo_bar", "foobar"),
            ("bar_foo", "barfoo"),
        ],
    );
    catalogue.set_metadata(
        b"foo_bar",
        Value::Array(php_array![
            "comments" => list(&["Comment 1", "Comment 2"]),
            "flags" => list(&["fuzzy", "another"]),
            "sources" => list(&["src/file_1", "src/file_2:50"]),
        ]),
        b"messages",
    );
    catalogue.set_metadata(
        b"bar_foo",
        Value::Array(php_array![
            "comments" => "Comment",
            "flags" => "fuzzy",
            "sources" => "src/file_1",
        ]),
        b"messages",
    );

    let dumper = PoFileDumper::new();

    assert_equals_fixture(
        "resources.po",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}

#[test]
fn testDumpIntlDomainKeepsPipes() {
    let id = "{{subject}} must not be an instance of {{class|quote}}";
    let domain = format!("messages{INTL_DOMAIN_SUFFIX}");
    let catalogue = MessageCatalogue::new("en", PhpArray::new());
    catalogue.set(id.as_bytes(), id.as_bytes(), domain.as_bytes());

    let dumper = PoFileDumper::new();
    let dump = String::from_utf8(format(&dumper, &catalogue, &domain, &PhpArray::new())).unwrap();

    assert!(dump.contains(&std::format!("msgid \"{id}\"")));
    assert!(!dump.contains("msgid_plural"));
}

#[test]
fn testDumpPlurals() {
    let catalogue = catalogue_with(
        "en",
        &[
            ("foo|foos", "bar|bars"),
            (
                "{0} no foos|one foo|%count% foos",
                "{0} no bars|one bar|%count% bars",
            ),
        ],
    );

    let dumper = PoFileDumper::new();

    assert_equals_fixture(
        "plurals.po",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}

#[test]
fn testDumpContext() {
    let catalogue = catalogue_with("en", &[("foo", "bar")]);
    catalogue.set_metadata(
        b"foo",
        Value::Array(php_array!["context" => "menu"]),
        b"messages",
    );

    let dumper = PoFileDumper::new();

    let expected = r#"msgid ""
msgstr ""
"Content-Type: text/plain; charset=UTF-8\n"
"Content-Transfer-Encoding: 8bit\n"
"Language: en\n"
"Plural-Forms: nplurals=2; plural=(n != 1);\n"

msgctxt "menu"
msgid "foo"
msgstr "bar"
"#;
    assert_eq!(
        expected,
        String::from_utf8(format(&dumper, &catalogue, "messages", &PhpArray::new())).unwrap()
    );
}

/// One representative per plural-rule group of
/// `TranslatorTrait::getPluralizationRule()`, so every branch of the
/// mapping is pinned. Locales within the same group share the same formula.
#[rstest]
#[case::english_like_two_forms("en", "nplurals=2; plural=(n != 1);")]
#[case::french_like_two_forms_n_1("fr", "nplurals=2; plural=(n > 1);")]
#[case::russian_like_three_forms(
    "ru",
    "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);"
)]
#[case::czech_like_three_forms("cs", "nplurals=3; plural=(n==1 ? 0 : n>=2 && n<=4 ? 1 : 2);")]
#[case::irish_three_forms("ga", "nplurals=3; plural=(n==1 ? 0 : n==2 ? 1 : 2);")]
#[case::lithuanian_three_forms(
    "lt",
    "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && (n%100<10 || n%100>=20) ? 1 : 2);"
)]
#[case::slovenian_four_forms(
    "sl",
    "nplurals=4; plural=(n%100==1 ? 0 : n%100==2 ? 1 : n%100==3 || n%100==4 ? 2 : 3);"
)]
#[case::icelandic_two_forms("is", "nplurals=2; plural=(n%10==1 && n%100!=11 ? 0 : 1);")]
#[case::macedonian_two_forms("mk", "nplurals=2; plural=(n%10==1 && n%100!=11 ? 0 : 1);")]
#[case::maltese_four_forms(
    "mt",
    "nplurals=4; plural=(n==1 ? 0 : n==0 || (n%100>1 && n%100<11) ? 1 : n%100>10 && n%100<20 ? 2 : 3);"
)]
#[case::latvian_three_forms("lv", "nplurals=3; plural=(n==0 ? 0 : n%10==1 && n%100!=11 ? 1 : 2);")]
#[case::polish_three_forms(
    "pl",
    "nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<12 || n%100>14) ? 1 : 2);"
)]
#[case::welsh_four_forms(
    "cy",
    "nplurals=4; plural=(n==1 ? 0 : n==2 ? 1 : n==8 || n==11 ? 2 : 3);"
)]
#[case::romanian_three_forms(
    "ro",
    "nplurals=3; plural=(n==1 ? 0 : n==0 || (n%100>0 && n%100<20) ? 1 : 2);"
)]
#[case::arabic_six_forms(
    "ar",
    "nplurals=6; plural=(n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n%100>=3 && n%100<=10 ? 3 : n%100>=11 && n%100<=99 ? 4 : 5);"
)]
#[case::japanese_single_form_default("ja", "nplurals=1; plural=0;")]
#[case::french_region_is_stripped_to_its_prefix("fr_FR", "nplurals=2; plural=(n > 1);")]
#[case::pt_br_is_not_stripped_to_pt("pt_BR", "nplurals=2; plural=(n > 1);")]
#[case::en_us_posix_is_kept_as_is("en_US_POSIX", "nplurals=2; plural=(n != 1);")]
#[case::unknown_locale_falls_back_to_a_single_form("xx", "nplurals=1; plural=0;")]
fn testPluralFormsHeaderIsDerivedFromLocale(
    #[case] locale: &str,
    #[case] expected_plural_forms: &str,
) {
    let catalogue = catalogue_with(locale, &[("foo", "bar")]);

    let output = String::from_utf8(format(
        &PoFileDumper::new(),
        &catalogue,
        "messages",
        &PhpArray::new(),
    ))
    .unwrap();

    let header = std::format!("\"Plural-Forms: {expected_plural_forms}\\n\"");
    assert!(output.contains(&header), "{output}");
}

#[test]
fn testDumpKeepsSpacesAroundPipes() {
    let pairs = [
        ("Home | My site", "Accueil | Mon site"),
        ("one apple | %count% apples", "une pomme | %count% pommes"),
        (" {0} no foos | one foo ", " {0} no bars | one bar "),
    ];

    let output = format(
        &PoFileDumper::new(),
        &catalogue_with("en", &pairs),
        "messages",
        &PhpArray::new(),
    );

    assert_eq!(messages(&pairs), load_contents(&PoFileLoader, &output));
}
