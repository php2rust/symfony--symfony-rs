//! Port of symfony/json-streamer Tests/Read/InstantiatorTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Read/InstantiatorTest.php

use php_value::Value;
use symfony_json_streamer::read::Instantiator;

use crate::declared::{assert_equals, model, new, set};

const UNEXPECTED_VALUE: &str =
    "Symfony\\Component\\JsonStreamer\\Exception\\UnexpectedValueException";

#[test]
fn testInstantiate() {
    let class = model("ClassicDummy");
    let expected = new(&class, &[]);
    set(&expected, "id", 100);
    set(&expected, "name", "dummy");
    let properties = vec![
        ("id".to_owned(), Value::Int(100)),
        ("name".to_owned(), Value::string("dummy")),
    ];
    let actual = Instantiator::instantiate(&class, properties).unwrap();
    assert_equals(&Value::Object(expected), &Value::Object(actual));
}

#[test]
fn testThrowOnInvalidProperty() {
    let class = model("ClassicDummy");
    new(&class, &[]);
    let error = Instantiator::instantiate(
        &class,
        vec![(
            "id".to_owned(),
            Value::Array(php_value::PhpArray::list([
                Value::string("an"),
                Value::string("array"),
            ])),
        )],
    )
    .unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
    assert_eq!(
        format!("Cannot assign array to property {class}::$id of type int"),
        error.message()
    );
}
