//! MaxDepthTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/MaxDepthTestTrait.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{Object, Value, php_array};
use php2rs_rustfony_serializer::Component;
use php2rs_rustfony_serializer::php::Callback;

use crate::declared::{self, assert_equals};
use crate::normalizer::support::normalize;

fn set(object: &Object, name: &str, value: impl Into<Value>) {
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        object,
        name,
        value.into(),
    )
    .unwrap();
}

/// Four `MaxDepthDummy` objects, each the child of the one before.
pub fn levels() -> Object {
    let class = declared::fixture("Attributes\\MaxDepthDummy");
    let levels: Vec<Object> = (1..=4)
        .map(|i| {
            let level = declared::new(&class, &[]);
            set(&level, "bar", format!("level{i}"));
            level
        })
        .collect();
    for pair in levels.windows(2) {
        set(&pair[0], "child", Value::Object(pair[1].clone()));
    }
    levels[0].clone()
}

pub fn test_max_depth(normalizer: &Component) {
    let result = normalize(
        normalizer,
        &Value::Object(levels()),
        None,
        &php_array!["enable_max_depth" => true],
    )
    .unwrap();
    let expected = php_array![
        "bar" => "level1",
        "child" => php_array![
            "bar" => "level2",
            "child" => php_array![
                "bar" => "level3",
                "child" => php_array!["child" => Value::Null],
            ],
            "foo" => Value::Null,
        ],
        "foo" => Value::Null,
    ];
    assert_equals(expected, &result);
}

pub fn test_max_depth_with_subclass_inheriting_metadata(normalizer: &Component) {
    let level1 = declared::new(
        &declared::fixture("Attributes\\MaxDepthRecursiveDummy"),
        &[],
    );
    set(&level1, "name", "level1");
    let level2 = declared::new(
        &declared::fixture("Attributes\\MaxDepthRecursiveDummyProxy"),
        &[],
    );
    set(&level2, "name", "level2");
    set(&level1, "linked", Value::Object(level2.clone()));
    let level3 = declared::new(
        &declared::fixture("Attributes\\MaxDepthRecursiveDummy"),
        &[],
    );
    set(&level3, "name", "level3");
    set(&level2, "linked", Value::Object(level3));

    let result = normalize(
        normalizer,
        &Value::Object(level1),
        None,
        &php_array!["enable_max_depth" => true],
    )
    .unwrap();
    assert_equals(
        php_array!["name" => "level1", "linked" => php_array!["name" => "level2"]],
        &result,
    );
}

pub fn test_max_depth_handler(normalizer: &Component) {
    let handler_called = Arc::new(AtomicBool::new(false));
    let called = handler_called.clone();
    let max_depth_handler = Callback::object(move |args| {
        if args[2] == Value::from("foo") {
            return Ok(Value::Null);
        }
        assert_eq!(Value::from("level4"), args[0]);
        assert_eq!(
            declared::fixture("Attributes\\MaxDepthDummy"),
            args[1].as_object().unwrap().class()
        );
        assert_eq!(Value::from("bar"), args[2]);
        assert_eq!(Value::from("test"), args[3]);
        assert!(
            args[4]
                .as_array()
                .unwrap()
                .contains_key(&"enable_max_depth".into())
        );
        called.store(true, Ordering::SeqCst);
        Ok(Value::from("handler"))
    });
    normalize(
        normalizer,
        &Value::Object(levels()),
        Some("test"),
        &php_array!["enable_max_depth" => true, "max_depth_handler" => max_depth_handler],
    )
    .unwrap();
    assert!(handler_called.load(Ordering::SeqCst));
}
