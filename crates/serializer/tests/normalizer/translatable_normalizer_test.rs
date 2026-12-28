//! TranslatableNormalizerTest.php at symfony/serializer, with its
//! `TestMessage` and `IdentityTranslator` classes as PHP objects.
//!
//! Upstream: symfony/serializer Tests/Normalizer/TranslatableNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_serializer::normalizer::{NormalizerInterface, TranslatableNormalizer};

/// `class TestMessage implements TranslatableInterface`.
#[derive(Debug)]
struct TestMessage;

impl PhpObject for TestMessage {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Serializer\\Tests\\Normalizer\\TestMessage"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Contracts\\Translation\\TranslatableInterface"
    }

    /// `trans($translator, $locale)`: `'key_'.($locale ?? 'null')`.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "trans").then(|| {
            let locale = match arguments.get(1) {
                Some(Value::String(locale)) => locale.to_string_lossy().into_owned(),
                _ => "null".to_owned(),
            };
            Ok(Value::from(format!("key_{locale}")))
        })
    }
}

/// `class IdentityTranslator implements TranslatorInterface`.
#[derive(Debug)]
struct IdentityTranslator;

impl PhpObject for IdentityTranslator {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Serializer\\Tests\\Normalizer\\IdentityTranslator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Contracts\\Translation\\TranslatorInterface"
    }
}

fn translator() -> Object {
    Arc::new(IdentityTranslator)
}

fn message() -> Value {
    Value::new_object(TestMessage)
}

fn normalize(normalizer: &TranslatableNormalizer, context: &PhpArray) -> Value {
    normalizer.normalize(&message(), None, context).unwrap()
}

#[test]
fn testSupportsNormalization() {
    let normalizer = TranslatableNormalizer::new(translator(), &PhpArray::new());
    let supports = |data: &Value| {
        normalizer
            .supports_normalization(data, None, &PhpArray::new())
            .unwrap()
    };
    assert!(supports(&message()));
    assert!(!supports(&StdClass::object(PhpArray::new())));
}

#[test]
fn testNormalize() {
    let normalizer = TranslatableNormalizer::new(translator(), &PhpArray::new());

    assert_eq!(
        normalize(&normalizer, &PhpArray::new()),
        Value::from("key_null")
    );
    assert_eq!(
        normalize(
            &normalizer,
            &php_array!["translatable_normalization_locale" => "fr"]
        ),
        Value::from("key_fr")
    );
    assert_eq!(
        normalize(
            &normalizer,
            &php_array!["translatable_normalization_locale" => "en"]
        ),
        Value::from("key_en")
    );
}

#[test]
fn testNormalizeWithNormalizationLocalePassedInConstructor() {
    let normalizer = TranslatableNormalizer::new(
        translator(),
        &php_array!["translatable_normalization_locale" => "es"],
    );

    assert_eq!(
        normalize(&normalizer, &PhpArray::new()),
        Value::from("key_es")
    );
    assert_eq!(
        normalize(
            &normalizer,
            &php_array!["translatable_normalization_locale" => "fr"]
        ),
        Value::from("key_fr")
    );
    assert_eq!(
        normalize(
            &normalizer,
            &php_array!["translatable_normalization_locale" => "en"]
        ),
        Value::from("key_en")
    );
}
