//! IdentityTranslatorTest.php at symfony/translation v8.2.2: it extends
//! the contracts' `TranslatorTest` (`Symfony\Contracts\Translation\Test`)
//! with `getTranslator()` giving an `IdentityTranslator`; the tests are
//! that class's, as symfony-translation-contracts ports them, on
//! [`IdentityTranslator`].
//!
//! Upstream: symfony/translation Tests/IdentityTranslatorTest.php
//! Upstream: symfony/translation-contracts Test/TranslatorTest.php

use std::collections::BTreeSet;

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::test_support::{GlobalLock, global_lock};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_translation::IdentityTranslator;
use symfony_translation_contracts::{LocaleAwareInterface, TranslatorInterface};

/// `setUp()`/`tearDown()`: the default locale is `en` during the test.
struct DefaultLocale {
    previous: String,
    _lock: GlobalLock,
}

impl DefaultLocale {
    fn en() -> Self {
        let lock = global_lock("intl-default-locale");
        let previous = Locale::get_default();
        Locale::set_default("en");
        Self {
            previous,
            _lock: lock,
        }
    }
}

impl Drop for DefaultLocale {
    fn drop(&mut self) {
        Locale::set_default(&self.previous);
    }
}

fn count(number: impl Into<Value>) -> PhpArray {
    let mut parameters = PhpArray::new();
    parameters.insert("%count%", number.into());
    parameters
}

fn trans(translator: &IdentityTranslator, id: &str, number: Value, locale: Option<&str>) -> String {
    match translator.trans(Some(id.as_bytes()), &count(number), None, locale) {
        Ok(message) => message.to_string_lossy().into_owned(),
        Err(thrown) => format!("{}: {}", thrown.class, thrown.message.to_string_lossy()),
    }
}

#[test]
fn testTrans() {
    let _locale = DefaultLocale::en();
    let translator = IdentityTranslator::new();
    let mut what = PhpArray::new();
    what.insert("%what%", Value::from("awesome"));
    let rows = [
        ("Symfony is great!", "Symfony is great!", PhpArray::new()),
        ("Symfony is awesome!", "Symfony is %what%!", what),
    ];
    for (expected, id, parameters) in rows {
        let actual = translator.trans(Some(id.as_bytes()), &parameters, None, None);
        assert_eq!(actual.unwrap().to_string_lossy(), expected, "{id}");
    }
}

/// `getTransChoiceTests()`.
const TRANS_CHOICE: [(&str, &str, i64); 7] = [
    (
        "There are no apples",
        "{0} There are no apples|{1} There is one apple|]1,Inf] There are %count% apples",
        0,
    ),
    (
        "There is one apple",
        "{0} There are no apples|{1} There is one apple|]1,Inf] There are %count% apples",
        1,
    ),
    (
        "There are 10 apples",
        "{0} There are no apples|{1} There is one apple|]1,Inf] There are %count% apples",
        10,
    ),
    (
        "There are 0 apples",
        "There is 1 apple|There are %count% apples",
        0,
    ),
    (
        "There is 1 apple",
        "There is 1 apple|There are %count% apples",
        1,
    ),
    (
        "There are 10 apples",
        "There is 1 apple|There are %count% apples",
        10,
    ),
    // custom validation messages may be coded with a fixed value
    ("There are 2 apples", "There are 2 apples", 2),
];

#[test]
fn testTransChoiceWithExplicitLocale() {
    let _locale = DefaultLocale::en();
    let translator = IdentityTranslator::new();
    for (expected, id, number) in TRANS_CHOICE {
        assert_eq!(
            trans(&translator, id, Value::Int(number), None),
            expected,
            "{id}"
        );
    }
}

#[test]
fn testTransChoiceWithDefaultLocale() {
    let _locale = DefaultLocale::en();
    let translator = IdentityTranslator::new();
    for (expected, id, number) in TRANS_CHOICE {
        assert_eq!(
            trans(&translator, id, Value::Int(number), None),
            expected,
            "{id}"
        );
    }
}

