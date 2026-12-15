//! Port of Symfony\Contracts\Translation\Test\TranslatorTest.php: the
//! test case upstream ships for translators, here as functions that
//! panic on a failed assertion. A test passes a factory for the
//! translator under test (`getTranslator()`); `setUp()` is
//! [`set_up`] and `tearDown()` the guard it returns.
//!
//! The `getTransTests()` row with a `TranslatableMessage` (when that
//! class exists) is the caller's: [`trans_tests`] takes it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation-contracts Test/TranslatorTest.php

#![expect(
    clippy::panic,
    clippy::missing_panics_doc,
    reason = "a test case: a failed assertion panics"
)]

use std::collections::BTreeSet;

use php_intl::Locale;
use php_value::{PhpArray, PhpString, Value};

use crate::translator_trait::get_pluralization_rule;
use crate::{LocaleAwareInterface, TranslatorInterface};

/// A translator these tests can drive.
pub trait Translator: TranslatorInterface + LocaleAwareInterface {}

impl<T: TranslatorInterface + LocaleAwareInterface> Translator for T {}

/// Restores the default locale `setUp()` replaced (`tearDown()`).
#[derive(Debug)]
pub struct TearDown {
    default_locale: String,
}

impl Drop for TearDown {
    fn drop(&mut self) {
        Locale::set_default(&self.default_locale);
    }
}

/// `setUp()`: the default locale is `en` until the guard drops.
pub fn set_up() -> TearDown {
    let default_locale = Locale::get_default();
    Locale::set_default("en");
    TearDown { default_locale }
}

/// A count parameter.
pub fn count(number: Value) -> PhpArray {
    let mut parameters = PhpArray::new();
    parameters.insert("%count%", number);
    parameters
}

fn trans(
    translator: &dyn Translator,
    id: &str,
    parameters: &PhpArray,
    locale: Option<&str>,
) -> PhpString {
    match TranslatorInterface::trans(
        translator,
        Some(id.as_bytes()),
        parameters,
        None,
        locale.map(str::as_bytes),
    ) {
        Ok(translated) => translated,
        Err(e) => panic!("trans({id:?}) threw {e}"),
    }
}

fn assert_trans(expected: &str, actual: &PhpString, id: &str) {
    assert_eq!(
        actual.as_bytes(),
        expected.as_bytes(),
        "trans({id:?}): {:?}",
        actual.to_string_lossy()
    );
}

/// `getTransTests()`, with the caller's extra rows.
pub fn trans_tests(
    extra: Vec<(&'static str, &'static str, PhpArray)>,
) -> Vec<(&'static str, &'static str, PhpArray)> {
    let mut what = PhpArray::new();
    what.insert("%what%", Value::from("awesome"));
    let mut tests = vec![
        ("Symfony is great!", "Symfony is great!", PhpArray::new()),
        ("Symfony is awesome!", "Symfony is %what%!", what),
    ];
    tests.extend(extra);
    tests
}

/// `testTrans($expected, $id, $parameters)`.
pub fn test_trans(translator: &dyn Translator, expected: &str, id: &str, parameters: &PhpArray) {
    assert_trans(expected, &trans(translator, id, parameters, None), id);
}

/// `getTransChoiceTests()`.
pub fn trans_choice_tests() -> Vec<(&'static str, &'static str, Value)> {
    let apples = "{0} There are no apples|{1} There is one apple|]1,Inf] There are %count% apples";
    vec![
        ("There are no apples", apples, Value::Int(0)),
        ("There is one apple", apples, Value::Int(1)),
        ("There are 10 apples", apples, Value::Int(10)),
        (
            "There are 0 apples",
            "There is 1 apple|There are %count% apples",
            Value::Int(0),
        ),
        (
            "There is 1 apple",
            "There is 1 apple|There are %count% apples",
            Value::Int(1),
        ),
        (
            "There are 10 apples",
            "There is 1 apple|There are %count% apples",
            Value::Int(10),
        ),
        // custom validation messages may be coded with a fixed value
        ("There are 2 apples", "There are 2 apples", Value::Int(2)),
    ]
}

