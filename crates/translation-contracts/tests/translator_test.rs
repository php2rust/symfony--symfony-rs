//! Port of Symfony\Contracts\Translation\Test\TranslatorTest.php, run
//! against its own `getTranslator()`: a class that only uses
//! `TranslatorTrait`.
//!
//! Upstream: symfony/translation-contracts Test/TranslatorTest.php

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

use symfony_translation_contracts::TranslatorTrait;
use symfony_translation_contracts::test::*;

fn get_translator() -> TranslatorTrait {
    TranslatorTrait::new()
}

#[test]
fn testTrans() {
    let _tear_down = set_up();
    for (expected, id, parameters) in trans_tests(Vec::new()) {
        test_trans(&get_translator(), expected, id, &parameters);
    }
}

#[test]
fn testTransChoiceWithExplicitLocale() {
    let _tear_down = set_up();
    for (expected, id, number) in trans_choice_tests() {
        test_trans_choice(&get_translator(), expected, id, number);
    }
}

#[test]
fn testTransChoiceWithDefaultLocale() {
    let _tear_down = set_up();
    for (expected, id, number) in trans_choice_tests() {
        test_trans_choice(&get_translator(), expected, id, number);
    }
}

#[test]
fn testTransChoiceWithEnUsPosix() {
    let _tear_down = set_up();
    for (expected, id, number) in trans_choice_tests() {
        test_trans_choice_with_en_us_posix(&get_translator(), expected, id, number);
    }
}

#[test]
fn testGetSetLocale() {
    let _tear_down = set_up();
    test_get_set_locale(&get_translator());
}

#[test]
fn testGetLocaleReturnsDefaultLocaleIfNotSet() {
    let _tear_down = set_up();
    test_get_locale_returns_default_locale_if_not_set(&get_translator());
}

#[test]
fn testInterval() {
    let _tear_down = set_up();
    for (expected, number, interval) in interval_tests() {
        test_interval(&get_translator(), expected, number, interval);
    }
}

#[test]
fn testChoose() {
    let _tear_down = set_up();
    for (expected, id, number, locale) in choose_tests() {
        test_choose(&get_translator(), expected, id, number, locale);
    }
}

#[test]
fn testReturnMessageIfExactlyOneStandardRuleIsGiven() {
    let _tear_down = set_up();
    test_return_message_if_exactly_one_standard_rule_is_given(&get_translator());
}

#[test]
fn testThrowExceptionIfMatchingMessageCannotBeFound() {
    let _tear_down = set_up();
    for (id, number) in non_matching_messages() {
        test_throw_exception_if_matching_message_cannot_be_found(&get_translator(), id, number);
    }
}

#[test]
fn testFailedLangcodes() {
    let _tear_down = set_up();
    for (nplural, lang_codes) in failing_langcodes() {
        test_langcodes(nplural, &lang_codes, false);
    }
}

#[test]
fn testLangcodes() {
    let _tear_down = set_up();
    for (nplural, lang_codes) in success_langcodes() {
        test_langcodes(nplural, &lang_codes, true);
    }
}