#[test]
fn testTransChoiceWithEnUsPosix() {
    let _locale = DefaultLocale::en();
    let mut translator = IdentityTranslator::new();
    translator.set_locale("en_US_POSIX");
    for (expected, id, number) in TRANS_CHOICE {
        assert_eq!(
            trans(&translator, id, Value::Int(number), None),
            expected,
            "{id}"
        );
    }
}

#[test]
fn testGetSetLocale() {
    let _locale = DefaultLocale::en();
    let translator = IdentityTranslator::new();
    assert_eq!(LocaleAwareInterface::get_locale(&translator), "en");
}

#[test]
fn testGetLocaleReturnsDefaultLocaleIfNotSet() {
    let _locale = DefaultLocale::en();
    let translator = IdentityTranslator::new();
    Locale::set_default("pt_BR");
    assert_eq!(LocaleAwareInterface::get_locale(&translator), "pt_BR");
    Locale::set_default("en");
    assert_eq!(LocaleAwareInterface::get_locale(&translator), "en");
}

#[test]
fn testInterval() {
    let _locale = DefaultLocale::en();
    let translator = IdentityTranslator::new();
    let rows: [(&str, Value, &str); 9] = [
        ("foo", Value::Int(3), "{1,2, 3 ,4}"),
        ("bar", Value::Int(10), "{1,2, 3 ,4}"),
        ("bar", Value::Int(3), "[1,2]"),
        ("foo", Value::Int(1), "[1,2]"),
        ("foo", Value::Int(2), "[1,2]"),
        ("bar", Value::Int(1), "]1,2["),
        ("bar", Value::Int(2), "]1,2["),
        ("foo", Value::Float(f64::NEG_INFINITY), "[-Inf,2["),
        ("foo", Value::Float(f64::INFINITY), "[-2,+Inf]"),
    ];
    for (expected, number, interval) in rows {
        let id = format!("{interval} foo|[1,Inf[ bar");
        assert_eq!(
            trans(&translator, &id, number, None),
            expected,
            "{interval}"
        );
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "upstream's data provider, row for row"
)]
fn testChoose() {
    let _locale = DefaultLocale::en();
    let translator = IdentityTranslator::new();
    let apples = "{0} There are no apples|{1} There is one apple|]1,Inf] There are %count% apples";
    let more = "{0} There are no apples|]0,1[There are %count% apples|{1} There is one apple|[1,Inf] There is more than one apple";
    let lines = "{0}This is a text with a
            new-line in it. Selector = 0.|{1}This is a text with a
            new-line in it. Selector = 1.|[1,Inf]This is a text with a
            new-line in it. Selector > 1.";
    let escaped = r"{0}This is a text with a\nnew-line in it. Selector = 0.|{1}This is a text with a\nnew-line in it. Selector = 1.|[1,Inf]This is a text with a\nnew-line in it. Selector > 1.";
    let newlines = "{0}This is a text with a\nnew-line in it. Selector = 0.|{1}This is a text with a\nnew-line in it. Selector = 1.|[1,Inf]This is a text with a\nnew-line in it. Selector > 1.";
    let rows: Vec<(&str, &str, Value, Option<&str>)> = vec![
        ("There are no apples", apples, Value::Int(0), None),
        (
            "There are no apples",
            "{0}     There are no apples|{1} There is one apple|]1,Inf] There are %count% apples",
            Value::Int(0),
            None,
        ),
        (
            "There are no apples",
            "{0}There are no apples|{1} There is one apple|]1,Inf] There are %count% apples",
            Value::Int(0),
            None,
        ),
        ("There is one apple", apples, Value::Int(1), None),
        ("There are 10 apples", apples, Value::Int(10), None),
        (
            "There are 10 apples",
            "{0} There are no apples|{1} There is one apple|]1,Inf]There are %count% apples",
            Value::Int(10),
            None,
        ),
        (
            "There are 10 apples",
            "{0} There are no apples|{1} There is one apple|]1,Inf]     There are %count% apples",
            Value::Int(10),
            None,
        ),
        (
            "There are 0 apples",
            "There is one apple|There are %count% apples",
            Value::Int(0),
            None,
        ),
        (
            "There is one apple",
            "There is one apple|There are %count% apples",
            Value::Int(1),
            None,
        ),
        (
            "There are 10 apples",
            "There is one apple|There are %count% apples",
            Value::Int(10),
            None,
        ),
        (
            "There are 0 apples",
            "one: There is one apple|more: There are %count% apples",
            Value::Int(0),
            None,
        ),
        (
            "There is one apple",
            "one: There is one apple|more: There are %count% apples",
            Value::Int(1),
            None,
        ),
        (
            "There are 10 apples",
            "one: There is one apple|more: There are %count% apples",
            Value::Int(10),
            None,
        ),
        (
            "There are no apples",
            "{0} There are no apples|one: There is one apple|more: There are %count% apples",
            Value::Int(0),
            None,
        ),
        (
            "There is one apple",
            "{0} There are no apples|one: There is one apple|more: There are %count% apples",
            Value::Int(1),
            None,
        ),
        (
            "There are 10 apples",
            "{0} There are no apples|one: There is one apple|more: There are %count% apples",
            Value::Int(10),
            None,
        ),
        (
            "",
            "{0}|{1} There is one apple|]1,Inf] There are %count% apples",
            Value::Int(0),
            None,
        ),
        (
            "",
            "{0} There are no apples|{1}|]1,Inf] There are %count% apples",
            Value::Int(1),
            None,
        ),
        (
            "There are 0 apples",
            "There is one apple|There are %count% apples",
            Value::Int(0),
            None,
        ),
        (
            "There is one apple",
            "There is one apple|There are %count% apples",
            Value::Int(1),
            None,
        ),
        (
            "There are 2 apples",
            "There is one apple|There are %count% apples",
            Value::Int(2),
            None,
        ),
        (
            "There is almost one apple",
            "{0} There are no apples|]0,1[ There is almost one apple|{1} There is one apple|[1,Inf] There is more than one apple",
            Value::Float(0.7),
            None,
        ),
        ("There is one apple", more, Value::Int(1), None),
        (
            "There is more than one apple",
            more,
            Value::Float(1.7),
            None,
        ),
        ("There are no apples", more, Value::Int(0), None),
        ("There are no apples", more, Value::Float(0.0), None),
        (
            "There are no apples",
            "{0.0} There are no apples|]0,1[There are %count% apples|{1} There is one apple|[1,Inf] There is more than one apple",
            Value::Int(0),
            None,
        ),
        (
            "This is a text with a\n            new-line in it. Selector = 0.",
            lines,
            Value::Int(0),
            None,
        ),
        (
            "This is a text with a\n            new-line in it. Selector = 1.",
            lines,
            Value::Int(1),
            None,
        ),
        (
            "This is a text with a\n            new-line in it. Selector > 1.",
            lines,
            Value::Int(5),
            None,
        ),
        (
            "This is a text with a
            new-line in it. Selector = 1.",
            lines,
            Value::Int(1),
            None,
        ),
        (
            "This is a text with a
            new-line in it. Selector > 1.",
            lines,
            Value::Int(5),
            None,
        ),
        (
            r"This is a text with a\nnew-line in it. Selector = 0.",
            escaped,
            Value::Int(0),
            None,
        ),
        (
            "This is a text with a\nnew-line in it. Selector = 1.",
            newlines,
            Value::Int(1),
            None,
        ),
        (
            "This is a text with | in it. Selector = 0.",
            "{0}This is a text with || in it. Selector = 0.|{1}This is a text with || in it. Selector = 1.",
            Value::Int(0),
            None,
        ),
        ("", "|", Value::Int(1), None),
        ("", "||", Value::Int(1), None),
        (
            "1.5 liters",
            "%count% liter|%count% liters",
            Value::Float(1.5),
            None,
        ),
        (
            "1.5 litre",
            "%count% litre|%count% litres",
            Value::Float(1.5),
            Some("fr"),
        ),
        (
            "-1 degree",
            "%count% degree|%count% degrees",
            Value::Int(-1),
            None,
        ),
        (
            "-1 degré",
            "%count% degré|%count% degrés",
            Value::Int(-1),
            None,
        ),
        (
            "-1.5 degrees",
            "%count% degree|%count% degrees",
            Value::Float(-1.5),
            None,
        ),
        (
            "-1.5 degré",
            "%count% degré|%count% degrés",
            Value::Float(-1.5),
            Some("fr"),
        ),
        (
            "-2 degrees",
            "%count% degree|%count% degrees",
            Value::Int(-2),
            None,
        ),
        (
            "-2 degrés",
            "%count% degré|%count% degrés",
            Value::Int(-2),
            None,
        ),
    ];
    for (expected, id, number, locale) in rows {
        assert_eq!(trans(&translator, id, number, locale), expected, "{id}");
    }
}

