//! Port of Symfony\Component\Notifier\Bridge\AmazonSns\Tests\AmazonSnsOptionsTest.php.
//!
//! Upstream: symfony/amazon-sns-notifier Tests/AmazonSnsOptionsTest.php

use php_value::{PhpArray, Value};
use symfony_amazon_sns_notifier::AmazonSnsOptions;
use symfony_notifier::message::MessageOptionsInterface;

#[test]
fn testGetRecipientId() {
    let options = AmazonSnsOptions::new("my-topic", PhpArray::new());
    assert_eq!(Some("my-topic".to_owned()), options.recipient_id());
}

#[test]
fn testToArray() {
    let options = AmazonSnsOptions::new("my-topic", PhpArray::new()).subject("value");
    let mut expected = PhpArray::new();
    expected.insert("Subject", Value::from("value"));
    assert_eq!(expected, options.to_array());
}
