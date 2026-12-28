//! Upstream: symfony/linked-in-notifier Tests/LinkedInOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_linked_in_notifier::LinkedInOptions;
use php2rs_rustfony_linked_in_notifier::share::{
    AuthorShare, LifecycleStateShare, ShareContentShare, VisibilityShare,
};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::notification::Notification;
use symfony_notifier::test::assert_same_array;

fn arr<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Array(PhpArray::from_iter(entries))
}

/// The share content, visibility and lifecycle state of a text.
fn text_share(text: &str) -> [(&'static str, Value); 3] {
    [
        (
            "specificContent",
            arr([(
                "com.linkedin.ugc.ShareContent",
                arr([
                    (
                        "shareCommentary",
                        arr([
                            ("attributes", Value::Array(PhpArray::new())),
                            ("text", Value::from(text)),
                        ]),
                    ),
                    ("shareMediaCategory", Value::from("NONE")),
                ]),
            )]),
        ),
        (
            "visibility",
            arr([(
                "com.linkedin.ugc.MemberNetworkVisibility",
                Value::from("PUBLIC"),
            )]),
        ),
        ("lifecycleState", Value::from("PUBLISHED")),
    ]
}

#[test]
fn testLinkedInOptions() {
    let options = LinkedInOptions::new(PhpArray::from_iter([
        ("contentCertificationRecord", Value::from("test_record")),
        ("firstPublishedAt", Value::from(1_234_567_890)),
    ]));

    assert_same_array(
        PhpArray::from_iter([
            ("contentCertificationRecord", Value::from("test_record")),
            ("firstPublishedAt", Value::from(1_234_567_890)),
        ]),
        options.to_array(),
    );

    assert_eq!(None, options.recipient_id());
}

#[test]
fn testLinkedInOptionsWithAllMethods() {
    let author = AuthorShare::new("123456", AuthorShare::PERSON);
    let lifecycle_state = LifecycleStateShare::new("PUBLISHED").unwrap();
    let visibility = VisibilityShare::default();
    let specific_content = ShareContentShare::from_text("Test content");

    let options = LinkedInOptions::default()
        .content_certification_record("cert_record")
        .first_published_at(1_234_567_890)
        .lifecycle_state(&lifecycle_state)
        .origin("https://example.com")
        .ugc_origin("urn:li:origin:123")
        .version_tag("v1.0")
        .specific_content(&specific_content)
        .author(&author)
        .visibility(&visibility);

    let [specific, visible, _] = text_share("Test content");
    let expected = PhpArray::from_iter([
        ("contentCertificationRecord", Value::from("cert_record")),
        ("firstPublishedAt", Value::from(1_234_567_890)),
        ("lifecycleState", Value::from("PUBLISHED")),
        ("origin", Value::from("https://example.com")),
        ("ugcOrigin", Value::from("urn:li:origin:123")),
        ("versionTag", Value::from("v1.0")),
        specific,
        ("author", Value::from("urn:li:person:123456")),
        visible,
    ]);

    assert_same_array(expected, options.to_array());
    assert_eq!(
        Some("urn:li:person:123456".to_owned()),
        options.get_author()
    );
}

#[test]
fn testFromNotification() {
    let notification = Notification::new("Test Subject", &[]);
    notification.content("Test Content");

    let options = LinkedInOptions::from_notification(&notification);

    assert_same_array(
        PhpArray::from_iter(text_share("Test Content")),
        options.to_array(),
    );
}

#[test]
fn testFromNotificationWithoutContent() {
    let notification = Notification::new("Test Subject Only", &[]);

    let options = LinkedInOptions::from_notification(&notification);

    assert_same_array(
        PhpArray::from_iter(text_share("Test Subject Only")),
        options.to_array(),
    );
}

#[test]
fn testOptionsChaining() {
    let options = LinkedInOptions::default();

    // The by-value builder returns the same options it was given.
    let result = options
        .content_certification_record("record")
        .first_published_at(1_234_567_890);

    assert_same_array(
        PhpArray::from_iter([
            ("contentCertificationRecord", Value::from("record")),
            ("firstPublishedAt", Value::from(1_234_567_890)),
        ]),
        result.to_array(),
    );
}
