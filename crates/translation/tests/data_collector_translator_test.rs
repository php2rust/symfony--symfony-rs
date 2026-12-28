//! Port of Symfony\Component\Translation\Tests\DataCollectorTranslatorTest.php.
//!
//! `assertEquals()` of arrays is PHP's `==` (`loose_equals`).
//!
//! Upstream: symfony/translation Tests/DataCollectorTranslatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_translation::data_collector_translator::{
    DataCollectorTranslator, MESSAGE_DEFINED, MESSAGE_EQUALS_FALLBACK, MESSAGE_MISSING,
    TranslatorBag,
};
use php2rs_rustfony_translation::translatable_message::TranslatableMessage;
use php2rs_rustfony_translation::{ArrayLoader, Translator};
use symfony_translation_contracts::TranslatorInterface;

use crate::common::messages;

fn translator() -> Translator {
    Translator::new("en", None, None, false, PhpArray::new()).expect("translator")
}

/// `createCollector()`, and the translator it decorates (what the
/// collector's `__call()` reaches).
fn create_collector() -> (Arc<Translator>, DataCollectorTranslator) {
    let translator = translator();
    translator.add_loader("array", Arc::new(ArrayLoader));
    for (id, translation, locale) in [
        ("foo", "foo (en)", "en"),
        ("bar", "bar (fr)", "fr"),
        ("bar_ru", "bar (ru)", "ru"),
    ] {
        translator
            .add_resource(
                "array",
                Value::Array(messages(&[(id, translation)])),
                locale,
                None,
            )
            .expect("addResource");
    }
    let translator = Arc::new(translator);
    let collector = DataCollectorTranslator::new(Arc::clone(&translator) as Arc<dyn TranslatorBag>);
    (translator, collector)
}

/// One expected collected message, in the test's key order.
fn expected(
    id: &str,
    translation: &str,
    fallback_locale: Option<&str>,
    state: i64,
    parameters: PhpArray,
    trans_choice_number: Value,
) -> Value {
    Value::Array(php_array![
        "id" => id,
        "translation" => translation,
        "locale" => "en",
        "fallbackLocale" => fallback_locale.map_or(Value::Null, Value::from),
        "domain" => "messages",
        "state" => state,
        "parameters" => Value::Array(parameters),
        "transChoiceNumber" => trans_choice_number,
    ])
}

#[test]
fn testCollectMessages() {
    let (translator, collector) = create_collector();
    // `$collector->setFallbackLocales(['fr', 'ru'])`, through `__call()`.
    translator
        .set_fallback_locales(&["fr", "ru"])
        .expect("setFallbackLocales");

    let trans = |id: &str, parameters: PhpArray| {
        collector
            .trans(Some(id.as_bytes()), &parameters, None, None)
            .expect("trans");
    };
    trans("foo", PhpArray::new());
    trans("bar", PhpArray::new());
    trans("choice", php_array!["%count%" => 0]);
    trans("bar_ru", PhpArray::new());
    trans("bar_ru", php_array!["foo" => "bar"]);

    let expected_messages = Value::Array(PhpArray::list([
        expected(
            "foo",
            "foo (en)",
            None,
            MESSAGE_DEFINED,
            PhpArray::new(),
            Value::Null,
        ),
        expected(
            "bar",
            "bar (fr)",
            Some("fr"),
            MESSAGE_EQUALS_FALLBACK,
            PhpArray::new(),
            Value::Null,
        ),
        expected(
            "choice",
            "choice",
            None,
            MESSAGE_MISSING,
            php_array!["%count%" => 0],
            Value::Int(0),
        ),
        expected(
            "bar_ru",
            "bar (ru)",
            Some("ru"),
            MESSAGE_EQUALS_FALLBACK,
            PhpArray::new(),
            Value::Null,
        ),
        expected(
            "bar_ru",
            "bar (ru)",
            Some("ru"),
            MESSAGE_EQUALS_FALLBACK,
            php_array!["foo" => "bar"],
            Value::Null,
        ),
    ]));

    let collected = Value::Array(collector.get_collected_messages());
    assert!(
        loose_equals(&expected_messages, &collected),
        "{collected:?}"
    );
}

#[test]
fn testGetGlobalParameters() {
    let translatable = TranslatableMessage::new("url.front", PhpArray::new(), None).value();

    let translator = translator();
    translator.add_global_parameter("app", Value::from("My app"));
    translator.add_global_parameter("url", translatable.clone());
    let collector = DataCollectorTranslator::new(Arc::new(translator));

    let expected = Value::Array(php_array!["app" => "My app", "url" => translatable]);
    let parameters = Value::Array(
        collector
            .get_global_parameters()
            .expect("getGlobalParameters"),
    );
    assert!(loose_equals(&expected, &parameters), "{parameters:?}");
}