/// `testTransChoiceWithExplicitLocale()` and
/// `testTransChoiceWithDefaultLocale()`.
pub fn test_trans_choice(translator: &dyn Translator, expected: &str, id: &str, number: Value) {
    assert_trans(expected, &trans(translator, id, &count(number), None), id);
}

/// `testTransChoiceWithEnUsPosix()`.
pub fn test_trans_choice_with_en_us_posix(
    translator: &dyn Translator,
    expected: &str,
    id: &str,
    number: Value,
) {
    if let Err(e) = translator.set_locale(b"en_US_POSIX") {
        panic!("setLocale() threw {e}");
    }
    assert_trans(expected, &trans(translator, id, &count(number), None), id);
}

/// `testGetSetLocale()`.
pub fn test_get_set_locale(translator: &dyn Translator) {
    assert_eq!(
        TranslatorInterface::get_locale(translator).as_bytes(),
        b"en"
    );
}

/// `testGetLocaleReturnsDefaultLocaleIfNotSet()`.
pub fn test_get_locale_returns_default_locale_if_not_set(translator: &dyn Translator) {
    Locale::set_default("pt_BR");
    assert_eq!(
        TranslatorInterface::get_locale(translator).as_bytes(),
        b"pt_BR"
    );

    Locale::set_default("en");
    assert_eq!(
        TranslatorInterface::get_locale(translator).as_bytes(),
        b"en"
    );
}

/// `getInterval()`.
pub fn interval_tests() -> Vec<(&'static str, Value, &'static str)> {
    vec![
        ("foo", Value::Int(3), "{1,2, 3 ,4}"),
        ("bar", Value::Int(10), "{1,2, 3 ,4}"),
        ("bar", Value::Int(3), "[1,2]"),
        ("foo", Value::Int(1), "[1,2]"),
        ("foo", Value::Int(2), "[1,2]"),
        ("bar", Value::Int(1), "]1,2["),
        ("bar", Value::Int(2), "]1,2["),
        ("foo", Value::Float(f64::NEG_INFINITY), "[-Inf,2["),
        ("foo", Value::Float(f64::INFINITY), "[-2,+Inf]"),
    ]
}

/// `testInterval($expected, $number, $interval)`.
pub fn test_interval(translator: &dyn Translator, expected: &str, number: Value, interval: &str) {
    let id = format!("{interval} foo|[1,Inf[ bar");
    assert_trans(expected, &trans(translator, &id, &count(number), None), &id);
}

