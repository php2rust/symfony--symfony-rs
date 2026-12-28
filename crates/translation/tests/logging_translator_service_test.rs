//! The constructor of the `translator.logging` service.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_translation::Translator;
use php2rs_rustfony_translation::data_collector_translator::TranslatorBag;
use php2rs_rustfony_translation::dependency_injection::register_classes;
use php2rs_rustfony_translation::dependency_injection::services::{
    LOGGING_TRANSLATOR, translator_bag_of, translator_bag_value,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::logger_object::{self, NULL_LOGGER};

fn construct(class: &str, arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    logger_object::register_classes(&mut registry);
    let constructor = registry.class(class).unwrap().constructor.clone().unwrap();
    constructor.call(arguments)
}

#[test]
fn the_logging_translator_decorates_a_translator() {
    let translator = Translator::new("ar", None, None, false, PhpArray::new()).unwrap();
    let translator: Arc<dyn TranslatorBag> = Arc::new(translator);
    let inner = translator_bag_value(&[], Arc::clone(&translator), Arc::new(|_, _| None));
    let logger = construct(NULL_LOGGER, &PhpArray::new()).unwrap();
    let logging = construct(LOGGING_TRANSLATOR, &php_array![inner, logger]).unwrap();

    assert_eq!(logging.debug_type(), LOGGING_TRANSLATOR);
    let object = logging.as_object().unwrap();
    let text = object.call_method("trans", &[Value::from("bar")]).unwrap();
    assert_eq!(text.unwrap(), Value::from("bar"));
    object
        .call_method("setLocale", &[Value::from("fr")])
        .unwrap()
        .unwrap();
    assert_eq!(translator.get_locale(), "fr");
    assert!(translator_bag_of(&logging).is_some());
}

#[test]
fn the_logging_translator_needs_a_translator() {
    let error = construct(LOGGING_TRANSLATOR, &php_array!["translator"]).unwrap_err();
    assert_eq!(error.class(), "TypeError");
}
