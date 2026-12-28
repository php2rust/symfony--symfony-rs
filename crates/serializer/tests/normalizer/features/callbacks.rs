//! CallbacksTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/CallbacksTestTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::Component;
use php2rs_rustfony_serializer::php::Callback;
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};

use super::class;
use crate::declared::{self, assert_equals};
use crate::normalizer::support::{denormalize, normalize};

fn callbacks_object(arguments: &[Value]) -> Value {
    declared::value(&class("CallbacksObject"), arguments)
}

fn date(text: &str) -> Value {
    Value::new_object(DateTimeImmutable::new(text, None).unwrap())
}

/// `function (array $bars) { foreach ($bars as $bar) $result .= $bar->bar; }`
fn collect_bars(args: &[Value]) -> Result<Value, php2rs_compatibility_tools::value::Thrown> {
    let mut result = php2rs_compatibility_tools::value::PhpString::from("");
    for bar in args[0].as_array().expect("an array").values() {
        let bar = php2rs_compatibility_tools::value::reflection::engine::read_property(
            bar.as_object().unwrap(),
            "bar",
        )?;
        result = php2rs_compatibility_tools::value::ops::concat(&Value::String(result), &bar)?
            .as_string()
            .cloned()
            .unwrap();
    }
    Ok(Value::String(result))
}

/// `static fn (array $bars) => \count($bars)`
#[expect(clippy::unnecessary_wraps, reason = "a PHP callable returns a Result")]
fn count_bars(args: &[Value]) -> Result<Value, php2rs_compatibility_tools::value::Thrown> {
    Ok(Value::Int(
        i64::try_from(args[0].as_array().expect("an array").len()).unwrap(),
    ))
}

/// `provideNormalizeCallbacks()`: callbacks, value of `bar`, result.
pub fn provide_normalize_callbacks() -> Vec<(PhpArray, Value, PhpArray)> {
    vec![
        // 'Change a string'
        (
            php_array!["bar" => Callback::object(|args| {
                assert_equals("baz", &args[0]);
                Ok(Value::from("baz"))
            })],
            Value::from("baz"),
            php_array!["bar" => "baz", "foo" => Value::Null],
        ),
        // 'Null an item'
        (
            php_array!["bar" => Callback::object(|args| {
                assert_eq!(Value::from("baz"), args[0]);
                assert!(args[1].as_object().unwrap().instance_of(&class("CallbacksObject"))
                    || args[1].as_object().unwrap().class() == class("CallbacksObject"));
                assert_eq!(Value::from("bar"), args[2]);
                assert_eq!(Value::from("any"), args[3]);
                assert!(args[4].as_array().unwrap().contains_key(&"circular_reference_limit_counters".into()));
                Ok(Value::Null)
            })],
            Value::from("baz"),
            php_array!["bar" => Value::Null, "foo" => Value::Null],
        ),
        // 'Format a date'
        (
            php_array!["bar" => Callback::object(|args| {
                let date = args[0].as_object().unwrap().downcast_ref::<DateTimeImmutable>().expect("a \\DateTimeImmutable");
                Ok(Value::from(date.format("d-m-Y H:i:s")))
            })],
            date("2011-09-10 06:30:00"),
            php_array!["bar" => "10-09-2011 06:30:00", "foo" => Value::Null],
        ),
        // 'Collect a property'
        (
            php_array!["bar" => Callback::object(collect_bars)],
            Value::Array(php_array![
                callbacks_object(&["baz".into()]),
                callbacks_object(&["quux".into()])
            ]),
            php_array!["bar" => "bazquux", "foo" => Value::Null],
        ),
        // 'Count a property'
        (
            php_array!["bar" => Callback::object(count_bars)],
            Value::Array(php_array![callbacks_object(&[]), callbacks_object(&[])]),
            php_array!["bar" => 2, "foo" => Value::Null],
        ),
    ]
}