#[test]
fn testReturnMessageIfExactlyOneStandardRuleIsGiven() {
    let _locale = DefaultLocale::en();
    let translator = IdentityTranslator::new();
    assert_eq!(
        trans(&translator, "There are two apples", Value::Int(2), None),
        "There are two apples"
    );
}

#[test]
fn testThrowExceptionIfMatchingMessageCannotBeFound() {
    let _locale = DefaultLocale::en();
    let translator = IdentityTranslator::new();
    let rows = [
        ("{0} There are no apples|{1} There is one apple", 2),
        ("{1} There is one apple|]1,Inf] There are %count% apples", 0),
        ("{1} There is one apple|]2,Inf] There are %count% apples", 2),
        ("{0} There are no apples|There is one apple", 2),
    ];
    for (id, number) in rows {
        let thrown = translator
            .trans(Some(id.as_bytes()), &count(number), None, None)
            .unwrap_err();
        // expectException(\InvalidArgumentException::class): the class
        // thrown extends it.
        assert_eq!(
            thrown.class, "Symfony\\Component\\Translation\\Exception\\InvalidArgumentException",
            "{id}"
        );
    }
}

/// `generateTestData()`: the distinct plural positions of 0 to 199.
fn plural_forms(lang_code: &str) -> usize {
    (0..200)
        .map(|count| IdentityTranslator::get_pluralization_rule(f64::from(count), lang_code))
        .collect::<BTreeSet<_>>()
        .len()
}

