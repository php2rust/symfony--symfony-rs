//! Port of Symfony\Component\Ldap\Tests\Adapter\ExtLdap\AdapterTest.php
//! (group `integration`: the tests that need a server skip without
//! `LDAP_HOST` and `LDAP_PORT`).
//!
//! Upstream: symfony/ldap Tests/Adapter/ExtLdap/AdapterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_ldap::Entry;
use php2rs_rustfony_ldap::adapter::ext_ldap::Adapter;
use php2rs_rustfony_ldap::adapter::query_interface::{SCOPE_BASE, SCOPE_ONE};
use php2rs_rustfony_ldap::adapter::{AdapterInterface, CollectionInterface, EntryManagerInterface};
use php2rs_rustfony_ldap::exception::Class;
use php2rs_rustfony_ldap::ldap_interface::ESCAPE_DN;
use php2rs_rustfony_ldap::php_ldap::{Link, SaslBind};

use crate::support::{array, ldap_config, server_lock};

#[test]
fn testLdapEscape() {
    let ldap = Adapter::new(PhpArray::new());
    assert_eq!(
        "\\20foo\\3dbar\\0d(baz)*\\20",
        ldap.escape(" foo=bar\r(baz)* ", "", ESCAPE_DN)
    );
}

#[test]
fn testSaslBind() {
    let _server = server_lock();
    let Some(config) = ldap_config("testSaslBind") else {
        return;
    };
    let host = std::env::var("LDAP_HOST").unwrap_or_default();
    let port = std::env::var("LDAP_PORT").unwrap_or_default();
    let tls = Link::connect(&format!("ldap://{host}:{port}"))
        .is_some_and(|mut link| link.bind(None, None) && link.start_tls());
    if !tls {
        eprintln!("testSaslBind: skipped: Cannot establish an encrypted connection");
        return;
    }

    let ldap = Adapter::new(config);
    ldap.get_connection()
        .unwrap()
        .sasl_bind(&SaslBind {
            dn: Some("cn=admin,dc=symfony,dc=com"),
            password: Some("symfony"),
            ..SaslBind::default()
        })
        .unwrap();
    assert_eq!(
        "cn=admin,dc=symfony,dc=com",
        ldap.get_connection().unwrap().whoami().unwrap()
    );
}

#[test]
fn testWhoamiWithoutSaslBind() {
    let _server = server_lock();
    let Some(config) = ldap_config("testWhoamiWithoutSaslBind") else {
        return;
    };
    let ldap = Adapter::new(config);
    let error = ldap.get_connection().unwrap().whoami().unwrap_err();
    assert_eq!(Class::NotBound, error.class);
    assert_eq!(
        "Cannot execute \"Symfony\\Component\\Ldap\\Adapter\\ExtLdap\\Connection::whoami()\" before calling \"Symfony\\Component\\Ldap\\Adapter\\ExtLdap\\Connection::saslBind()\".",
        error.message
    );
}

#[test]
fn testResetClearsConnectionAndEntryManager() {
    let adapter = Adapter::new(PhpArray::new());
    let connection1 = adapter.connection().unwrap();
    let entry_manager1 = adapter.entry_manager().unwrap();

    adapter.reset();

    let connection2 = adapter.connection().unwrap();
    let entry_manager2 = adapter.entry_manager().unwrap();

    assert!(!Arc::ptr_eq(&connection1, &connection2));
    assert!(!Arc::ptr_eq(&entry_manager1, &entry_manager2));
}

fn bound(config: PhpArray) -> Adapter {
    let ldap = Adapter::new(config);
    ldap.get_connection()
        .unwrap()
        .bind(Some("cn=admin,dc=symfony,dc=com"), Some("symfony"))
        .unwrap();
    ldap
}

fn values(values: &[&str]) -> Vec<PhpString> {
    values.iter().map(|v| PhpString::from(*v)).collect()
}

#[test]
fn testLdapQuery() {
    let _server = server_lock();
    let Some(config) = ldap_config("testLdapQuery") else {
        return;
    };
    let ldap = bound(config);
    let query = ldap
        .query(
            "dc=symfony,dc=com",
            "(&(objectclass=person)(ou=Maintainers))",
            &PhpArray::new(),
        )
        .unwrap();
    let result = query.execute_collection().unwrap();

    assert_eq!(1, result.count().unwrap());

    let entry = result.offset_get(0).unwrap().unwrap();
    assert_eq!(
        Some(values(&["Fabien Potencier"]).as_slice()),
        entry.get_attribute("cn", true)
    );
    assert_eq!(
        Some(values(&["fabpot@symfony.com", "fabien@potencier.com"]).as_slice()),
        entry.get_attribute("mail", true)
    );
}

