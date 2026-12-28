//! Port of NotCompromisedPasswordValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NotCompromisedPasswordValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::luhn::Luhn;
use php2rs_rustfony_validator::constraints::not_compromised_password::{
    NotCompromisedPassword, NotCompromisedPasswordOptions, NotCompromisedPasswordValidator,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory, Returned};
use symfony_http_client::response::mock_response::MockResponse;

const PASSWORD_TRIGGERING_AN_ERROR: &str = "apiError";
// https://api.pwnedpasswords.com/range/3EF27 is the range for the value "apiError"
const PASSWORD_TRIGGERING_AN_ERROR_RANGE_URL: &str = "https://api.pwnedpasswords.com/range/3EF27";
const PASSWORD_LEAKED: &str = "maman";
const PASSWORD_NOT_LEAKED: &str = "]<0585\"%sb^5aa$w6!b38\",,72?dp3r4\\45b28Hy";
const PASSWORD_NON_UTF8_LEAKED: &str = "мама";
const PASSWORD_NON_UTF8_NOT_LEAKED: &str = "м<в0dp3r4\\45b28Hy";

const RETURN: [&str; 8] = [
    "35E033023A46402F94CFB4F654C5BFE44A1:1",
    "35F079CECCC31812288257CD770AA7968D7:53",
    "36039744C253F9B2A4E90CBEDB02EBFB82D:5", // UTF-8 leaked password: maman
    "273CA8A2A78C9B2D724144F4FAF4D221C86:6", // ISO-8859-5 leaked password: мама
    "3686792BBC66A72D40D928ED15621124CFE:7",
    "36EEC709091B810AA240179A44317ED415C:2",
    "EE6EB9C0DFA0F07098CEDB11ECC7AFF9D4E:0", // UTF-8 not leaked password: ]<0585"%sb^5aa$w6!b38",,72?dp3r4\45b28Hy
    "FC9F37E51AACD6B692A62769267590D46B8:0", // ISO-8859-5 non leaked password: м<в0dp3r4\45b28Hy
];

fn http_client_stub(return_value: Option<String>) -> Arc<dyn HttpClientInterface> {
    let body = return_value.unwrap_or_else(|| RETURN.join("\r\n"));
    Arc::new(MockHttpClient::with_factory(ResponseFactory::callback(
        move |_method, url, _options| {
            if url == PASSWORD_TRIGGERING_AN_ERROR_RANGE_URL.as_bytes() {
                return Ok(Returned::Value(Value::Null));
            }
            Ok(MockResponse::new(body.as_str(), PhpArray::new()).into())
        },
    )))
}

fn http_client_stub_custom_endpoint(
    expected_endpoint: &'static str,
) -> Arc<dyn HttpClientInterface> {
    Arc::new(MockHttpClient::with_factory(ResponseFactory::callback(
        move |method, url, _options| {
            assert_eq!(method, "GET");
            assert_eq!(url, expected_endpoint.as_bytes());
            Ok(MockResponse::new(RETURN.join("\r\n"), PhpArray::new()).into())
        },
    )))
}

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| {
        Arc::new(NotCompromisedPasswordValidator::new(
            http_client_stub(None),
            "UTF-8",
            true,
            None,
        ))
    })
}

/// `mb_convert_encoding($value, 'ISO-8859-5', 'UTF-8')` for the ASCII and
/// Cyrillic characters of the test passwords.
fn to_iso_8859_5(value: &str) -> Value {
    let bytes: Vec<u8> = value
        .chars()
        .map(|c| match u32::from(c) {
            ascii @ 0..0x80 => u8::try_from(ascii).unwrap_or(b'?'),
            cyrillic @ 0x401..=0x45f => u8::try_from(cyrillic - 0x360).unwrap_or(b'?'),
            _ => b'?',
        })
        .collect();
    Value::String(bytes.into())
}

