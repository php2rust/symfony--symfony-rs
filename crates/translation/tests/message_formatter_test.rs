//! Port of Symfony\Component\Translation\Tests\Formatter\MessageFormatterTest.php.
//!
//! Upstream: symfony/translation Tests/Formatter/MessageFormatterTest.php

use php_value::{PhpArray, Value};
use symfony_translation::{MessageFormatter, MessageFormatterInterface};

#[test]
fn testFormat() {
    // getTransMessages()
    let cases = [
        ("There is one apple", "There is one apple", None),
        (
            "There are 5 apples",
            "There are %count% apples",
            Some("%count%"),
        ),
        (
            "There are 5 apples",
            "There are {{count}} apples",
            Some("{{count}}"),
        ),
    ];
    for (expected, message, key) in cases {
        let mut parameters = PhpArray::new();
        if let Some(key) = key {
            parameters.insert(key, Value::Int(5));
        }
        assert_eq!(
            MessageFormatter::default()
                .format(message.as_bytes(), b"en", &parameters)
                .unwrap()
                .as_bytes(),
            expected.as_bytes()
        );
    }
}
