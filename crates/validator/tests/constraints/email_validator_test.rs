//! Port of EmailValidatorTest.php. The strict mode tests need the
//! `email-strict` feature (egulias/email-validator).
//!
//! Upstream: symfony/validator Tests/Constraints/EmailValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::email::{Email, EmailOptions, EmailValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| match EmailValidator::new(Email::VALIDATION_MODE_HTML5) {
        Ok(validator) => Arc::new(validator),
        Err(error) => panic!("{error:?}"),
    })
}

fn email(options: EmailOptions) -> Email {
    match Email::new(options) {
        Ok(email) => email,
        Err(error) => panic!("{error:?}"),
    }
}

fn mode(mode: &str) -> EmailOptions {
    EmailOptions {
        mode: Some(mode.to_owned()),
        ..EmailOptions::default()
    }
}

fn with_message(options: EmailOptions) -> EmailOptions {
    EmailOptions {
        message: Some("myMessage".to_owned()),
        ..options
    }
}

/// `EmptyEmailObject`: `__toString()` returns `''`.
#[derive(Debug)]
struct EmptyEmailObject;

impl PhpObject for EmptyEmailObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Validator\\Tests\\Constraints\\EmptyEmailObject"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Stringable")
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(""))
    }
}

fn assert_invalid(email_text: &str, options: EmailOptions, message: &str) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(email_text), &email(options))?;
    test.build_violation(message)
        .set_parameter("{{ value }}", format!("\"{email_text}\"").as_str())
        .set_code(Email::INVALID_FORMAT_ERROR)
        .assert_raised();
    Ok(())
}

