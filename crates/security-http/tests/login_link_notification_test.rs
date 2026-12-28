//! `LoginLinkNotification`, replayed from
//! `tests/data/login_link_notification.json`
//! (`oracle/recorders/security_http_login_link_notification.php`,
//! `scripts/record.sh security-http-login-link-notification`): the SMS
//! text for links that expire after a number of seconds, and the parts of
//! the `NotificationEmail` (recipient, subject, content, action). The
//! e-mail factory here records the parts and makes a plain `Email`.
//! Then the port of `Tests/LoginLink/LoginLinkNotificationTest.php`.
//!
//! Upstream: symfony/security-http Tests/LoginLink/LoginLinkNotificationTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_rustfony_security_http::login_link::LoginLinkDetails;
use php2rs_rustfony_security_http::login_link::login_link_notification::{
    self, NotificationEmailParts,
};
use rstest::{fixture, rstest};
use serde_json::Value as Json;
use symfony_clock::Clock;
use symfony_clock::test::{ClockSensitiveGuard, ClockSensitiveTrait};
use symfony_mime::Email;
use symfony_notifier::notification::SharedNotification;
use symfony_notifier::recipient::Recipient;

/// The e-mail parts: to, subject, content, action text and URL.
type Parts = Vec<(String, String, String, String, String)>;

#[fixture]
fn data() -> Json {
    serde_json::from_str(include_str!("data/login_link_notification.json")).unwrap()
}

/// A login link to `url` that expires `seconds` from now.
fn notification(url: &str, seconds: i64, subject: &str) -> SharedNotification {
    let expires_at = DateTimeImmutable::from_timestamp(
        Clock::get().now().get_timestamp() + seconds,
        0,
        TimeZone::Offset(0),
    );
    login_link_notification::new(LoginLinkDetails::new(url, expires_at), subject, &[])
}

/// `self::mockTime()`: at the present time, because the tests that run at
/// the same time use the same global clock.
fn freeze() -> ClockSensitiveGuard {
    let guard = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time(true).unwrap();
    guard
}

fn recipient() -> Recipient {
    Recipient::new("ryan@example.com", "+15551234567").unwrap()
}

/// The recorded SMS cases, by index.
#[rstest]
#[case::in_30_s(0)]
#[case::in_59_s(1)]
#[case::in_60_s(2)]
#[case::in_61_s(3)]
#[case::in_119_s(4)]
#[case::in_600_s(5)]
#[case::in_3599_s(6)]
#[case::in_3600_s(7)]
#[case::in_3601_s(8)]
#[case::in_7199_s(9)]
#[case::in_7200_s(10)]
#[case::in_86400_s(11)]
#[case::expired_30_s_ago(12)]
#[case::expired_90_s_ago(13)]
fn test_sms_message(data: Json, #[case] index: usize) {
    let _clock = freeze();
    let url = data["url"].as_str().unwrap();
    let case = &data["sms"][index];
    let notification = notification(url, case["seconds"].as_i64().unwrap(), "Welcome!");
    let message = notification
        .hooks()
        .unwrap()
        .as_sms_message(&notification, &recipient(), None)
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(case["subject"].as_str().unwrap(), message.subject());
}

/// The parts `asEmailMessage()` gives the `NotificationEmail`, and the
/// `LogicException` without twig-bridge. (One test: the factory is
/// global.)
#[rstest]
fn test_email_message(data: Json) {
    let _clock = freeze();
    let url = data["url"].as_str().unwrap();
    let without = notification(url, 600, "Sign in!");
    let error = without
        .hooks()
        .unwrap()
        .as_email_message(&without, &recipient(), None)
        .unwrap()
        .unwrap_err();
    assert_eq!(
        "The \"Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkNotification::asEmailMessage()\" method requires symfony/twig-bridge. Try running \"composer require symfony/twig-bridge\".",
        error.to_string()
    );

    let seen: Arc<Mutex<Parts>> = Arc::default();
    let record = Arc::clone(&seen);
    login_link_notification::use_notification_email(Arc::new(
        move |parts: &NotificationEmailParts<'_>| {
            record.lock().unwrap_or_else(PoisonError::into_inner).push((
                parts.to.to_owned(),
                parts.subject.to_owned(),
                parts.content.to_owned(),
                parts.action_text.to_owned(),
                parts.action_url.to_owned(),
            ));
            Ok(Email::new(None, None))
        },
    ));

    let mut expected = Parts::new();
    for case in data["email"].as_array().unwrap() {
        let notification = notification(url, case["seconds"].as_i64().unwrap(), "Sign in!");
        let content = case["content"].as_str().unwrap();
        if !content.is_empty() {
            notification.content(content);
        }
        notification
            .hooks()
            .unwrap()
            .as_email_message(&notification, &recipient(), None)
            .unwrap()
            .unwrap()
            .unwrap();
        expected.push((
            case["to"][0].as_str().unwrap().to_owned(),
            case["subject"].as_str().unwrap().to_owned(),
            case["context_content"].as_str().unwrap().to_owned(),
            case["action_text"].as_str().unwrap().to_owned(),
            case["action_url"].as_str().unwrap().to_owned(),
        ));
    }
    assert_eq!(
        expected,
        *seen.lock().unwrap_or_else(PoisonError::into_inner)
    );
}

/// `testSmsMessageTellsWhenTheLinkExpires` of
/// `Tests/LoginLink/LoginLinkNotificationTest.php`.
#[rstest]
#[case::seconds_30(30, "0 minutes")]
#[case::seconds_60(60, "1 minute")]
#[case::seconds_90(90, "1 minute")]
#[case::seconds_600(600, "10 minutes")]
#[case::seconds_3600(3600, "1 hour")]
#[case::seconds_7200(7200, "2 hours")]
fn testSmsMessageTellsWhenTheLinkExpires(#[case] lifetime: i64, #[case] expires_in: &str) {
    let _clock = freeze();
    let notification = notification("https://example.com/login/verify", lifetime, "Sign in");

    let message = notification
        .hooks()
        .unwrap()
        .as_sms_message(
            &notification,
            &Recipient::new("", "+33612345678").unwrap(),
            None,
        )
        .unwrap()
        .unwrap()
        .unwrap();

    assert_eq!(
        format!(
            "Click on the link to confirm you want to sign in. This link will expire in {expires_in}. https://example.com/login/verify"
        ),
        message.subject()
    );
}
