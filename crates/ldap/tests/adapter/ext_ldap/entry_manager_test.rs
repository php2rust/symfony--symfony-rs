//! Port of Symfony\Component\Ldap\Tests\Adapter\ExtLdap\EntryManagerTest.php.
//!
//! Upstream: symfony/ldap Tests/Adapter/ExtLdap/EntryManagerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_ldap::Entry;
use php2rs_rustfony_ldap::adapter::EntryManagerInterface;
use php2rs_rustfony_ldap::adapter::ext_ldap::{Connection, EntryManager};
use php2rs_rustfony_ldap::exception::Class;

#[test]
fn testMove() {
    let entry = Entry::with_dn("$$$$$$");
    let entry_manager = EntryManager::new(Arc::new(Connection::new(&PhpArray::new()).unwrap()));
    let error = entry_manager.move_entry(&entry, "a").unwrap_err();
    assert_eq!(Class::Ldap, error.class);
    assert_eq!(
        "Entry \"$$$$$$\" malformed, could not parse RDN.",
        error.message
    );
}

#[test]
fn testGetResources() {
    // The connection is not bound: `isBound()` gives false.
    let connection = Arc::new(Connection::new(&PhpArray::new()).unwrap());
    let entry = Entry::with_dn("$$$$$$");
    let entry_manager = EntryManager::new(connection);
    let error = entry_manager.update(&entry).unwrap_err();
    assert_eq!(Class::NotBound, error.class);
    assert_eq!(
        "Query execution is not possible without binding the connection first.",
        error.message
    );
}

#[test]
fn testMoveWithRFC4514DistinguishedName() {
    for (dn, expected_rdn) in moveWithRFC4514DistinguishedNameProvider() {
        let entry = Entry::with_dn(dn);
        assert_eq!(
            expected_rdn,
            EntryManager::parse_rdn_from_entry(&entry).unwrap(),
            "{dn}"
        );
    }
}

fn moveWithRFC4514DistinguishedNameProvider() -> [(&'static str, &'static str); 4] {
    [
        ("CN=Simple,DC=example,DC=net", "CN=Simple"),
        (
            "CN=James \"Jim\" Smith\\, III,DC=example,DC=net",
            "CN=James \"Jim\" Smith\\, III",
        ),
        ("UID=jsmith,DC=example,DC=net", "UID=jsmith"),
        ("CN=Before\0dAfter,DC=example,DC=net", "CN=Before\0dAfter"),
    ]
}
