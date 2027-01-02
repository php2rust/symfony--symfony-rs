//! MessageFormatterTest.php at symfony/translation v8.2.3. Names, data
//! sets and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Formatter/MessageFormatterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_translation::{MessageFormatter, MessageFormatterInterface};

#[test]
fn testFormat() {
    let parameters = |key: &str| {
        let mut p = PhpArray::new();
        p.insert(key, Value::Int(5));
        p
    };
    for (expected, message, parameters) in [
        ("There is one apple", "There is one apple", PhpArray::new()),
        (
            "There are 5 apples",
            "There are %count% apples",
            parameters("%count%"),
        ),
        (
            "There are 5 apples",
            "There are {{count}} apples",
            parameters("{{count}}"),
        ),
    ] {
        let formatted = MessageFormatter::default()
            .format(message.as_bytes(), "en", &parameters)
            .expect("format");
        assert_eq!(formatted.as_bytes(), expected.as_bytes());
    }
}