fn with_threshold(threshold: i64) -> NotCompromisedPassword {
    NotCompromisedPassword::new(NotCompromisedPasswordOptions {
        threshold: Some(threshold),
        ..NotCompromisedPasswordOptions::default()
    })
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &NotCompromisedPassword::default_constraint())?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from(""),
        &NotCompromisedPassword::default_constraint(),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidPasswordButDisabled() -> Result<(), Error> {
    let mut test = test_case();
    test.validator = Arc::new(NotCompromisedPasswordValidator::new(
        http_client_stub(None),
        "UTF-8",
        false,
        None,
    ));
    test.validate(
        &Value::from(PASSWORD_LEAKED),
        &NotCompromisedPassword::default_constraint(),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidPassword() -> Result<(), Error> {
    let mut test = test_case();
    let constraint = NotCompromisedPassword::default_constraint();
    test.validate(&Value::from(PASSWORD_LEAKED), &constraint)?;
    test.build_violation(constraint.message.as_str())
        .set_code(NotCompromisedPassword::COMPROMISED_PASSWORD_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testThresholdReached() -> Result<(), Error> {
    let mut test = test_case();
    let constraint = with_threshold(3);
    test.validate(&Value::from(PASSWORD_LEAKED), &constraint)?;
    test.build_violation(constraint.message.as_str())
        .set_code(NotCompromisedPassword::COMPROMISED_PASSWORD_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testThresholdNotReached() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(PASSWORD_LEAKED), &with_threshold(10))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testValidPassword() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from(PASSWORD_NOT_LEAKED),
        &NotCompromisedPassword::default_constraint(),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testNonUtf8CharsetValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validator = Arc::new(NotCompromisedPasswordValidator::new(
        http_client_stub(None),
        "ISO-8859-5",
        true,
        None,
    ));
    test.validate(
        &to_iso_8859_5(PASSWORD_NON_UTF8_NOT_LEAKED),
        &NotCompromisedPassword::default_constraint(),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testNonUtf8CharsetInvalid() -> Result<(), Error> {
    let mut test = test_case();
    let constraint = NotCompromisedPassword::default_constraint();
    test.validator = Arc::new(NotCompromisedPasswordValidator::new(
        http_client_stub(None),
        "ISO-8859-5",
        true,
        None,
    ));
    test.validate(&to_iso_8859_5(PASSWORD_NON_UTF8_LEAKED), &constraint)?;
    test.build_violation(constraint.message.as_str())
        .set_code(NotCompromisedPassword::COMPROMISED_PASSWORD_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testInvalidPasswordCustomEndpoint() -> Result<(), Error> {
    let endpoint = "https://password-check.internal.example.com/range/%s";
    // 50D74 - first 5 bytes of uppercase SHA1 hash of self::PASSWORD_LEAKED
    let expected_endpoint_url = "https://password-check.internal.example.com/range/50D74";
    let constraint = NotCompromisedPassword::default_constraint();

    let mut test = test_case();
    test.validator = Arc::new(NotCompromisedPasswordValidator::new(
        http_client_stub_custom_endpoint(expected_endpoint_url),
        "UTF-8",
        true,
        Some(endpoint),
    ));
    test.validate(&Value::from(PASSWORD_LEAKED), &constraint)?;
    test.build_violation(constraint.message.as_str())
        .set_code(NotCompromisedPassword::COMPROMISED_PASSWORD_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testEndpointWithInvalidValueInReturn() -> Result<(), Error> {
    let return_value = [
        "36039744C253F9B2A4E90CBEDB02EBFB82D:5",
        "This should not break the validator",
        "3686792BBC66A72D40D928ED15621124CFE:7",
        "36EEC709091B810AA240179A44317ED415C:2",
        "",
    ]
    .join("\r\n");

    let mut test = test_case();
    test.validator = Arc::new(NotCompromisedPasswordValidator::new(
        http_client_stub(Some(return_value)),
        "UTF-8",
        true,
        Some("https://password-check.internal.example.com/range/%s"),
    ));
    test.validate(
        &Value::from(PASSWORD_NOT_LEAKED),
        &NotCompromisedPassword::default_constraint(),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidConstraint() {
    let mut test = test_case();
    let result = test.validate(&Value::Null, &Luhn::default_constraint());
    assert!(
        matches!(&result, Err(e) if matches!(e.class, Class::UnexpectedType)),
        "{result:?}"
    );
}

#[test]
fn testInvalidValue() {
    let mut test = test_case();
    let result = test.validate(
        &Value::Array(PhpArray::new()),
        &NotCompromisedPassword::default_constraint(),
    );
    assert!(
        matches!(&result, Err(e) if e.is_a("Symfony\\Component\\Validator\\Exception\\UnexpectedTypeException")),
        "{result:?}"
    );
}

#[test]
fn testApiError() {
    let mut test = test_case();
    let result = test.validate(
        &Value::from(PASSWORD_TRIGGERING_AN_ERROR),
        &NotCompromisedPassword::default_constraint(),
    );
    assert!(
        matches!(&result, Err(e) if e.is_a("Symfony\\Contracts\\HttpClient\\Exception\\ExceptionInterface")),
        "{result:?}"
    );
}

#[test]
fn testApiErrorSkipped() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from(PASSWORD_TRIGGERING_AN_ERROR),
        &NotCompromisedPassword::new(NotCompromisedPasswordOptions {
            skip_on_error: Some(true),
            ..NotCompromisedPasswordOptions::default()
        }),
    )?;
    Ok(())
}

/// `mb_convert_encoding()` answers of the oracle image (php 8.4.27).
#[test]
fn convert_to_utf8_matches_mb_convert_encoding() -> Result<(), Error> {
    use php2rs_rustfony_validator::constraints::not_compromised_password::convert_to_utf8;

    assert_eq!(
        convert_to_utf8(b"\x80\x9f\xff", "ISO-8859-1")?,
        b"\xc2\x80\xc2\x9f\xc3\xbf"
    );
    assert_eq!(
        convert_to_utf8(b"\x80\xad\xf0\xff", "ISO-8859-5")?,
        b"\xc2\x80\xc2\xad\xe2\x84\x96\xd1\x9f"
    );
    let error = convert_to_utf8(b"x", "FOO").err();
    assert_eq!(
        error.map(|e| (e.class_name(), e.message)),
        Some((
            "ValueError".to_owned(),
            "mb_convert_encoding(): Argument #3 ($from_encoding) contains invalid encoding \"FOO\""
                .to_owned()
        ))
    );
    Ok(())
}
