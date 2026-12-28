//! Upstream: symfony/firebase-notifier Tests/FirebaseOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_firebase_notifier::FirebaseOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

fn pair(key: &str) -> PhpArray {
    PhpArray::from_iter([(key, Value::from("value"))])
}

/// `['data' => $data, 'topic' => 'news']`.
fn news(data: PhpArray) -> PhpArray {
    PhpArray::from_iter([("data", Value::Array(data)), ("topic", Value::from("news"))])
}

fn data_options() -> PhpArray {
    PhpArray::from_iter([("data", Value::Array(pair("key")))])
}

#[test]
fn testDataInOptionsIsKept() {
    let options = FirebaseOptions::new("news", data_options(), PhpArray::new());

    assert_same_array(news(pair("key")), options.to_array());
}

#[test]
fn testDataArgumentWinsOverDataInOptions() {
    let options = FirebaseOptions::new("news", data_options(), pair("other"));

    assert_same_array(news(pair("other")), options.to_array());
}

#[test]
fn testDataDefaultsToAnEmptyArray() {
    let options = FirebaseOptions::new("news", PhpArray::new(), PhpArray::new());

    assert_same_array(news(PhpArray::new()), options.to_array());
}