#[test]
fn testLdapQueryIterator() {
    let _server = server_lock();
    let Some(config) = ldap_config("testLdapQueryIterator") else {
        return;
    };
    let ldap = bound(config);
    let query = ldap
        .query(
            "dc=symfony,dc=com",
            "(&(objectclass=person)(ou=Maintainers))",
            &PhpArray::new(),
        )
        .unwrap();
    let result = query.execute_collection().unwrap();
    let iterator = result.get_iterator().unwrap();
    let entry: &Entry = iterator.first().unwrap();
    assert_eq!(
        Some(values(&["Fabien Potencier"]).as_slice()),
        entry.get_attribute("cn", true)
    );
    assert_eq!(
        Some(values(&["fabpot@symfony.com", "fabien@potencier.com"]).as_slice()),
        entry.get_attribute("mail", true)
    );
}

#[test]
fn testLdapQueryWithoutBind() {
    let _server = server_lock();
    let Some(config) = ldap_config("testLdapQueryWithoutBind") else {
        return;
    };
    let ldap = Adapter::new(config);
    let query = ldap
        .query(
            "dc=symfony,dc=com",
            "(&(objectclass=person)(ou=Maintainers))",
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(
        Class::NotBound,
        query.execute_collection().unwrap_err().class
    );
}

#[test]
fn testLdapQueryScopeBase() {
    let _server = server_lock();
    let Some(config) = ldap_config("testLdapQueryScopeBase") else {
        return;
    };
    let ldap = bound(config);
    let query = ldap
        .query(
            "cn=Fabien Potencier,dc=symfony,dc=com",
            "(objectclass=*)",
            &array(&[("scope", Value::from(SCOPE_BASE))]),
        )
        .unwrap();
    let result = query.execute_collection().unwrap();
    let entry = result.offset_get(0).unwrap().unwrap();
    assert_eq!(1, result.count().unwrap());
    assert_eq!(
        Some(values(&["Fabien Potencier"]).as_slice()),
        entry.get_attribute("cn", true)
    );
}

#[test]
fn testLdapQueryScopeOneLevel() {
    let _server = server_lock();
    let Some(config) = ldap_config("testLdapQueryScopeOneLevel") else {
        return;
    };
    let ldap = bound(config);
    let one_level_result = ldap
        .query(
            "ou=Components,dc=symfony,dc=com",
            "(objectclass=*)",
            &array(&[("scope", Value::from(SCOPE_ONE))]),
        )
        .unwrap()
        .execute_collection()
        .unwrap();
    let subtree_count = ldap
        .query(
            "ou=Components,dc=symfony,dc=com",
            "(objectclass=*)",
            &PhpArray::new(),
        )
        .unwrap()
        .execute_collection()
        .unwrap()
        .count()
        .unwrap();

    assert_ne!(one_level_result.count().unwrap(), subtree_count);
    assert_eq!(1, one_level_result.count().unwrap());
    assert_eq!(
        Some(values(&["Ldap"]).as_slice()),
        one_level_result
            .offset_get(0)
            .unwrap()
            .unwrap()
            .get_attribute("ou", true)
    );
}

fn users_query(
    ldap: &Adapter,
    options: &[(&str, Value)],
) -> Arc<php2rs_rustfony_ldap::adapter::ext_ldap::Query> {
    let mut all = vec![("scope", Value::from(SCOPE_ONE))];
    all.extend(options.iter().cloned());
    ldap.query(
        "dc=symfony,dc=com",
        "(&(objectClass=applicationProcess)(cn=user*))",
        &array(&all),
    )
    .unwrap()
}

#[test]
fn testLdapPagination() {
    let _server = server_lock();
    let Some(config) = ldap_config("testLdapPagination") else {
        return;
    };
    let ldap = bound(config);
    let entries = setup_test_users(&ldap);

    let unpaged_query = users_query(&ldap, &[]);
    let fully_paged_query = users_query(&ldap, &[("pageSize", Value::Int(25))]);
    let paged_query = users_query(&ldap, &[("pageSize", Value::Int(5))]);

    let checked = (|| -> Result<(), php2rs_rustfony_ldap::Error> {
        // All four of the above queries should result in the 25 'users'
        // being returned
        assert_eq!(25, unpaged_query.execute_collection()?.count()?);
        assert_eq!(25, fully_paged_query.execute_collection()?.count()?);
        assert_eq!(25, paged_query.execute_collection()?.count()?);

        // They should also result in 1 or 25 / pageSize results
        assert_eq!(1, unpaged_query.get_resources().len());
        assert_eq!(1, fully_paged_query.get_resources().len());
        assert_eq!(5, paged_query.get_resources().len());

        // This last query is to ensure that we haven't botched the state
        // of our connection by not resetting pagination properly.
        let final_query = users_query(&ldap, &[]);
        assert_eq!(25, final_query.execute_collection()?.count()?);
        assert_eq!(1, final_query.get_resources().len());
        Ok(())
    })();
    if let Err(e) = checked {
        assert!(e.is_a("Symfony\\Component\\Ldap\\Exception\\LdapException"));
        eprintln!("testLdapPagination: skipped: Test LDAP server does not support pagination");
        return;
    }

    destroy_entries(&ldap, &entries);
}

fn setup_test_users(ldap: &Adapter) -> Vec<Entry> {
    let mut entries = Vec::new();

    // Create 25 'users' that we'll query for in different page sizes
    let em = ldap.entry_manager().unwrap();
    for i in 0..25 {
        let cn = format!("user{i}");
        let mut entry = Entry::with_dn(format!("cn={cn},dc=symfony,dc=com"));
        entry.set_attribute("objectClass", values(&["applicationProcess"]));
        entry.set_attribute("cn", values(&[&cn]));
        // ignored
        let _ = em.add(&entry);
        entries.push(entry);
    }

    entries
}

fn destroy_entries(ldap: &Adapter, entries: &[Entry]) {
    let em = ldap.entry_manager().unwrap();
    for entry in entries {
        em.remove(entry).unwrap();
    }
}

#[test]
fn testLdapPaginationLimits() {
    let _server = server_lock();
    let Some(config) = ldap_config("testLdapPaginationLimits") else {
        return;
    };
    let ldap = bound(config);
    let entries = setup_test_users(&ldap);

    let low_max_query = users_query(
        &ldap,
        &[("pageSize", Value::Int(10)), ("maxItems", Value::Int(5))],
    );
    let high_max_query = users_query(
        &ldap,
        &[("pageSize", Value::Int(10)), ("maxItems", Value::Int(13))],
    );

    let checked = (|| -> Result<(), php2rs_rustfony_ldap::Error> {
        assert_eq!(5, low_max_query.execute_collection()?.count()?);
        assert_eq!(13, high_max_query.execute_collection()?.count()?);

        assert_eq!(1, low_max_query.get_resources().len());
        assert_eq!(2, high_max_query.get_resources().len());
        Ok(())
    })();
    if let Err(e) = checked {
        assert!(e.is_a("Symfony\\Component\\Ldap\\Exception\\LdapException"));
        eprintln!(
            "testLdapPaginationLimits: skipped: Test LDAP server does not support pagination"
        );
        return;
    }

    destroy_entries(&ldap, &entries);
}

#[test]
fn testCollectionWithEmptyPages() {
    let _server = server_lock();
    let Some(config) = ldap_config("testCollectionWithEmptyPages") else {
        return;
    };
    let ldap = bound(config);
    let page = |filter: &str| {
        let query = ldap
            .query(
                "dc=symfony,dc=com",
                filter,
                &array(&[("scope", Value::from(SCOPE_ONE))]),
            )
            .unwrap();
        query.execute_collection().unwrap();
        query.get_resource(0).unwrap()
    };
    let empty_page = page("(cn=Unknown)");
    let page = page("(cn=Fabien Potencier)");

    let query = ldap
        .query("dc=symfony,dc=com", "(cn=*)", &PhpArray::new())
        .unwrap();
    query.set_resources(vec![empty_page.clone(), page, empty_page]);
    let collection = query.execute_collection().unwrap();

    assert_eq!(1, collection.count().unwrap());
    assert_eq!(1, collection.to_array().unwrap().len());
    assert_eq!(
        Some(values(&["Fabien Potencier"]).as_slice()),
        collection
            .offset_get(0)
            .unwrap()
            .unwrap()
            .get_attribute("cn", true)
    );
}

#[test]
fn testLdapPaginationLimitsReturnEachEntryOnce() {
    let _server = server_lock();
    let Some(config) = ldap_config("testLdapPaginationLimitsReturnEachEntryOnce") else {
        return;
    };
    let ldap = bound(config);
    let entries = setup_test_users(&ldap);

    let query = users_query(
        &ldap,
        &[("pageSize", Value::Int(10)), ("maxItems", Value::Int(13))],
    );
    let result = query.execute_collection().and_then(|c| c.to_array());
    destroy_entries(&ldap, &entries);

    let dns: std::collections::HashSet<String> = result
        .unwrap()
        .iter()
        .map(|entry| entry.get_dn().to_owned())
        .collect();
    assert_eq!(13, dns.len());
}
