//! TranslatableTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's; the providers' data sets are rstest cases.
//!
//! Upstream: symfony/translation Tests/TranslatableTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_translation::translatable_message::TranslatableMessage;
use php2rs_rustfony_translation::{ArrayLoader, Translator};
use rstest::rstest;
use symfony_translation_contracts::TranslatableInterface;

use crate::common::messages;

fn translator() -> Translator {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_loader("array", Arc::new(ArrayLoader));
    translator
}

fn parameters(pairs: &[(&str, Value)]) -> PhpArray {
    pairs
        .iter()
        .map(|(k, v)| (Key::from(*k), v.clone()))
        .collect()
}

#[rstest]
#[case::data_set_0(
    "Symfony est super !",
    TranslatableMessage::new("Symfony is great!", PhpArray::new(), Some("")),
    &[("Symfony is great!", "Symfony est super !")],
    "fr"
)]
#[case::data_set_1(
    "Symfony est awesome !",
    TranslatableMessage::new("Symfony is %what%!", parameters(&[("%what%", Value::from("awesome"))]), Some("")),
    &[("Symfony is %what%!", "Symfony est %what% !")],
    "fr"
)]
#[case::data_set_2(
    "Symfony est superbe !",
    TranslatableMessage::new(
        "Symfony is %what%!",
        parameters(&[("%what%", TranslatableMessage::new("awesome", PhpArray::new(), Some("")).value())]),
        Some(""),
    ),
    &[("Symfony is %what%!", "Symfony est %what% !"), ("awesome", "superbe")],
    "fr"
)]
fn testTrans(
    #[case] expected: &str,
    #[case] translatable: TranslatableMessage,
    #[case] translation: &[(&str, &str)],
    #[case] locale: &str,
) {
    let translator = translator();
    translator
        .add_resource(
            "array",
            Value::Array(messages(translation)),
            locale,
            translatable.get_domain(),
        )
        .unwrap();

    assert_eq!(
        translatable
            .trans(&translator, Some(locale))
            .unwrap()
            .as_bytes(),
        expected.as_bytes()
    );
}

/// `getFlattenedTransTests()`'s messages.
fn flattened_messages() -> Value {
    let nested = |pairs: Vec<(&str, Value)>| {
        Value::Array(pairs.into_iter().map(|(k, v)| (Key::from(k), v)).collect())
    };
    nested(vec![
        (
            "symfony",
            nested(vec![(
                "is",
                nested(vec![("great", Value::from("Symfony est super!"))]),
            )]),
        ),
        (
            "foo",
            nested(vec![
                ("bar", nested(vec![("baz", Value::from("Foo Bar Baz"))])),
                ("baz", Value::from("Foo Baz")),
            ]),
        ),
    ])
}

#[rstest]
#[case::data_set_0("Symfony est super!", "symfony.is.great")]
#[case::data_set_1("Foo Bar Baz", "foo.bar.baz")]
#[case::data_set_2("Foo Baz", "foo.baz")]
fn testFlattenedTrans(#[case] expected: &str, #[case] message: &str) {
    let translator = translator();
    translator
        .add_resource("array", flattened_messages(), "fr", Some(""))
        .unwrap();
    let translatable = TranslatableMessage::new(message, PhpArray::new(), Some(""));

    assert_eq!(
        translatable
            .trans(&translator, Some("fr"))
            .unwrap()
            .as_bytes(),
        expected.as_bytes()
    );
}
