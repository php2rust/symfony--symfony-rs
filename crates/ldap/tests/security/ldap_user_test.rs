//! Port of Symfony\Component\Ldap\Tests\Security\LdapUserTest.php.
//!
//! Upstream: symfony/ldap Tests/Security/LdapUserTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize};
use php2rs_rustfony_ldap::Entry;
use php2rs_rustfony_ldap::security::LdapUser;
use symfony_security_core::user::user_interface::{EquatableInterface, user_of, user_value};

#[test]
fn testIsEqualToWorksOnUnserializedUser() {
    php2rs_rustfony_ldap::security::php::register();
    let user = LdapUser::new(
        Entry::with_dn("uid=jonhdoe,ou=MyBusiness,dc=symfony,dc=com"),
        "jonhdoe",
        Some("p455w0rd"),
        Vec::new(),
        PhpArray::new(),
    )
    .unwrap()
    .into_ref();
    let serialized = serialize(&user_value(&user));
    let unserialized =
        symfony_security_core::php::unserialize(serialized.as_bytes(), &Classes::default())
            .unwrap()
            .unwrap();
    let unserialized_user = user_of(&unserialized).unwrap();
    let unserialized_user = LdapUser::of(&unserialized_user).unwrap();

    assert!(unserialized_user.is_equal_to(&*user));
}
