//! Port of Symfony\Component\Security\Http\Tests\Command\OidcTokenGenerateCommandTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/Command/OidcTokenGenerateCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_security_http::access_token::oidc::OidcTokenGenerator;
use php2rs_rustfony_security_http::access_token::oidc::jose::{
    AlgorithmManager, Es256, Jwk, JwkSet, Jws,
};
use php2rs_rustfony_security_http::command::OidcTokenGenerateCommand;
use rstest::rstest;
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_console::exception::ConsoleError;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

/// `getJWKSet()`.
fn get_jwk_set() -> JwkSet {
    let mut values = PhpArray::new();
    values.insert("kty", Value::from("EC"));
    values.insert("crv", Value::from("P-256"));
    values.insert(
        "x",
        Value::from("FtgMtrsKDboRO-Zo0XC7tDJTATHVmwuf9GK409kkars"),
    );
    values.insert(
        "y",
        Value::from("rWDE0ERU2SfwGYCo1DWWdgFEbZ0MiAXLRBBOzBgs_jY"),
    );
    values.insert(
        "d",
        Value::from("4G7bRIiKih0qrFxc0dtvkHUll19tTyctoCR3eIbOrO0"),
    );
    JwkSet::new(vec![Jwk::new(values).unwrap()])
}

/// `generateClaims($notBefore, $clock)`.
fn generate_claims(
    not_before: &str,
    clock: Option<Arc<dyn PsrClockInterface>>,
) -> Result<PhpArray, ConsoleError> {
    let issuers = vec!["https://www.example.com".to_owned()];
    let mut command = OidcTokenGenerateCommand::new(clock.clone());
    let generator_clock = clock.unwrap_or_else(|| {
        Arc::new(MockClock::new("now", None).unwrap()) as Arc<dyn PsrClockInterface>
    });
    command.add_generator(
        "main",
        Arc::new(
            OidcTokenGenerator::new(
                AlgorithmManager::new(vec![Arc::new(Es256)]),
                get_jwk_set(),
                vec!["Symfony OIDC".to_owned()],
                issuers,
                "sub",
                Some(generator_clock),
            )
            .unwrap(),
        ),
        &["ES256"],
        &["https://www.example.com"],
    );

    let mut tester = CommandTester::new(command.command()?);
    let mut input = PhpArray::new();
    input.insert("user-identifier", Value::from("john_doe"));
    input.insert("--ttl", Value::from("3600"));
    input.insert("--not-before", Value::from(not_before));
    let status = tester.execute(input, ExecuteOptions::default())?;
    assert_eq!(0, status, "the command is successful");

    let display = tester.get_display(false)?;
    let jws = Jws::unserialize(display.trim().as_bytes()).unwrap();
    let Value::Array(claims) = php2rs_compatibility_tools::value::json::decode_assoc(
        jws.get_payload().unwrap().as_bytes(),
        512,
        false,
    )
    .unwrap() else {
        panic!("not an object");
    };
    Ok(claims)
}

fn claim(claims: &PhpArray, name: &str) -> Value {
    claims
        .get(&php2rs_compatibility_tools::value::Key::from(name))
        .cloned()
        .unwrap_or(Value::Null)
}

#[rstest]
fn testRelativeNotBeforeFollowsTheClock() {
    let _clock_mock = php2rs_compatibility_tools::value::clock::mock(1_893_456_000);

    let claims = generate_claims(
        "-5 minutes",
        Some(Arc::new(
            MockClock::new("2020-01-01 00:00:00 UTC", None).unwrap(),
        )),
    )
    .unwrap();

    assert_eq!(Value::Int(1_577_836_800), claim(&claims, "iat"));
    assert_eq!(Value::Int(1_577_836_800 + 3600), claim(&claims, "exp"));
    assert_eq!(Value::Int(1_577_836_800 - 300), claim(&claims, "nbf"));
}

#[rstest]
fn testRelativeNotBeforeFollowsClockMockWithoutAClock() {
    let _clock_mock = php2rs_compatibility_tools::value::clock::mock(1_577_836_800);

    let claims = generate_claims("-5 minutes", None).unwrap();

    assert_eq!(Value::Int(1_577_836_800 - 300), claim(&claims, "nbf"));
}

#[rstest]
fn testInvalidNotBefore() {
    let error = generate_claims("garbage", None).unwrap_err();

    assert_eq!("InvalidArgumentException", error.class());
    assert!(
        error
            .message()
            .contains("The \"--not-before\" option must be a valid date, \"garbage\" given."),
        "{}",
        error.message()
    );
}