/// `provideDenormalizeCallbacks()`: callbacks, value of `bar`, result.
pub fn provide_denormalize_callbacks() -> Vec<(PhpArray, Value, Value)> {
    vec![
        // 'Change a string'
        (
            php_array!["bar" => Callback::object(|args| {
                assert_equals("bar", &args[0]);
                Ok(args[0].clone())
            })],
            Value::from("bar"),
            callbacks_object(&["bar".into()]),
        ),
        // 'Null an item'
        (
            php_array!["bar" => Callback::object(|args| {
                assert_eq!(Value::from("baz"), args[0]);
                let object = match &args[1] {
                    Value::Object(o) => o.class().to_owned(),
                    Value::String(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
                    other => panic!("{other:?}"),
                };
                assert!(php2rs_rustfony_serializer::php::is_a(&object, &class("CallbacksObject")));
                assert_eq!(Value::from("bar"), args[2]);
                assert_eq!(Value::from("any"), args[3]);
                assert!(args[4].as_array().is_some());
                Ok(Value::Null)
            })],
            Value::from("baz"),
            callbacks_object(&[Value::Null]),
        ),
        // 'Format a date'
        (
            php_array!["bar" => Callback::object(|args| {
                let text = args[0].as_string().expect("a string");
                let text = String::from_utf8_lossy(text.as_bytes()).into_owned();
                Ok(DateTimeImmutable::create_from_format("d-m-Y H:i:s", &text, None)
                    .map_or(Value::Bool(false), Value::new_object))
            })],
            Value::from("10-09-2011 06:30:00"),
            callbacks_object(&[date("2011-09-10 06:30:00")]),
        ),
        // 'Collect a property'
        (
            php_array!["bar" => Callback::object(collect_bars)],
            Value::Array(php_array![
                callbacks_object(&["baz".into()]),
                callbacks_object(&["quux".into()])
            ]),
            callbacks_object(&["bazquux".into()]),
        ),
        // 'Count a property'
        (
            php_array!["bar" => Callback::object(count_bars)],
            Value::Array(php_array![callbacks_object(&[]), callbacks_object(&[])]),
            callbacks_object(&[2.into()]),
        ),
    ]
}

/// `providerDenormalizeCallbacksWithTypedProperty()`.
pub fn provider_denormalize_callbacks_with_typed_property() -> Vec<(PhpArray, Value, Value)> {
    vec![
        // 'Change a typed string'
        (
            php_array!["foo" => Callback::object(|args| {
                assert_equals("foo", &args[0]);
                Ok(args[0].clone())
            })],
            Value::from("foo"),
            callbacks_object(&[Value::Null, "foo".into()]),
        ),
        // 'Null an typed item'
        (
            php_array!["foo" => Callback::object(|args| {
                assert_eq!(Value::from("fool"), args[0]);
                assert_eq!(Value::from("foo"), args[2]);
                assert_eq!(Value::from("any"), args[3]);
                assert!(args[4].as_array().is_some());
                Ok(Value::Null)
            })],
            Value::from("fool"),
            callbacks_object(&[Value::Null, Value::Null]),
        ),
    ]
}

/// `new class extends CallbacksObject { public function __construct() {} }`
fn callbacks_object_without_constructor_arguments() -> String {
    use php2rs_compatibility_tools::value::reflection::ClassInfo;
    let parent = declared::def(&class("CallbacksObject"));
    let name = declared::anonymous(
        "/work/upstream/symfony/serializer/Tests/Normalizer/Features/CallbacksTestTrait.php",
        43,
    );
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let info = ClassInfo::new(&name)
            .extends(&parent.info)
            .method(declared::signature(&name, "__construct()"));
        declared::define(
            info,
            &[("__construct", |_, _| Ok(Value::Null))],
            php2rs_rustfony_serializer::php::attribute::ClassAttributes::default(),
        );
    }
    name
}

pub fn test_normalize_callbacks(normalizer: &Component, case: (PhpArray, Value, PhpArray)) {
    let (callbacks, value_bar, result) = case;
    let obj = declared::new(&class("CallbacksObject"), &[]);
    php2rs_compatibility_tools::value::reflection::engine::write_property(&obj, "bar", value_bar)
        .unwrap();
    assert_eq!(
        Value::Array(result),
        normalize(
            normalizer,
            &Value::Object(obj),
            Some("any"),
            &php_array!["callbacks" => callbacks]
        )
        .unwrap()
    );
}

pub fn test_normalize_callbacks_with_no_constructor_argument(
    normalizer: &Component,
    case: (PhpArray, Value, PhpArray),
) {
    let (callbacks, value_bar, result) = case;
    let obj = declared::new(&callbacks_object_without_constructor_arguments(), &[]);
    php2rs_compatibility_tools::value::reflection::engine::write_property(&obj, "bar", value_bar)
        .unwrap();
    assert_eq!(
        Value::Array(result),
        normalize(
            normalizer,
            &Value::Object(obj),
            Some("any"),
            &php_array!["callbacks" => callbacks]
        )
        .unwrap()
    );
}

pub fn test_denormalize_callbacks(normalizer: &Component, case: (PhpArray, Value, Value)) {
    let (callbacks, value_bar, result) = case;
    let obj = denormalize(
        normalizer,
        php_array!["bar" => value_bar],
        &class("CallbacksObject"),
        Some("any"),
        &php_array!["callbacks" => callbacks],
    )
    .unwrap();
    assert_eq!(class("CallbacksObject"), obj.as_object().unwrap().class());
    assert_equals(result, &obj);
}

pub fn test_denormalize_callbacks_with_typed_property(
    normalizer: &Component,
    case: (PhpArray, Value, Value),
) {
    let (callbacks, value_bar, result) = case;
    let obj = denormalize(
        normalizer,
        php_array!["foo" => value_bar],
        &class("CallbacksObject"),
        Some("any"),
        &php_array!["callbacks" => callbacks],
    )
    .unwrap();
    assert_eq!(class("CallbacksObject"), obj.as_object().unwrap().class());
    assert_equals(result, &obj);
}

pub fn test_denormalize_callbacks_with_no_constructor_argument(
    normalizer: &Component,
    case: (PhpArray, Value, Value),
) {
    let (callbacks, value_bar, result) = case;
    let class_name = callbacks_object_without_constructor_arguments();
    let obj = denormalize(
        normalizer,
        php_array!["foo" => value_bar],
        &class_name,
        Some("any"),
        &php_array!["callbacks" => callbacks],
    )
    .unwrap();
    assert_eq!(class_name, obj.as_object().unwrap().class());
    assert_equals(
        declared::call(result.as_object().unwrap(), "getBar", &[]),
        &declared::call(obj.as_object().unwrap(), "getBar", &[]),
    );
}

/// `getCallbackPropertyTypeExtractor()`.
pub fn get_callback_property_type_extractor() -> Arc<PropertyInfoExtractor> {
    let reflection = Arc::new(ReflectionExtractor::default());
    let php_doc = Arc::new(PhpDocExtractor::default());
    // PhpDocExtractor lists no properties and answers no access question,
    // and ReflectionExtractor gives no descriptions: PHP's loops skip to
    // the extractor that answers.
    Arc::new(PropertyInfoExtractor::new(
        vec![reflection.clone()],
        vec![reflection.clone(), php_doc.clone()],
        vec![php_doc],
        vec![reflection.clone()],
        vec![reflection],
    ))
}
