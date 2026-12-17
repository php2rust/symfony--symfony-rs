//! Upstream: symfony/esendex-notifier Tests/EsendexOptionsTest.php

use php_value::{PhpArray, Value};
use symfony_esendex_notifier::EsendexOptions;
use symfony_notifier::message::MessageOptionsInterface;

#[test]
fn testEsendexOptions() {
    let esendex_options = EsendexOptions::default().account_reference("test_account_reference");

    let expected =
        PhpArray::from_iter([("accountreference", Value::from("test_account_reference"))]);
    assert!(Value::Array(expected).identical(&Value::Array(esendex_options.to_array())));
}
