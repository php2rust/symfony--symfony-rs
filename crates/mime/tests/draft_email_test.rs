//! DraftEmailTest.php at symfony/mime v8.2.2.
//!
//! Upstream: symfony/mime Tests/DraftEmailTest.php

use php2rs_rustfony_mime::Email;

fn draft_with_text() -> Email {
    let mut email = Email::draft(None, None).unwrap();
    email.text(Some("some text".into()), "utf-8").unwrap();
    email
}

#[test]
fn testCanHaveJustBody() {
    let email = String::from_utf8(draft_with_text().to_string().unwrap()).unwrap();

    assert!(email.contains("some text"), "{email}");
    assert!(email.contains("MIME-Version: 1.0"), "{email}");
    assert!(email.contains("X-Unsent: 1"), "{email}");
}

#[test]
fn testBccIsRemoved() {
    let mut email = draft_with_text();
    email.bcc(["sam@example.com"]).unwrap();
    let email = String::from_utf8(email.to_string().unwrap()).unwrap();

    assert!(!email.contains("sam@example.com"), "{email}");
}

#[test]
fn testMustHaveBody() {
    let error = Email::draft(None, None).unwrap().to_string().unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\LogicException"));
}

#[test]
fn testEnsureValidityAlwaysFails() {
    let mut email = Email::draft(None, None).unwrap();
    email
        .to(["alice@example.com"])
        .unwrap()
        .from(["webmaster@example.com"])
        .unwrap()
        .text(Some("some text".into()), "utf-8")
        .unwrap();

    let error = email.ensure_validity().unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\LogicException"));
}