#[test]
fn testFailedLangcodes() {
    let rows: [(usize, &[&str]); 5] = [
        (1, &["fa"]),
        (2, &["jbo"]),
        (3, &["cbs"]),
        (4, &["gd", "kw"]),
        (5, &["ga"]),
    ];
    for (nplural, lang_codes) in rows {
        for lang_code in lang_codes {
            assert_ne!(
                plural_forms(lang_code),
                nplural,
                "Langcode '{lang_code}' has '{nplural}' plural forms."
            );
        }
    }
}

#[test]
fn testLangcodes() {
    let rows: [(usize, &[&str]); 5] = [
        (
            1,
            &[
                "ay", "bo", "cgg", "dz", "id", "ja", "jbo", "ka", "kk", "km", "ko", "ky",
            ],
        ),
        (
            2,
            &[
                "nl",
                "fr",
                "en",
                "de",
                "de_GE",
                "hy",
                "hy_AM",
                "en_US_POSIX",
            ],
        ),
        (3, &["be", "bs", "cs", "hr"]),
        (4, &["cy", "mt", "sl"]),
        (6, &["ar"]),
    ];
    for (nplural, lang_codes) in rows {
        for lang_code in lang_codes {
            assert_eq!(
                plural_forms(lang_code),
                nplural,
                "Langcode '{lang_code}' has '{nplural}' plural forms."
            );
        }
    }
}
