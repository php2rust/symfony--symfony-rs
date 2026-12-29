//! Upstream: symfony/joli-notif-notifier Tests/JoliNotifOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_joli_notif_notifier::JoliNotifOptions;
use symfony_notifier::message::MessageOptionsInterface as _;

#[test]
fn testToArray() {
    let joli_options = JoliNotifOptions::default()
        .set_icon_path("/sample/icon/path")
        .set_extra_option("subtitle", "This is a subtitle")
        .set_extra_option("sound", "Frog");

    let extra_options = PhpArray::from_iter([
        ("subtitle", Value::from("This is a subtitle")),
        ("sound", Value::from("Frog")),
    ]);
    assert_eq!(
        PhpArray::from_iter([
            ("icon_path", Value::from("/sample/icon/path")),
            ("extra_options", Value::Array(extra_options)),
        ]),
        joli_options.to_array()
    );
}

#[test]
fn testNonExistExtraOption() {
    let error = JoliNotifOptions::default()
        .get_extra_option("non-exist-option")
        .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
}