/// `getChooseTests()`: expected, id, number and locale.
#[expect(clippy::too_many_lines, reason = "upstream's data provider")]
pub fn choose_tests() -> Vec<(&'static str, &'static str, Value, Option<&'static str>)> {
    let i = Value::Int;
    let f = Value::Float;
    let apples = "{0} There are no apples|{1} There is one apple|]1,Inf] There are %count% apples";
    let floats = "{0} There are no apples|]0,1[There are %count% apples|{1} There is one apple|[1,Inf] There is more than one apple";
    let lines = "{0}This is a text with a
            new-line in it. Selector = 0.|{1}This is a text with a
            new-line in it. Selector = 1.|[1,Inf]This is a text with a
            new-line in it. Selector > 1.";
    vec![
        ("There are no apples", apples, i(0), None),
        (
            "There are no apples",
            "{0}     There are no apples|{1} There is one apple|]1,Inf] There are %count% apples",
            i(0),
            None,
        ),
        (
            "There are no apples",
            "{0}There are no apples|{1} There is one apple|]1,Inf] There are %count% apples",
            i(0),
            None,
        ),
        ("There is one apple", apples, i(1), None),
        ("There are 10 apples", apples, i(10), None),
        (
            "There are 10 apples",
            "{0} There are no apples|{1} There is one apple|]1,Inf]There are %count% apples",
            i(10),
            None,
        ),
        (
            "There are 10 apples",
            "{0} There are no apples|{1} There is one apple|]1,Inf]     There are %count% apples",
            i(10),
            None,
        ),
        (
            "There are 0 apples",
            "There is one apple|There are %count% apples",
            i(0),
            None,
        ),
        (
            "There is one apple",
            "There is one apple|There are %count% apples",
            i(1),
            None,
        ),
        (
            "There are 10 apples",
            "There is one apple|There are %count% apples",
            i(10),
            None,
        ),
        (
            "There are 0 apples",
            "one: There is one apple|more: There are %count% apples",
            i(0),
            None,
        ),
        (
            "There is one apple",
            "one: There is one apple|more: There are %count% apples",
            i(1),
            None,
        ),
        (
            "There are 10 apples",
            "one: There is one apple|more: There are %count% apples",
            i(10),
            None,
        ),
        (
            "There are no apples",
            "{0} There are no apples|one: There is one apple|more: There are %count% apples",
            i(0),
            None,
        ),
        (
            "There is one apple",
            "{0} There are no apples|one: There is one apple|more: There are %count% apples",
            i(1),
            None,
        ),
        (
            "There are 10 apples",
            "{0} There are no apples|one: There is one apple|more: There are %count% apples",
            i(10),
            None,
        ),
        (
            "",
            "{0}|{1} There is one apple|]1,Inf] There are %count% apples",
            i(0),
            None,
        ),
        (
            "",
            "{0} There are no apples|{1}|]1,Inf] There are %count% apples",
            i(1),
            None,
        ),
        // Indexed only tests which are Gettext PoFile* compatible strings.
        (
            "There are 0 apples",
            "There is one apple|There are %count% apples",
            i(0),
            None,
        ),
        (
            "There is one apple",
            "There is one apple|There are %count% apples",
            i(1),
            None,
        ),
        (
            "There are 2 apples",
            "There is one apple|There are %count% apples",
            i(2),
            None,
        ),
        // Tests for float numbers
        (
            "There is almost one apple",
            "{0} There are no apples|]0,1[ There is almost one apple|{1} There is one apple|[1,Inf] There is more than one apple",
            f(0.7),
            None,
        ),
        ("There is one apple", floats, i(1), None),
        ("There is more than one apple", floats, f(1.7), None),
        ("There are no apples", floats, i(0), None),
        ("There are no apples", floats, f(0.0), None),
        (
            "There are no apples",
            "{0.0} There are no apples|]0,1[There are %count% apples|{1} There is one apple|[1,Inf] There is more than one apple",
            i(0),
            None,
        ),
        // Test texts with new-lines
        // with double-quotes and \n in id & double-quotes and actual newlines in text
        (
            "This is a text with a\n            new-line in it. Selector = 0.",
            lines,
            i(0),
            None,
        ),
        // with double-quotes and \n in id and single-quotes and actual newlines in text
        (
            "This is a text with a\n            new-line in it. Selector = 1.",
            lines,
            i(1),
            None,
        ),
        (
            "This is a text with a\n            new-line in it. Selector > 1.",
            lines,
            i(5),
            None,
        ),
        // with double-quotes and id split across lines
        (
            "This is a text with a
            new-line in it. Selector = 1.",
            lines,
            i(1),
            None,
        ),
        // with single-quotes and id split across lines
        (
            "This is a text with a
            new-line in it. Selector > 1.",
            lines,
            i(5),
            None,
        ),
        // with single-quotes and \n in text
        (
            r"This is a text with a\nnew-line in it. Selector = 0.",
            r"{0}This is a text with a\nnew-line in it. Selector = 0.|{1}This is a text with a\nnew-line in it. Selector = 1.|[1,Inf]This is a text with a\nnew-line in it. Selector > 1.",
            i(0),
            None,
        ),
        // with double-quotes and id split across lines
        (
            "This is a text with a\nnew-line in it. Selector = 1.",
            "{0}This is a text with a\nnew-line in it. Selector = 0.|{1}This is a text with a\nnew-line in it. Selector = 1.|[1,Inf]This is a text with a\nnew-line in it. Selector > 1.",
            i(1),
            None,
        ),
        // escape pipe
        (
            "This is a text with | in it. Selector = 0.",
            "{0}This is a text with || in it. Selector = 0.|{1}This is a text with || in it. Selector = 1.",
            i(0),
            None,
        ),
        // Empty plural set (2 plural forms) from a .PO file
        ("", "|", i(1), None),
        // Empty plural set (3 plural forms) from a .PO file
        ("", "||", i(1), None),
        // Floating values
        ("1.5 liters", "%count% liter|%count% liters", f(1.5), None),
        (
            "1.5 litre",
            "%count% litre|%count% litres",
            f(1.5),
            Some("fr"),
        ),
        // Negative values
        ("-1 degree", "%count% degree|%count% degrees", i(-1), None),
        ("-1 degré", "%count% degré|%count% degrés", i(-1), None),
        (
            "-1.5 degrees",
            "%count% degree|%count% degrees",
            f(-1.5),
            None,
        ),
        (
            "-1.5 degré",
            "%count% degré|%count% degrés",
            f(-1.5),
            Some("fr"),
        ),
        ("-2 degrees", "%count% degree|%count% degrees", i(-2), None),
        ("-2 degrés", "%count% degré|%count% degrés", i(-2), None),
    ]
}

