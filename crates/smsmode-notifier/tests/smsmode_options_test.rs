//! Upstream: symfony/smsmode-notifier Tests/SmsmodeOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_smsmode_notifier::SmsmodeOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testSmsmodeOptions() {
    let smsmode_options = SmsmodeOptions::new(PhpArray::new())
        .ref_client("test_ref_client")
        .sent_date("test_sent_date");

    assert_same_array(
        PhpArray::from_iter([
            ("refClient", Value::from("test_ref_client")),
            ("sentDate", Value::from("test_sent_date")),
        ]),
        smsmode_options.to_array(),
    );
}
