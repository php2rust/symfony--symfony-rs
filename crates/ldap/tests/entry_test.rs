//! Port of Symfony\Component\Ldap\Tests\EntryTest.php.
//!
//! Upstream: symfony/ldap Tests/EntryTest.php

use php_value::PhpString;
use symfony_ldap::Entry;

#[test]
fn testCaseSensitiveAttributeAccessors() {
    let mail = "fabpot@symfony.com";
    let given_name = "Fabien Potencier";

    let mut entry = Entry::new(
        "cn=fabpot,dc=symfony,dc=com",
        [("mail", vec![mail]), ("givenName", vec![given_name])],
    );

    assert!(!entry.has_attribute("givenname", true));
    assert!(entry.has_attribute("givenname", false));
    assert!(entry.get_attribute("givenname", true).is_none());
    assert_eq!(
        entry.get_attribute("givenname", false).unwrap()[0],
        given_name
    );

    let first_name = "Fabien";

    entry.set_attribute("firstName", vec![PhpString::from(first_name)]);
    assert_eq!(
        entry.get_attribute("firstname", false).unwrap()[0],
        first_name
    );

    entry.remove_attribute("firstName");
    assert!(!entry.has_attribute("firstname", false));
}