/// `testChoose($expected, $id, $number, $locale = null)`.
pub fn test_choose(
    translator: &dyn Translator,
    expected: &str,
    id: &str,
    number: Value,
    locale: Option<&str>,
) {
    assert_trans(expected, &trans(translator, id, &count(number), locale), id);
}

/// `testReturnMessageIfExactlyOneStandardRuleIsGiven()`.
pub fn test_return_message_if_exactly_one_standard_rule_is_given(translator: &dyn Translator) {
    let id = "There are two apples";
    assert_trans(id, &trans(translator, id, &count(Value::Int(2)), None), id);
}

/// `getNonMatchingMessages()`.
pub fn non_matching_messages() -> Vec<(&'static str, Value)> {
    vec![
        (
            "{0} There are no apples|{1} There is one apple",
            Value::Int(2),
        ),
        (
            "{1} There is one apple|]1,Inf] There are %count% apples",
            Value::Int(0),
        ),
        (
            "{1} There is one apple|]2,Inf] There are %count% apples",
            Value::Int(2),
        ),
        ("{0} There are no apples|There is one apple", Value::Int(2)),
    ]
}

/// `testThrowExceptionIfMatchingMessageCannotBeFound($id, $number)`:
/// an `\InvalidArgumentException`.
pub fn test_throw_exception_if_matching_message_cannot_be_found(
    translator: &dyn Translator,
    id: &str,
    number: Value,
) {
    match TranslatorInterface::trans(translator, Some(id.as_bytes()), &count(number), None, None) {
        Ok(translated) => panic!("trans({id:?}) gave {:?}", translated.to_string_lossy()),
        Err(e) => assert!(
            e.class == "InvalidArgumentException"
                || e.class == crate::translator_trait::INVALID_ARGUMENT_EXCEPTION,
            "{e}"
        ),
    }
}

/// `successLangcodes()`.
pub fn success_langcodes() -> Vec<(usize, Vec<&'static str>)> {
    vec![
        (
            1,
            vec![
                "ay", "bo", "cgg", "dz", "id", "ja", "jbo", "ka", "kk", "km", "ko", "ky",
            ],
        ),
        (
            2,
            vec![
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
        (3, vec!["be", "bs", "cs", "hr"]),
        (4, vec!["cy", "mt", "sl"]),
        (6, vec!["ar"]),
    ]
}

/// `failingLangcodes()`.
pub fn failing_langcodes() -> Vec<(usize, Vec<&'static str>)> {
    vec![
        (1, vec!["fa"]),
        (2, vec!["jbo"]),
        (3, vec!["cbs"]),
        (4, vec!["gd", "kw"]),
        (5, vec!["ga"]),
    ]
}

/// `testLangcodes($nplural, $langCodes)` and, with `expect_success`
/// false, `testFailedLangcodes()`: `validateMatrix()` over
/// `generateTestData()`.
pub fn test_langcodes(nplural: usize, lang_codes: &[&str], expect_success: bool) {
    for lang_code in lang_codes {
        let indexes: BTreeSet<usize> = (0..200_u8)
            .map(|count| get_pluralization_rule(f64::from(count), lang_code.as_bytes()))
            .collect();
        if expect_success {
            assert_eq!(
                indexes.len(),
                nplural,
                "Langcode '{lang_code}' has '{nplural}' plural forms."
            );
        } else {
            assert_ne!(
                indexes.len(),
                nplural,
                "Langcode '{lang_code}' has '{nplural}' plural forms."
            );
        }
    }
}
