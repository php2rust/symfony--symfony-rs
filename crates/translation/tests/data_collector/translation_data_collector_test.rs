//! TranslationDataCollectorTest.php at symfony/translation v8.2.3. Names
//! and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/DataCollector/TranslationDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_translation::data_collector::TranslationDataCollector;
use php2rs_rustfony_translation::data_collector_translator::{
    DataCollectorTranslator, MESSAGE_DEFINED, MESSAGE_EQUALS_FALLBACK, MESSAGE_MISSING,
};
use php2rs_rustfony_translation::{ArrayLoader, Translator};
use rstest::rstest;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{DataCollectorInterface, LateDataCollectorInterface};
use symfony_translation_contracts::TranslatorInterface;
use symfony_var_dumper::Data;

use crate::common::messages;

fn translator(locale: &str) -> Translator {
    Translator::new(locale, None, None, false, PhpArray::new()).unwrap()
}

/// `$dataCollector->getMessages()->getValue($recursive)`.
fn messages_value(collector: &TranslationDataCollector, recursive: bool) -> Value {
    Data::from_value(&collector.get_messages())
        .expect("a Data after lateCollect()")
        .get_value(recursive)
}

#[rstest]
fn testCollectEmptyMessages() {
    let mut data_collector = TranslationDataCollector::new(Arc::new(DataCollectorTranslator::new(
        Arc::new(translator("en")),
    )));
    data_collector.late_collect();

    assert_eq!(
        (
            data_collector.get_count_missings(),
            data_collector.get_count_fallbacks(),
            data_collector.get_count_defines(),
            messages_value(&data_collector, false),
        ),
        (0, 0, 0, Value::Array(PhpArray::new()))
    );
}

#[rstest]
fn testCollect() {
    let expected_messages = php_array![
        php_array![
            "id" => "foo",
            "translation" => "foo (en)",
            "locale" => "en",
            "domain" => "messages",
            "state" => MESSAGE_DEFINED,
            "count" => 1,
            "parameters" => PhpArray::new(),
            "transChoiceNumber" => Value::Null,
            "fallbackLocale" => Value::Null,
        ],
        php_array![
            "id" => "bar",
            "translation" => "bar (fr)",
            "locale" => "en",
            "domain" => "messages",
            "state" => MESSAGE_EQUALS_FALLBACK,
            "count" => 1,
            "parameters" => PhpArray::new(),
            "transChoiceNumber" => Value::Null,
            "fallbackLocale" => "fr",
        ],
        php_array![
            "id" => "choice",
            "translation" => "choice",
            "locale" => "en",
            "domain" => "messages",
            "state" => MESSAGE_MISSING,
            "count" => 3,
            "parameters" => php_array![
                php_array!["%count%" => 3],
                php_array!["%count%" => 3],
                php_array!["%count%" => 4, "%foo%" => "bar"],
            ],
            "transChoiceNumber" => 3,
            "fallbackLocale" => Value::Null,
        ],
    ];

    let translator = translator("en");
    translator.set_fallback_locales(&["fr"]).unwrap();
    translator.add_loader("memory", Arc::new(ArrayLoader));
    translator
        .add_resource(
            "memory",
            Value::Array(messages(&[("foo", "foo (en)")])),
            "en",
            None,
        )
        .unwrap();
    translator
        .add_resource(
            "memory",
            Value::Array(messages(&[("bar", "bar (fr)")])),
            "fr",
            None,
        )
        .unwrap();
    let data_collector_translator = Arc::new(DataCollectorTranslator::new(Arc::new(translator)));
    for (id, parameters) in [
        ("foo", PhpArray::new()),
        ("bar", PhpArray::new()),
        ("choice", php_array!["%count%" => 3]),
        ("choice", php_array!["%count%" => 3]),
        ("choice", php_array!["%count%" => 4, "%foo%" => "bar"]),
    ] {
        data_collector_translator
            .trans(Some(id.as_bytes()), &parameters, None, None)
            .unwrap();
    }
    let mut data_collector = TranslationDataCollector::new(data_collector_translator);
    data_collector.late_collect();

    assert_eq!(
        (
            data_collector.get_count_missings(),
            data_collector.get_count_fallbacks(),
            data_collector.get_count_defines(),
        ),
        (1, 1, 1)
    );
    // `array_values(...->getValue(true))`.
    let actual = match messages_value(&data_collector, true) {
        Value::Array(messages) => Value::Array(PhpArray::list(messages.values().cloned())),
        other => other,
    };
    let expected = Value::Array(expected_messages);
    assert!(
        phpunit_equals(&expected, &actual),
        "expected {expected:?}, got {actual:?}"
    );
}

#[rstest]
fn testCollectAndReset() {
    let translator = translator("fr");
    translator.set_fallback_locales(&["en"]).unwrap();
    translator.add_global_parameter("welcome", Value::from("Welcome {name}!"));
    let mut data_collector =
        TranslationDataCollector::new(Arc::new(DataCollectorTranslator::new(Arc::new(translator))));
    data_collector.collect(
        &Request::new(Parameters::default()).unwrap(),
        &Response::default(),
        None,
    );

    assert_eq!(
        (
            data_collector
                .get_locale()
                .map(|l| l.to_string_lossy().into_owned()),
            data_collector.get_fallback_locales(),
            data_collector.get_global_parameters(),
        ),
        (
            Some("fr".to_owned()),
            Value::Array(php_array!["en"]),
            Value::Array(php_array!["welcome" => "Welcome {name}!"]),
        )
    );

    data_collector.reset();

    assert_eq!(
        (
            data_collector.get_locale(),
            data_collector.get_fallback_locales(),
            data_collector.get_global_parameters(),
        ),
        (
            None,
            Value::Array(PhpArray::new()),
            Value::Array(PhpArray::new()),
        )
    );
}
