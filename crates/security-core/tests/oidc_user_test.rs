//! Port of the upstream test `Tests/User/OidcUserTest.php`.
//! `new OidcUser(...$arguments)` is `OidcUser::new(&$arguments)`: int keys
//! are positional arguments, string keys named ones.
//!
//! Upstream: symfony/security-core Tests/User/OidcUserTest.php

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_core::user::OidcUser;
#[cfg(feature = "string")]
use php2rs_rustfony_security_core::user::UserInterface;
use rstest::{fixture, rstest};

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

/// `\DateTimeImmutable::createFromTimestamp(1669628917)`.
fn updated_at() -> Value {
    DateTimeImmutable::from_timestamp(1_669_628_917, 0, TimeZone::Offset(0)).object()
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

/// `OidcUser::fromClaims(['sub' => $sub, ...$claims])`.
#[cfg(feature = "string")]
fn from_claims(sub: &str, claims: &[(&str, Value)]) -> OidcUser {
    let mut array = php_array! { "sub" => sub };
    for (name, value) in claims {
        array.insert(*name, value.clone());
    }
    OidcUser::from_claims(&array).unwrap()
}

#[cfg(feature = "string")]
#[test]
fn testFromClaims() {
    let user = from_claims(
        "e21bf182-1538-406e-8ccb-e25a17aba39f",
        &[
            ("preferred_username", Value::from("john.doe")),
            ("email", Value::from("john.doe@example.com")),
            ("email_verified", Value::from("true")),
            ("updated_at", Value::Int(1_669_628_917)),
            ("custom_id", Value::Int(12345)),
            ("nickname", Value::from("")),
        ],
    );

    assert_eq!(
        "e21bf182-1538-406e-8ccb-e25a17aba39f",
        user.get_user_identifier()
    );
    assert_eq!(Value::from("john.doe"), user.claim("preferredUsername"));
    assert_eq!(Some("john.doe@example.com"), user.get_email().as_deref());
    assert_eq!(Value::Bool(true), user.claim("emailVerified"));
    assert!(php2rs_compatibility_tools::value::compare::loose_equals(
        &DateTimeImmutable::from_timestamp(1_669_628_917, 0, TimeZone::Offset(0)).object(),
        &user.claim("updatedAt")
    ));
    assert_eq!(Value::Null, user.claim("nickname"));
    assert_eq!(
        php_array! { "customId" => 12345 },
        *user.get_additional_claims()
    );
    assert_eq!(["ROLE_USER"], user.get_roles()[..]);
}

#[cfg(feature = "string")]
#[rstest]
#[case::bool_true(Value::Bool(true), Value::Bool(true))]
#[case::bool_false(Value::Bool(false), Value::Bool(false))]
#[case::text_true(Value::from("true"), Value::Bool(true))]
// a plain (bool) cast would turn this one into true
#[case::text_false(Value::from("false"), Value::Bool(false))]
#[case::text_zero(Value::from("0"), Value::Bool(false))]
#[case::one(Value::Int(1), Value::Bool(true))]
#[case::maybe(Value::from("maybe"), Value::Null)]
fn testFromClaimsOnlyKeepsARecognizableVerifiedFlag(#[case] value: Value, #[case] expected: Value) {
    let user = from_claims(
        "e21bf182-1538-406e-8ccb-e25a17aba39f",
        &[
            ("email_verified", value.clone()),
            ("phone_number_verified", value),
        ],
    );

    assert_eq!(expected, user.claim("emailVerified"));
    assert_eq!(expected, user.claim("phoneNumberVerified"));
}

#[cfg(feature = "string")]
#[test]
fn testFromClaimsGrantsTheRolesItIsGiven() {
    // this is how a user provider maps the claims of its choice onto roles
    let user = from_claims(
        "e21bf182-1538-406e-8ccb-e25a17aba39f",
        &[(
            "roles",
            Value::Array(PhpArray::list([Value::from("ROLE_ADMIN")])),
        )],
    );

    assert_eq!(["ROLE_ADMIN"], user.get_roles()[..]);
}

#[cfg(feature = "string")]
#[test]
fn testFromClaimsIgnoresMistypedClaims() {
    let user = from_claims(
        "valid-sub-123",
        &[
            (
                "name",
                Value::Array(php_array! { "formatted" => "John Doe" }),
            ),
            ("updated_at", Value::from("2024-01-01T00:00:00Z")),
            ("address", Value::from("not-a-struct")),
            (
                "email_verified",
                Value::Array(PhpArray::list([Value::from("yes")])),
            ),
            ("roles", Value::from("ROLE_ADMIN")),
        ],
    );

    assert_eq!(Some("valid-sub-123"), user.get_sub().as_deref());
    for claim in ["name", "updatedAt", "address", "emailVerified"] {
        assert_eq!(Value::Null, user.claim(claim), "{claim}");
    }
    assert_eq!(["ROLE_USER"], user.get_roles()[..]);
}

#[cfg(feature = "string")]
#[test]
fn testFromClaimsAcceptsNumericStringUpdatedAt() {
    let custom = Value::Array(php_array! { "a" => 1 });
    let user = from_claims(
        "valid-sub-123",
        &[
            ("updated_at", Value::from("1700000000")),
            ("custom", custom.clone()),
        ],
    );

    assert!(php2rs_compatibility_tools::value::compare::loose_equals(
        &DateTimeImmutable::from_timestamp(1_700_000_000, 0, TimeZone::Offset(0)).object(),
        &user.claim("updatedAt")
    ));
    assert_eq!(
        php_array! { "custom" => custom },
        *user.get_additional_claims()
    );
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
