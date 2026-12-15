//! Port of the upstream test `Tests/User/OidcUserTest.php`.
//! `new OidcUser(...$arguments)` is `OidcUser::new(&$arguments)`: int keys
//! are positional arguments, string keys named ones.
//!
//! Upstream: symfony/security-core Tests/User/OidcUserTest.php

use php_value::datetime::{DateTimeImmutable, date_default_timezone_get};
use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_security_core::user::OidcUser;

/// The standard claims, positional (the first 22 arguments).
#[fixture]
fn standard_claims() -> Vec<Value> {
    vec![
        Value::from("john.doe"),
        Value::Array(PhpArray::list([
            Value::from("ROLE_USER"),
            Value::from("ROLE_ADMIN"),
        ])),
        Value::from("e21bf182-1538-406e-8ccb-e25a17aba39f"),
        Value::from("John DOE"),
        Value::from("John"),
        Value::from("DOE"),
        Value::from("Fitzgerald"),
        Value::from("Johnny"),
        Value::from("john.doe"),
        Value::from("https://www.example.com/john-doe"),
        Value::from("https://www.example.com/pics/john-doe.jpg"),
        Value::from("https://www.example.com"),
        Value::from("john.doe@example.com"),
        Value::Bool(true),
        Value::from("male"),
        Value::from("1980-05-15"),
        Value::from("Europe/Paris"),
        Value::from("fr-FR"),
        Value::from("+33 (0) 6 12 34 56 78"),
        Value::Bool(false),
        Value::Array(address()),
        updated_at(),
    ]
}

fn address() -> PhpArray {
    php_array! {
        "formatted" => "1 Rue des Moulins 75000 Paris - France",
        "street_address" => "1 Rue des Moulins",
        "locality" => "Paris",
        "region" => "Île-de-France",
        "postal_code" => "75000",
        "country" => "France",
    }
}

/// `(new \DateTimeImmutable())->setTimestamp(1669628917)`.
fn updated_at() -> Value {
    DateTimeImmutable::from_timestamp(1_669_628_917, 0, date_default_timezone_get()).object()
}

fn impersonator() -> Value {
    Value::Array(php_array! { "username" => "jane.doe@example.com" })
}

/// The positional arguments, then the named ones.
fn arguments(positional: Vec<Value>, named: &[(&str, Value)]) -> PhpArray {
    let mut arguments = PhpArray::list(positional);
    for (name, value) in named {
        arguments.insert(*name, value.clone());
    }
    arguments
}

#[test]
fn testCannotCreateUserWithoutSubProperty() {
    let e = OidcUser::new(&PhpArray::new()).unwrap_err();
    assert!(e.is_a("\\InvalidArgumentException"));
    assert_eq!("The \"sub\" claim cannot be empty.", e.message);
}

#[rstest]
fn testCreateFullUserWithAdditionalClaimsUsingPositionalParameters(standard_claims: Vec<Value>) {
    let positional = OidcUser::new(&arguments(
        standard_claims.clone(),
        &[
            ("impersonator", impersonator()),
            ("customId", Value::Int(12345)),
        ],
    ))
    .unwrap();

    let names = [
        "userIdentifier",
        "roles",
        "sub",
        "name",
        "givenName",
        "familyName",
        "middleName",
        "nickname",
        "preferredUsername",
        "profile",
        "picture",
        "website",
        "email",
        "emailVerified",
        "gender",
        "birthdate",
        "zoneinfo",
        "locale",
        "phoneNumber",
        "phoneNumberVerified",
        "address",
        "updatedAt",
    ];
    let mut named: Vec<(&str, Value)> = names.into_iter().zip(standard_claims).collect();
    named.push(("impersonator", impersonator()));
    named.push(("customId", Value::Int(12345)));
    let by_name = OidcUser::new(&arguments(Vec::new(), &named)).unwrap();

    assert_eq!(positional, by_name);
}

#[rstest]
fn testCreateFullUserWithAdditionalClaims(standard_claims: Vec<Value>) {
    let mut all = standard_claims;
    all.push(impersonator());
    all.push(Value::Int(12345));

    assert_eq!(
        OidcUser::new(&arguments(all.clone(), &[])).unwrap(),
        OidcUser::new(&arguments(all, &[])).unwrap()
    );
}
