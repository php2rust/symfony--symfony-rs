//! Upstream: symfony/ntfy-notifier Tests/NtfyOptionsTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_ntfy_notifier::NtfyOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

fn action(action: &str, label: &str, url: &str) -> PhpArray {
    PhpArray::from_iter([
        ("action", Value::from(action)),
        ("label", Value::from(label)),
        ("url", Value::from(url)),
    ])
}

#[test]
fn testNtfyOptions() {
    let delay = DateTimeImmutable::new("now", None)
        .unwrap()
        .modify("+1 minute")
        .unwrap();
    let ntfy_options = NtfyOptions::default()
        .set_message("test message")
        .set_title("message title")
        .set_priority(NtfyOptions::PRIORITY_URGENT)
        .set_tags(PhpArray::list([Value::from("tag1"), Value::from("tag2")]))
        .add_tag("tag3")
        .set_delay(&delay)
        .unwrap()
        .set_actions(PhpArray::list([Value::Array(action(
            "view",
            "View",
            "https://test.com",
        ))]))
        .add_action(action("http", "Open", "https://test2.com"))
        .set_click("https://test3.com")
        .set_attachment("https://filesrv.lan/space.jpg")
        .set_filename("diskspace.jpg")
        .set_email("me@mail.com")
        .set_cache(false)
        .set_firebase(false);

    assert_same_array(
        PhpArray::from_iter([
            ("message", Value::from("test message")),
            ("title", Value::from("message title")),
            ("priority", Value::Int(NtfyOptions::PRIORITY_URGENT)),
            (
                "tags",
                Value::Array(PhpArray::list([
                    Value::from("tag1"),
                    Value::from("tag2"),
                    Value::from("tag3"),
                ])),
            ),
            ("delay", Value::from(delay.get_timestamp().to_string())),
            (
                "actions",
                Value::Array(PhpArray::list([
                    Value::Array(action("view", "View", "https://test.com")),
                    Value::Array(action("http", "Open", "https://test2.com")),
                ])),
            ),
            ("click", Value::from("https://test3.com")),
            ("attach", Value::from("https://filesrv.lan/space.jpg")),
            ("filename", Value::from("diskspace.jpg")),
            ("email", Value::from("me@mail.com")),
            ("cache", Value::from("no")),
            ("firebase", Value::from("no")),
        ]),
        ntfy_options.to_array(),
    );
}
