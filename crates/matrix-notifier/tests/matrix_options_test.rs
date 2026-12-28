//! Upstream: symfony/matrix-notifier Tests/MatrixOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_matrix_notifier::MatrixOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testToArray() {
    let options = MatrixOptions::new(PhpArray::from_iter([
        ("recipient_id", Value::from("@testuser:matrix.io")),
        ("msgtype", Value::from("m.text")),
        ("format", Value::from("org.matrix.custom.html")),
    ]));
    assert_same_array(
        PhpArray::from_iter([
            ("recipient_id", Value::from("@testuser:matrix.io")),
            ("msgtype", Value::from("m.text")),
            ("format", Value::from("org.matrix.custom.html")),
        ]),
        options.to_array(),
    );
}

#[test]
fn testGetRecipientId() {
    let options = MatrixOptions::new(PhpArray::from_iter([(
        "recipient_id",
        Value::from("@testuser:matrix.io"),
    )]));
    assert_eq!(
        Some("@testuser:matrix.io".to_owned()),
        options.recipient_id()
    );
}
