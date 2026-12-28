//! Upstream: symfony/facebook-page-notifier Tests/FacebookPageOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_facebook_page_notifier::FacebookPageOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testGetRecipientIdIsAlwaysNull() {
    assert_eq!(None, FacebookPageOptions::default().recipient_id());
    assert_eq!(
        None,
        FacebookPageOptions::default()
            .link("https://example.com")
            .recipient_id()
    );
}

#[test]
fn testLink() {
    let options = FacebookPageOptions::default().link("https://example.com/article");

    assert_eq!(Some("https://example.com/article"), options.get_link());
    assert_same_array(
        PhpArray::from_iter([("link", Value::from("https://example.com/article"))]),
        options.to_array(),
    );
}

#[test]
fn testToArrayOmitsEmptyLink() {
    assert_same_array(PhpArray::new(), FacebookPageOptions::default().to_array());
}
