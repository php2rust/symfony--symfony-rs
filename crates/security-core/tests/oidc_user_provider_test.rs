//! Port of the upstream test `Tests/User/OidcUserProviderTest.php`.
//!
//! Upstream: symfony/security-core Tests/User/OidcUserProviderTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_core::exception::Error;
use php2rs_rustfony_security_core::user::in_memory_user::IN_MEMORY_USER;
use php2rs_rustfony_security_core::user::oidc_user::OIDC_USER;
use php2rs_rustfony_security_core::user::user_provider_interface::{
    AttributesBasedUserProviderInterface, UserProviderInterface,
};
use php2rs_rustfony_security_core::user::{OidcUser, OidcUserProvider, UserInterface, UserRef};
use rstest::rstest;

use crate::common::{same, user};

/// `$provider->loadUserByIdentifier('user-42', $claims)`.
fn load(claims: &PhpArray) -> Result<UserRef, Error> {
    OidcUserProvider.load_user_by_identifier_with_attributes("user-42", claims)
}

fn oidc(user: &UserRef) -> &OidcUser {
    (&**user as &dyn php2rs_compatibility_tools::value::PhpObject)
        .downcast_ref::<OidcUser>()
        .unwrap()
}

#[test]
fn testLoadUserFromTheClaims() {
    let user = load(&php_array! {
        "sub" => "user-42",
        "email" => "test@example.com",
        "preferred_username" => "john",
        "department" => "engineering",
    })
    .unwrap();

    let user = oidc(&user);
    assert_eq!("user-42", user.get_user_identifier());
    assert_eq!(Some("test@example.com"), user.get_email().as_deref());
    assert_eq!(Value::from("john"), user.claim("preferredUsername"));
    assert_eq!(
        php_array! { "department" => "engineering" },
        *user.get_additional_claims()
    );
}

#[test]
fn testLoadUserWithoutClaims() {
    // the user is built from the claims collected during authentication, so
    // there is nothing to load from an identifier alone (e.g. impersonation,
    // or a firewall pairing this provider with another authenticator)
    let e = OidcUserProvider
        .load_user_by_identifier("user-42")
        .unwrap_err();
    assert!(e.is_a("Symfony\\Component\\Security\\Core\\Exception\\UserNotFoundException"));
}

#[test]
fn testLoadUserWithNonStringSub() {
    let sub = Value::Array(PhpArray::list([Value::from("nested")]));
    let e = load(&php_array! { "sub" => sub }).unwrap_err();
    assert!(e.is_a("Symfony\\Component\\Security\\Core\\Exception\\UserNotFoundException"));
}

/// The OIDC provider must not be able to grant roles or define the security
/// identity through the claims it returns (privilege escalation).
#[rstest]
#[case::roles("roles", Value::Array(PhpArray::list([Value::from("ROLE_ADMIN")])))]
#[case::camel_cased_roles("Roles", Value::Array(PhpArray::list([Value::from("ROLE_ADMIN")])))]
#[case::user_identifier("user_identifier", Value::from("spoofed-identity"))]
#[case::camel_cased_user_identifier("userIdentifier", Value::from("spoofed-identity"))]
fn testLoadUserDoesNotMapPrivilegedClaims(#[case] claim: &str, #[case] value: Value) {
    let user = load(&php_array! { "sub" => "user-42", claim => value }).unwrap();

    assert_eq!(["ROLE_USER"], user.get_roles()[..]);
    assert_eq!("user-42", user.get_user_identifier());
    assert_eq!(PhpArray::new(), *oidc(&user).get_additional_claims());
}

#[test]
fn testRefreshUserReturnsSameUser() {
    let user = OidcUser::new(&php_array! {
        "userIdentifier" => "user-42",
        "sub" => "user-42",
    })
    .unwrap()
    .into_ref();

    assert!(same(&user, &OidcUserProvider.refresh_user(&user).unwrap()));
}

#[test]
fn testRefreshUnsupportedUser() {
    let e = OidcUserProvider
        .refresh_user(&user("john", Some("pass"), &[]))
        .unwrap_err();
    assert!(e.is_a("Symfony\\Component\\Security\\Core\\Exception\\UnsupportedUserException"));
}

#[test]
fn testSupportsClass() {
    assert!(OidcUserProvider.supports_class(OIDC_USER));
    assert!(!OidcUserProvider.supports_class(IN_MEMORY_USER));
}
