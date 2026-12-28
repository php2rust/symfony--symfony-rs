//! Port of the upstream test `Tests/User/OAuth2UserTest.php`.
//! `new OAuth2User(...$arguments)` is `OAuth2User::new(&$arguments)`.
//!
//! Upstream: symfony/security-core Tests/User/OAuth2UserTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_core::user::OAuth2User;

#[test]
fn testCannotCreateUserWithoutSubProperty() {
    let e = OAuth2User::new(&PhpArray::new()).unwrap_err();
    assert!(e.is_a("\\InvalidArgumentException"));
    assert_eq!(
        "The claim \"sub\" or \"username\" must be provided.",
        e.message
    );
}

/// RFC 7662 §2.2 makes "aud" "a service-specific string identifier or list
/// of string identifiers", so the introspection response of a token minted
/// for several resource servers has to build a user just as well.
#[test]
fn testCreateUserWithSeveralAudiences() {
    let audiences = Value::Array(PhpArray::list([
        Value::from("https://protected.example.net/resource"),
        Value::from("https://other.example.net"),
    ]));
    let user = OAuth2User::new(&php_array! {
        "sub" => "Z5O3upPC88QrAjx00dis",
        "aud" => audiences.clone(),
    })
    .unwrap();

    assert_eq!(audiences, user.claim("aud"));
}

#[test]
fn testCreateFullUserWithAdditionalClaimsUsingPositionalParameters() {
    let named = OAuth2User::new(&php_array! {
        "scope" => "read write dolphin",
        "username" => "jdoe",
        "exp" => 1_419_356_238,
        "iat" => 1_419_350_238,
        "sub" => "Z5O3upPC88QrAjx00dis",
        "aud" => "https://protected.example.net/resource",
        "iss" => "https://server.example.com/",
        "client_id" => "l238j323ds-23ij4",
        "extension_field" => "twenty-seven",
    })
    .unwrap();
    let spread = OAuth2User::new(&php_array! {
        "client_id" => "l238j323ds-23ij4",
        "username" => "jdoe",
        "scope" => "read write dolphin",
        "sub" => "Z5O3upPC88QrAjx00dis",
        "aud" => "https://protected.example.net/resource",
        "iss" => "https://server.example.com/",
        "exp" => 1_419_356_238,
        "iat" => 1_419_350_238,
        "extension_field" => "twenty-seven",
    })
    .unwrap();

    // `assertEquals()` compares the properties, keys in any order
    assert_eq!(
        sorted(&named.additional_claims),
        sorted(&spread.additional_claims)
    );
    for claim in [
        "scope", "clientId", "username", "exp", "iat", "sub", "aud", "iss",
    ] {
        assert_eq!(named.claim(claim), spread.claim(claim), "{claim}");
    }
}

fn sorted(array: &PhpArray) -> Vec<(String, Value)> {
    let mut entries: Vec<(String, Value)> = array
        .iter()
        .map(|(key, value)| {
            (
                String::from_utf8_lossy(&key.bytes()).into_owned(),
                value.clone(),
            )
        })
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}