fn assert_valid(email_text: &str, options: EmailOptions) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(email_text), &email(options))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testUnknownDefaultModeTriggerException() {
    let Err(error) = EmailValidator::new("Unknown Mode") else {
        panic!("expected an InvalidArgumentException");
    };
    assert!(matches!(error.class, Class::InvalidArgument));
    assert_eq!(
        error.message,
        "The \"defaultMode\" parameter value is not valid."
    );
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &email(EmailOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    assert_valid("", EmailOptions::default())
}

#[test]
fn testObjectEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::new_object(EmptyEmailObject),
        &email(EmailOptions::default()),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &email(EmailOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

/// `getValidEmails()`.
const VALID_EMAILS: [&str; 3] = [
    "fabien@symfony.com",
    "example@example.co.uk",
    "fabien_potencier@example.fr",
];

#[test]
fn testValidEmails() -> Result<(), Error> {
    for email_text in VALID_EMAILS {
        assert_valid(email_text, EmailOptions::default())?;
    }
    Ok(())
}

#[test]
fn testValidEmailsWithNewLine() -> Result<(), Error> {
    for email_text in VALID_EMAILS {
        assert_invalid(
            &format!("{email_text}\n"),
            EmailOptions::default(),
            "This value is not a valid email address.",
        )?;
    }
    Ok(())
}

#[test]
fn testValidNormalizedEmails() -> Result<(), Error> {
    for email_text in [
        "\x20example@example.co.uk\x20",
        "example@example.com\x0B\x0B",
    ] {
        assert_valid(
            email_text,
            EmailOptions {
                normalizer: Some(Normalizer::trim()),
                ..EmailOptions::default()
            },
        )?;
    }
    Ok(())
}

#[test]
fn testValidEmailsHtml5() -> Result<(), Error> {
    for email_text in [
        "fabien@symfony.com",
        "example@example.co.uk",
        "fabien_potencier@example.fr",
        "{}~!@example.com",
    ] {
        assert_valid(email_text, mode(Email::VALIDATION_MODE_HTML5))?;
    }
    Ok(())
}

#[test]
fn testInvalidEmails() -> Result<(), Error> {
    for email_text in [
        "example",
        "example@",
        "example@localhost",
        "foo@example.com bar",
    ] {
        assert_invalid(
            email_text,
            with_message(EmailOptions::default()),
            "myMessage",
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidHtml5Emails() -> Result<(), Error> {
    let long = format!("example@{}.com", "a".repeat(64));
    for email_text in [
        "example",
        "example@",
        "example@localhost",
        "example@example.co..uk",
        "foo@example.com bar",
        "example@example.",
        "example@.fr",
        "@example.com",
        "example@example.com;example@example.com",
        "example@.",
        " example@example.com",
        "example@ ",
        " example@example.com ",
        " example @example .com ",
        "example@-example.com",
        long.as_str(),
    ] {
        assert_invalid(
            email_text,
            with_message(mode(Email::VALIDATION_MODE_HTML5)),
            "myMessage",
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidAllowNoTldEmails() -> Result<(), Error> {
    for email_text in [
        "example bar",
        "example@",
        "example@ bar",
        "example@localhost bar",
        "foo@example.com bar",
    ] {
        assert_invalid(
            email_text,
            with_message(mode(Email::VALIDATION_MODE_HTML5_ALLOW_NO_TLD)),
            "myMessage",
        )?;
    }
    Ok(())
}

#[cfg(feature = "email-strict")]
#[test]
fn testModeStrict() -> Result<(), Error> {
    assert_valid("example@mywebsite.tld", mode(Email::VALIDATION_MODE_STRICT))
}

/// `getInvalidEmailsForStrictChecks()`.
#[cfg(feature = "email-strict")]
fn invalid_emails_for_strict_checks() -> Vec<Vec<u8>> {
    let mut emails: Vec<Vec<u8>> = [
        "test@example.com test",
        "user  name@example.com",
        "user   name@example.com",
        "example.@example.co.uk",
        "example@example@example.co.uk",
        "(test_exampel@example.fr)",
        "example(example)example@example.co.uk",
        ".example@localhost",
        "ex\\ample@localhost",
        "example@local\\host",
        "example@localhost.",
        "user name@example.com",
        "username@ example . com",
        "example@(fake).com",
        "example@(fake.com",
        "username@example,com",
        "usern,ame@example.com",
        "user[na]me@example.com",
        "\"\"\"@iana.org",
        "\"\\\"@iana.org",
        "\"test\"test@iana.org",
        "\"test\"\"test\"@iana.org",
        "\"test\".\"test\"@iana.org",
        "\"test\".test@iana.org",
        "\"test\"\0@iana.org",
        "\"test\\\"@iana.org",
    ]
    .iter()
    .map(|email| email.as_bytes().to_vec())
    .collect();
    emails.push(b"\xE2@iana.org".to_vec());
    emails.push(b"test@\xE2.org".to_vec());
    emails.extend(
        [
            // single-quoted in PHP: a backslash and a letter, not CR LF
            "\\r\\ntest@iana.org",
            "\\r\\n test@iana.org",
            "\\r\\n \\r\\ntest@iana.org",
            "\\r\\n \\r\\ntest@iana.org",
            "\\r\\n \\r\\n test@iana.org",
            "test@iana.org \\r\\n",
            "test@iana.org \\r\\n ",
            "test@iana.org \\r\\n \\r\\n",
            "test@iana.org \\r\\n\\r\\n",
            "test@iana.org  \\r\\n\\r\\n ",
            "test@iana/icann.org",
            "test@foo;bar.com",
            "test;123@foobar.com",
            "test@example..com",
            "email.email@email.\"",
            "test@email>",
            "test@email<",
            "test@email{",
        ]
        .iter()
        .map(|email| email.as_bytes().to_vec()),
    );
    // email with warnings
    emails.push([&[b'x'; 254][..], b"@example.com"].concat());
    emails
}

#[cfg(feature = "email-strict")]
#[test]
fn testStrictWithInvalidEmails() -> Result<(), Error> {
    for email_bytes in invalid_emails_for_strict_checks() {
        let constraint = email(with_message(mode(Email::VALIDATION_MODE_STRICT)));
        let mut test = test_case();
        test.validate(
            &Value::String(PhpString::from(email_bytes.as_slice())),
            &constraint,
        )?;
        let quoted = [&b"\""[..], &email_bytes, b"\""].concat();
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", Value::String(PhpString::from(quoted)))
            .set_code(Email::INVALID_FORMAT_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testModeHtml5() -> Result<(), Error> {
    assert_invalid(
        "example@example..com",
        mode(Email::VALIDATION_MODE_HTML5),
        "This value is not a valid email address.",
    )
}

#[test]
fn testModeHtml5AllowNoTld() -> Result<(), Error> {
    assert_valid(
        "example@example",
        mode(Email::VALIDATION_MODE_HTML5_ALLOW_NO_TLD),
    )
}

#[test]
fn testUnknownModesOnValidateTriggerException() {
    let mut constraint = email(EmailOptions::default());
    constraint.mode = Some("Unknown Mode".to_owned());
    let mut test = test_case();
    let Err(error) = test.validate(&Value::from("example@example..com"), &constraint) else {
        panic!("expected an InvalidArgumentException");
    };
    assert!(error.is_a("InvalidArgumentException"), "{error:?}");
    assert!(error.message.contains(
        "The \"Symfony\\Component\\Validator\\Constraints\\Email::$mode\" parameter value is not valid."
    ));
}
