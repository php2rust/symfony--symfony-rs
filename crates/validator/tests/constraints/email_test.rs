//! Port of EmailTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/EmailTest.php

use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::email::{Email, EmailOptions};
use php2rs_rustfony_validator::exception::{Class, Error};

fn mode(mode: &str) -> EmailOptions {
    EmailOptions {
        mode: Some(mode.to_owned()),
        ..EmailOptions::default()
    }
}

#[test]
fn testConstructorStrict() -> Result<(), Error> {
    let subject = Email::new(mode(Email::VALIDATION_MODE_STRICT))?;
    assert_eq!(subject.mode.as_deref(), Some(Email::VALIDATION_MODE_STRICT));
    Ok(())
}

#[test]
fn testConstructorHtml5AllowNoTld() -> Result<(), Error> {
    let subject = Email::new(mode(Email::VALIDATION_MODE_HTML5_ALLOW_NO_TLD))?;
    assert_eq!(
        subject.mode.as_deref(),
        Some(Email::VALIDATION_MODE_HTML5_ALLOW_NO_TLD)
    );
    Ok(())
}

#[track_caller]
fn assert_unknown_mode(result: Result<Email, Error>) {
    let Err(error) = result else {
        panic!("expected an InvalidArgumentException");
    };
    assert!(matches!(error.class, Class::InvalidArgument));
    assert!(
        error
            .message
            .contains("The \"mode\" parameter value is not valid.")
    );
}

#[test]
fn testUnknownModesTriggerException() {
    assert_unknown_mode(Email::new(mode("Unknown Mode")));
}

#[test]
fn testUnknownModeArgumentsTriggerException() {
    // `new Email(null, null, 'Unknown Mode')`: the third argument is the
    // mode.
    assert_unknown_mode(Email::new(EmailOptions {
        message: None,
        ..mode("Unknown Mode")
    }));
}

#[test]
fn testNormalizerCanBeSet() -> Result<(), Error> {
    let trim = Normalizer::trim();
    let email = Email::new(EmailOptions {
        normalizer: Some(trim.clone()),
        ..EmailOptions::default()
    })?;
    assert_eq!(email.normalizer, Some(trim));
    Ok(())
}

#[test]
fn testAttribute() {
    use crate::common::{attached_data, load_attributes, my_group, property_constraint};

    let metadata = load_attributes("EmailDummy");

    let a: Email = property_constraint(&metadata, "a");
    assert_eq!(a.mode, None);
    assert_eq!(a.normalizer, None);

    let b: Email = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.mode.as_deref(), Some(Email::VALIDATION_MODE_HTML5));
    assert_eq!(
        b.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );

    let c: Email = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
