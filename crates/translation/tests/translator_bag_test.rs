//! TranslatorBagTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/TranslatorBagTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_translation::MessageCatalogue;
use php2rs_rustfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};
use rstest::rstest;

use crate::common::messages;

/// Messages by domain.
fn domains(domains: &[(&str, &[(&str, &str)])]) -> PhpArray {
    domains
        .iter()
        .map(|(domain, pairs)| (Key::from(*domain), Value::Array(messages(pairs))))
        .collect()
}

/// `getAllMessagesFromTranslatorBag($translatorBag)`.
fn all_messages(bag: &TranslatorBag) -> Value {
    Value::Array(
        bag.get_catalogues()
            .iter()
            .map(|catalogue| {
                (
                    Key::from_bytes(catalogue.get_locale().as_bytes()),
                    Value::Array(catalogue.all(None)),
                )
            })
            .collect(),
    )
}

/// `assertEquals(['en' => $messages], ...)`.
fn assert_en(expected: PhpArray, bag: &TranslatorBag) {
    let mut by_locale = PhpArray::new();
    by_locale.insert("en", Value::Array(expected));
    let actual = all_messages(bag);
    assert!(
        phpunit_equals(&Value::Array(by_locale.clone()), &actual),
        "expected {by_locale:?}, got {actual:?}"
    );
}

fn bag(messages: PhpArray) -> TranslatorBag {
    let bag = TranslatorBag::new();
    bag.add_catalogue(MessageCatalogue::new("en", messages))
        .unwrap();
    bag
}

#[rstest]
fn testAll() {
    let messages = domains(&[
        ("domain1", &[("foo", "foo")]),
        ("domain2", &[("bar", "bar")]),
    ]);
    assert_en(messages.clone(), &bag(messages.clone()));

    // ['domain1+intl-icu' => ...] + $messages + [...]
    let mut with_intl = domains(&[("domain1+intl-icu", &[("foo", "bar")])]);
    for (domain, domain_messages) in messages.iter() {
        with_intl.insert(domain.clone(), domain_messages.clone());
    }
    for (domain, domain_messages) in domains(&[
        ("domain2+intl-icu", &[("bar", "foo")]),
        ("domain3+intl-icu", &[("biz", "biz")]),
    ])
    .iter()
    {
        with_intl.insert(domain.clone(), domain_messages.clone());
    }
    assert_en(
        domains(&[
            ("domain1", &[("foo", "bar")]),
            ("domain2", &[("bar", "foo")]),
            ("domain3", &[("biz", "biz")]),
        ]),
        &bag(with_intl),
    );
}

#[rstest]
fn testDiff() {
    let bag_a = bag(domains(&[
        ("domain1", &[("foo", "foo"), ("bar", "bar")]),
        ("domain2", &[("baz", "baz"), ("qux", "qux")]),
    ]));
    let bag_b = bag(domains(&[
        ("domain1", &[("foo", "foo")]),
        ("domain2", &[("baz", "baz"), ("corge", "corge")]),
    ]));
    assert_en(
        domains(&[
            ("domain1", &[("bar", "bar")]),
            ("domain2", &[("qux", "qux")]),
        ]),
        &bag_a.diff(&bag_b).unwrap(),
    );
}

#[rstest]
fn testDiffWithIntlDomain() {
    let bag_a = bag(domains(&[
        ("domain1+intl-icu", &[("foo", "foo"), ("bar", "bar")]),
        ("domain2", &[("baz", "baz"), ("qux", "qux")]),
    ]));
    let bag_b = bag(domains(&[
        ("domain1", &[("foo", "foo")]),
        ("domain2", &[("baz", "baz"), ("corge", "corge")]),
    ]));
    assert_en(
        domains(&[
            ("domain1", &[("bar", "bar")]),
            ("domain2", &[("qux", "qux")]),
        ]),
        &bag_a.diff(&bag_b).unwrap(),
    );
}

#[rstest]
fn testIntersect() {
    let bag_a = bag(domains(&[
        ("domain1", &[("foo", "foo"), ("bar", "bar")]),
        ("domain2", &[("baz", "baz"), ("qux", "qux")]),
    ]));
    let bag_b = bag(domains(&[
        ("domain1", &[("foo", "foo"), ("baz", "baz")]),
        ("domain2", &[("baz", "baz"), ("corge", "corge")]),
    ]));
    assert_en(
        domains(&[
            ("domain1", &[("foo", "foo")]),
            ("domain2", &[("baz", "baz")]),
        ]),
        &bag_a.intersect(&bag_b).unwrap(),
    );
}

#[rstest]
fn testIntersectKeepsMessagesWithTheSameTextAsMessagesOfTheOtherBagOnly() {
    let bag_a = bag(domains(&[("messages", &[("foo", "same")])]));
    let bag_b = bag(domains(&[("messages", &[("foo", "old"), ("bar", "same")])]));

    assert_en(
        domains(&[("messages", &[("foo", "same")])]),
        &bag_a.intersect(&bag_b).unwrap(),
    );
}
