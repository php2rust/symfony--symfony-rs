//! Port of HostnameValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/HostnameValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::hostname::{
    Hostname, HostnameOptions, HostnameValidator,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(HostnameValidator))
}

fn hostname(message: Option<&str>, require_tld: Option<bool>) -> Hostname {
    Hostname::new(HostnameOptions {
        message: message.map(str::to_owned),
        require_tld,
        ..HostnameOptions::default()
    })
}

fn assert_valid(domain: &str, constraint: &Hostname) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(domain), constraint)?;
    test.assert_no_violation();
    Ok(())
}

fn assert_invalid(domain: &str, constraint: &Hostname) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(domain), constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{domain}\"").as_str())
        .set_code(Hostname::INVALID_HOSTNAME_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &hostname(None, None))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    assert_valid("", &hostname(None, None))
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &hostname(None, None),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

/// `getValidMultilevelDomains()`.
fn valid_multilevel_domains() -> Vec<String> {
    vec![
        "symfony.com".to_owned(),
        "example.co.uk".to_owned(),
        "example.fr".to_owned(),
        "example.com".to_owned(),
        "xn--diseolatinoamericano-66b.com".to_owned(),
        "xn--ggle-0nda.com".to_owned(),
        "www.xn--simulateur-prt-2kb.fr".to_owned(),
        format!("{}.com", "a".repeat(20)),
    ]
}

#[test]
fn testValidTldDomainsPassValidationIfTldRequired() -> Result<(), Error> {
    for domain in valid_multilevel_domains() {
        assert_valid(&domain, &hostname(None, None))?;
    }
    Ok(())
}

#[test]
fn testValidTldDomainsPassValidationIfTldNotRequired() -> Result<(), Error> {
    for domain in valid_multilevel_domains() {
        assert_valid(&domain, &hostname(None, Some(false)))?;
    }
    Ok(())
}

/// `getInvalidDomains()`.
fn invalid_domains() -> Vec<String> {
    vec![
        "acme..com".to_owned(),
        "qq--.com".to_owned(),
        "-example.com".to_owned(),
        "example-.com".to_owned(),
        format!("{}.com", "a".repeat(300)),
    ]
}

#[test]
fn testInvalidDomainsRaiseViolationIfTldRequired() -> Result<(), Error> {
    for domain in invalid_domains() {
        assert_invalid(&domain, &hostname(Some("myMessage"), None))?;
    }
    Ok(())
}

#[test]
fn testInvalidDomainsRaiseViolationIfTldNotRequired() -> Result<(), Error> {
    for domain in invalid_domains() {
        assert_invalid(&domain, &hostname(Some("myMessage"), Some(false)))?;
    }
    Ok(())
}

/// `getReservedDomains()`.
const RESERVED_DOMAINS: [&str; 8] = [
    "example",
    "foo.example",
    "invalid",
    "bar.invalid",
    "localhost",
    "lol.localhost",
    "test",
    "abc.test",
];

#[test]
fn testReservedDomainsPassValidationIfTldNotRequired() -> Result<(), Error> {
    for domain in RESERVED_DOMAINS {
        assert_valid(domain, &hostname(None, Some(false)))?;
    }
    Ok(())
}

#[test]
fn testReservedDomainsRaiseViolationIfTldRequired() -> Result<(), Error> {
    for domain in RESERVED_DOMAINS {
        assert_invalid(domain, &hostname(Some("myMessage"), Some(true)))?;
    }
    Ok(())
}

#[test]
fn testReservedDomainsRaiseViolationIfTldRequiredNamed() -> Result<(), Error> {
    assert_invalid("example", &hostname(Some("myMessage"), Some(true)))
}

/// `getTopLevelDomains()`.
const TOP_LEVEL_DOMAINS: [&str; 4] = ["com", "net", "org", "etc"];

#[test]
fn testTopLevelDomainsPassValidationIfTldNotRequired() -> Result<(), Error> {
    for domain in TOP_LEVEL_DOMAINS {
        assert_valid(domain, &hostname(None, Some(false)))?;
    }
    Ok(())
}

#[test]
fn testTopLevelDomainsRaiseViolationIfTldRequired() -> Result<(), Error> {
    for domain in TOP_LEVEL_DOMAINS {
        assert_invalid(domain, &hostname(Some("myMessage"), Some(true)))?;
    }
    Ok(())
}
