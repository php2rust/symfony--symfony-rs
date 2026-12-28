//! Upstream: symfony/notifier Tests/Recipient/RecipientTest.php

use php2rs_rustfony_notifier::recipient::Recipient;
use rstest::rstest;

#[test]
fn testCannotBeConstructedWithoutEmailAndWithoutPhone() {
    let error = Recipient::new("", "").expect_err("InvalidArgumentException");
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
}

#[rstest]
#[case::email_and_phone("test@test.de", "+0815")]
#[case::email_only("test@test.de", "")]
#[case::phone_only("", "+0815")]
fn testCanBeConstructed(#[case] email: &str, #[case] phone: &str) {
    let recipient = Recipient::new(email, phone).expect("recipient");

    assert_eq!(email, recipient.get_email());
    assert_eq!(phone, recipient.get_phone());
}

#[test]
fn testEmailAndPhoneAreNotImmutable() {
    let recipient = Recipient::new("test@test.de", "+0815").expect("recipient");

    assert_eq!("test@test.de", recipient.get_email());
    assert_eq!("+0815", recipient.get_phone());

    recipient.set_email("test@test.com");
    recipient.set_phone("+49815");

    assert_eq!("test@test.com", recipient.get_email());
    assert_eq!("+49815", recipient.get_phone());
}
