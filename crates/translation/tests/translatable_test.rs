//! Port of Symfony\Component\Translation\Tests\TranslatableTest.php.
//!
//! Upstream: symfony/translation Tests/TranslatableTest.php

use std::rc::Rc;

use php_value::{PhpArray, PhpString, Value};
use symfony_translation::{ArrayLoader, TranslatableMessage, Translator};
use symfony_translation_contracts::TranslatableInterface;

use crate::common::messages;

fn params(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut a = PhpArray::new();
    for (k, v) in pairs {
        a.insert(k, v);
    }
    a
}

fn message(id: &str, parameters: PhpArray) -> TranslatableMessage {
    TranslatableMessage::new(id, parameters, Some(PhpString::from("")))
}

/// `getFlattenedTransTests()`'s messages.
fn flattened_messages() -> PhpArray {
    params(vec![
        (
            "symfony",
            Value::Array(params(vec![(
                "is",
                Value::Array(messages(&[("great", "Symfony est super!")])),
            )])),
        ),
        (
            "foo",
            Value::Array(params(vec![
                ("bar", Value::Array(messages(&[("baz", "Foo Bar Baz")]))),
                ("baz", Value::from("Foo Baz")),
            ])),
        ),
    ])
}

#[test]
fn testTrans() {
    // getTransTests()
    let cases = [
        (
            "Symfony est super !",
            message("Symfony is great!", PhpArray::new()),
            messages(&[("Symfony is great!", "Symfony est super !")]),
            "fr",
        ),
        (
            "Symfony est awesome !",
            message(
                "Symfony is %what%!",
                params(vec![("%what%", Value::from("awesome"))]),
            ),
            messages(&[("Symfony is %what%!", "Symfony est %what% !")]),
            "fr",
        ),
        (
            "Symfony est superbe !",
            message(
                "Symfony is %what%!",
                params(vec![(
                    "%what%",
                    message("awesome", PhpArray::new()).into_value(),
                )]),
            ),
            messages(&[
                ("Symfony is %what%!", "Symfony est %what% !"),
                ("awesome", "superbe"),
            ]),
            "fr",
        ),
    ];
    for (expected, translatable, translation, locale) in cases {
        let translator = Translator::new(b"en").unwrap();
        translator.add_loader(b"array", Rc::new(ArrayLoader));
        translator
            .add_resource(
                b"array",
                Value::Array(translation),
                locale.as_bytes(),
                translatable.get_domain().map(PhpString::as_bytes),
            )
            .unwrap();

        assert_eq!(
            translatable
                .trans(&translator, Some(locale.as_bytes()))
                .unwrap()
                .as_bytes(),
            expected.as_bytes()
        );
    }
}

#[test]
fn testFlattenedTrans() {
    // getFlattenedTransTests()
    for (expected, id) in [
        ("Symfony est super!", "symfony.is.great"),
        ("Foo Bar Baz", "foo.bar.baz"),
        ("Foo Baz", "foo.baz"),
    ] {
        let translatable = message(id, PhpArray::new());
        let translator = Translator::new(b"en").unwrap();
        translator.add_loader(b"array", Rc::new(ArrayLoader));
        translator
            .add_resource(
                b"array",
                Value::Array(flattened_messages()),
                b"fr",
                Some(b""),
            )
            .unwrap();

        assert_eq!(
            translatable
                .trans(&translator, Some(b"fr"))
                .unwrap()
                .as_bytes(),
            expected.as_bytes()
        );
    }
}
