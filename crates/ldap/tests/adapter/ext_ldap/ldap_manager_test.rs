//! Port of Symfony\Component\Ldap\Tests\Adapter\ExtLdap\LdapManagerTest.php
//! (group `integration`: skipped without `LDAP_HOST` and `LDAP_PORT`).
//!
//! Upstream: symfony/ldap Tests/Adapter/ExtLdap/LdapManagerTest.php

use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::value::{PhpArray, PhpString};
use php2rs_rustfony_ldap::adapter::ext_ldap::update_operation::{
    LDAP_MODIFY_BATCH_ADD, LDAP_MODIFY_BATCH_REMOVE, LDAP_MODIFY_BATCH_REMOVE_ALL,
    LDAP_MODIFY_BATCH_REPLACE,
};
use php2rs_rustfony_ldap::adapter::ext_ldap::{Adapter, Collection, EntryManager, UpdateOperation};
use php2rs_rustfony_ldap::adapter::{AdapterInterface, CollectionInterface, EntryManagerInterface};
use php2rs_rustfony_ldap::exception::Class;
use php2rs_rustfony_ldap::{Entry, Error};

use crate::support::{ldap_config, server_lock};

/// The test case: the server lock and the bound adapter of `setUp()`.
struct Case {
    _server: MutexGuard<'static, ()>,
    config: PhpArray,
    adapter: Adapter,
}

fn set_up(test: &str) -> Option<Case> {
    let server = server_lock();
    let config = ldap_config(test)?;
    let adapter = Adapter::new(config.clone());
    adapter
        .get_connection()
        .unwrap()
        .bind(Some("cn=admin,dc=symfony,dc=com"), Some("symfony"))
        .unwrap();
    Some(Case {
        _server: server,
        config,
        adapter,
    })
}

impl Case {
    fn execute_search_query(&self, expected_results: usize) -> Arc<Collection> {
        let results = self
            .adapter
            .query(
                "dc=symfony,dc=com",
                "(objectclass=person)",
                &PhpArray::new(),
            )
            .unwrap()
            .execute_collection()
            .unwrap();
        assert_eq!(expected_results, results.count().unwrap());
        results
    }

    fn first(&self) -> Entry {
        self.execute_search_query(1).offset_get(0).unwrap().unwrap()
    }
}

fn values(values: &[&str]) -> Vec<PhpString> {
    values.iter().map(|v| PhpString::from(*v)).collect()
}

fn person(dn: &str, sn: Option<&str>) -> Entry {
    let mut entry = Entry::with_dn(dn);
    if let Some(sn) = sn {
        entry.set_attribute("sn", values(&[sn]));
    }
    entry.set_attribute("objectclass", values(&["inetOrgPerson"]));
    entry
}

fn assert_class(result: Result<(), Error>, class: &Class) {
    let error = result.unwrap_err();
    assert!(error.is_a(&class.name()), "{error:?}");
}

#[test]
fn testLdapAddAndRemove() {
    let Some(case) = set_up("testLdapAddAndRemove") else {
        return;
    };
    case.execute_search_query(1);

    let entry = person("cn=Charles Sarrazin,dc=symfony,dc=com", Some("csarrazi"));

    let em = case.adapter.entry_manager().unwrap();
    em.add(&entry).unwrap();

    case.execute_search_query(2);

    em.remove(&entry).unwrap();
    case.execute_search_query(1);
}

#[test]
fn testLdapAddInvalidEntry() {
    let Some(case) = set_up("testLdapAddInvalidEntry") else {
        return;
    };
    case.execute_search_query(1);

    // The entry is missing a subject name
    let entry = person("cn=Charles Sarrazin,dc=symfony,dc=com", None);

    let em = case.adapter.entry_manager().unwrap();
    assert_class(em.add(&entry), &Class::Ldap);
}

#[test]
fn testLdapAddDouble() {
    let Some(case) = set_up("testLdapAddDouble") else {
        return;
    };
    case.execute_search_query(1);

    let entry = person("cn=Elsa Amrouche,dc=symfony,dc=com", Some("eamrouche"));

    let em = case.adapter.entry_manager().unwrap();
    em.add(&entry).unwrap();
    let second = em.add(&entry);
    em.remove(&entry).unwrap();
    assert_class(second, &Class::Ldap);
}

#[test]
fn testLdapUpdate() {
    let Some(case) = set_up("testLdapUpdate") else {
        return;
    };
    let entry = case.first();
    assert!(entry.get_attribute("email", true).is_none());

    let em = case.adapter.entry_manager().unwrap();
    em.update(&entry).unwrap();

    let mut entry = case.first();
    assert!(entry.get_attribute("email", true).is_none());

    entry.remove_attribute("email");
    em.update(&entry).unwrap();

    let entry = case.first();
    assert!(entry.get_attribute("email", true).is_none());
}

/// `$em->applyOperations($dn, [new UpdateOperation(REPLACE, ...)])`.
fn change_elsewhere(em: &EntryManager, dn: &str, attribute: &str) {
    let operation = UpdateOperation::new(
        LDAP_MODIFY_BATCH_REPLACE,
        attribute,
        Some(values(&["Changed by someone else"])),
    )
    .unwrap();
    em.apply_operations(dn, [operation]).unwrap();
}

#[test]
fn testLdapUpdateSendsOnlyChangedAttributes() {
    let Some(case) = set_up("testLdapUpdateSendsOnlyChangedAttributes") else {
        return;
    };
    let em = case.adapter.entry_manager().unwrap();
    let mut entry = case.first();
    let dn = entry.get_dn().to_owned();
    change_elsewhere(&em, &dn, "description");

    entry.set_attribute("givenName", values(&["Fabien"]));
    let updated = em.update(&entry);
    let result = case.first();

    em.update(&Entry::new(
        dn,
        [
            ("givenName", vec!["Fabien Potencier"]),
            ("description", vec!["Founder and project lead @Symfony"]),
        ],
    ))
    .unwrap();
    updated.unwrap();
    assert_eq!(
        result.get_attribute("givenName", false).unwrap(),
        values(&["Fabien"])
    );
    assert_eq!(
        result.get_attribute("description", false).unwrap(),
        values(&["Changed by someone else"])
    );
}

#[test]
fn testLdapUpdateSameEntryTwice() {
    let Some(case) = set_up("testLdapUpdateSameEntryTwice") else {
        return;
    };
    let em = case.adapter.entry_manager().unwrap();
    let dn = case.first().get_dn().to_owned();
    let entry = Entry::new(dn.as_str(), [("description", vec!["Written by the app"])]);

    em.update(&entry).unwrap();
    change_elsewhere(&em, &dn, "description");
    let updated = em.update(&entry);
    let result = case.first();

    em.update(&Entry::new(
        dn,
        [("description", vec!["Founder and project lead @Symfony"])],
    ))
    .unwrap();
    updated.unwrap();
    assert_eq!(
        result.get_attribute("description", false).unwrap(),
        values(&["Written by the app"])
    );
}

#[test]
fn testLdapUpdateAfterAdd() {
    let Some(case) = set_up("testLdapUpdateAfterAdd") else {
        return;
    };
    let em = case.adapter.entry_manager().unwrap();
    let entry = person("cn=Charles Sarrazin,dc=symfony,dc=com", Some("csarrazi"));
    em.add(&entry).unwrap();

    change_elsewhere(&em, entry.get_dn(), "sn");
    let updated = em.update(&entry);
    let result = case
        .adapter
        .query(
            "dc=symfony,dc=com",
            "(cn=Charles Sarrazin)",
            &PhpArray::new(),
        )
        .unwrap()
        .execute_collection()
        .unwrap()
        .offset_get(0)
        .unwrap()
        .unwrap();

    em.remove(&entry).unwrap();
    updated.unwrap();
    assert_eq!(
        result.get_attribute("sn", false).unwrap(),
        values(&["csarrazi"])
    );
}

#[test]
fn testLdapUnboundAdd() {
    let Some(case) = set_up("testLdapUnboundAdd") else {
        return;
    };
    let adapter = Adapter::new(case.config);
    let em = adapter.entry_manager().unwrap();
    assert_class(em.add(&Entry::with_dn("")), &Class::NotBound);
}

#[test]
fn testLdapUnboundRemove() {
    let Some(case) = set_up("testLdapUnboundRemove") else {
        return;
    };
    let adapter = Adapter::new(case.config);
    let em = adapter.entry_manager().unwrap();
    assert_class(em.remove(&Entry::with_dn("")), &Class::NotBound);
}

#[test]
fn testLdapUnboundUpdate() {
    let Some(case) = set_up("testLdapUnboundUpdate") else {
        return;
    };
    let adapter = Adapter::new(case.config);
    let em = adapter.entry_manager().unwrap();
    assert_class(em.update(&Entry::with_dn("")), &Class::NotBound);
}

#[test]
fn testLdapRename() {
    let Some(case) = set_up("testLdapRename") else {
        return;
    };
    let entry = case.first();

    let entry_manager = case.adapter.entry_manager().unwrap();
    entry_manager.rename(&entry, "cn=Kevin", true).unwrap();

    let renamed_entry = case.first();
    assert_eq!(renamed_entry.get_attribute("cn", true).unwrap()[0], "Kevin");

    let old_rdn = entry.get_attribute("cn", true).unwrap()[0]
        .to_string_lossy()
        .into_owned();
    entry_manager
        .rename(&renamed_entry, &format!("cn={old_rdn}"), true)
        .unwrap();
    case.execute_search_query(1);
}

#[test]
fn testLdapRenameWithoutRemovingOldRdn() {
    let Some(case) = set_up("testLdapRenameWithoutRemovingOldRdn") else {
        return;
    };
    let entry = case.first();

    let entry_manager = case.adapter.entry_manager().unwrap();
    entry_manager.rename(&entry, "cn=Kevin", false).unwrap();

    let new_entry = case.first();

    let original_cn = entry.get_attribute("cn", true).unwrap()[0].clone();

    let cn = new_entry.get_attribute("cn", true).unwrap().to_vec();
    entry_manager
        .rename(
            &new_entry,
            &format!("cn={}", original_cn.to_string_lossy()),
            true,
        )
        .unwrap();
    assert!(cn.contains(&original_cn));
    assert!(cn.contains(&PhpString::from("Kevin")));
}

#[test]
fn testLdapAddRemoveAttributeValues() {
    let Some(case) = set_up("testLdapAddRemoveAttributeValues") else {
        return;
    };
    let entry_manager = case.adapter.entry_manager().unwrap();

    let entry = case.first();

    entry_manager
        .add_attribute_values(
            &entry,
            "mail",
            &values(&["fabpot@example.org", "fabpot2@example.org"]),
        )
        .unwrap();

    let new_entry = case.first();
    assert_eq!(4, new_entry.get_attribute("mail", true).unwrap().len());

    entry_manager
        .remove_attribute_values(
            &new_entry,
            "mail",
            &values(&["fabpot@example.org", "fabpot2@example.org"]),
        )
        .unwrap();

    let new_new_entry = case.first();
    assert_eq!(2, new_new_entry.get_attribute("mail", true).unwrap().len());
}

#[test]
fn testLdapRemoveAttributeValuesError() {
    let Some(case) = set_up("testLdapRemoveAttributeValuesError") else {
        return;
    };
    let entry_manager = case.adapter.entry_manager().unwrap();

    let entry = case.first();

    assert_class(
        entry_manager.remove_attribute_values(&entry, "mail", &values(&["fabpot@example.org"])),
        &Class::Ldap,
    );
}

#[test]
fn testLdapAddAttributeValuesError() {
    let Some(case) = set_up("testLdapAddAttributeValuesError") else {
        return;
    };
    let entry_manager = case.adapter.entry_manager().unwrap();

    let entry = case.first();

    let mail = entry.get_attribute("mail", true).unwrap().to_vec();
    assert_class(
        entry_manager.add_attribute_values(&entry, "mail", &mail),
        &Class::Ldap,
    );
}

#[test]
fn testLdapApplyOperationsRemoveAll() {
    let Some(case) = set_up("testLdapApplyOperationsRemoveAll") else {
        return;
    };
    let entry_manager = case.adapter.entry_manager().unwrap();

    let entry = case.first();

    entry_manager
        .apply_operations(
            entry.get_dn(),
            [UpdateOperation::new(LDAP_MODIFY_BATCH_REMOVE_ALL, "mail", None).unwrap()],
        )
        .unwrap();

    let entry = case.first();
    assert!(entry.get_attribute("mail", true).is_none());

    entry_manager
        .add_attribute_values(
            &entry,
            "mail",
            &values(&["fabpot@symfony.com", "fabien@potencier.com"]),
        )
        .unwrap();
}

#[test]
fn testLdapApplyOperationsRemoveAllWithArrayError() {
    let Some(case) = set_up("testLdapApplyOperationsRemoveAllWithArrayError") else {
        return;
    };
    let _entry = case.first();

    let error =
        UpdateOperation::new(LDAP_MODIFY_BATCH_REMOVE_ALL, "mail", Some(Vec::new())).unwrap_err();
    assert_eq!(Class::UpdateOperation, error.class);
}

#[test]
fn testLdapApplyOperationsWithWrongConstantError() {
    let Some(case) = set_up("testLdapApplyOperationsWithWrongConstantError") else {
        return;
    };
    let _entry = case.first();

    let error = UpdateOperation::new(512, "mail", Some(Vec::new())).unwrap_err();
    assert_eq!(Class::UpdateOperation, error.class);
}

fn add_operations() -> Vec<UpdateOperation> {
    vec![
        UpdateOperation::new(
            LDAP_MODIFY_BATCH_ADD,
            "mail",
            Some(values(&["fabpot@example.org", "fabpot2@example.org"])),
        )
        .unwrap(),
        UpdateOperation::new(
            LDAP_MODIFY_BATCH_ADD,
            "mail",
            Some(values(&["fabpot3@example.org", "fabpot4@example.org"])),
        )
        .unwrap(),
    ]
}

fn remove_operations() -> Vec<UpdateOperation> {
    vec![
        UpdateOperation::new(
            LDAP_MODIFY_BATCH_REMOVE,
            "mail",
            Some(values(&["fabpot@example.org", "fabpot2@example.org"])),
        )
        .unwrap(),
        UpdateOperation::new(
            LDAP_MODIFY_BATCH_REMOVE,
            "mail",
            Some(values(&["fabpot3@example.org", "fabpot4@example.org"])),
        )
        .unwrap(),
    ]
}

#[test]
fn testApplyOperationsAddRemoveAttributeValues() {
    let Some(case) = set_up("testApplyOperationsAddRemoveAttributeValues") else {
        return;
    };
    let entry_manager = case.adapter.entry_manager().unwrap();

    let entry = case.first();

    entry_manager
        .apply_operations(entry.get_dn(), add_operations())
        .unwrap();

    let new_entry = case.first();
    assert_eq!(6, new_entry.get_attribute("mail", true).unwrap().len());

    entry_manager
        .apply_operations(entry.get_dn(), remove_operations())
        .unwrap();

    let new_new_entry = case.first();
    assert_eq!(2, new_new_entry.get_attribute("mail", true).unwrap().len());
}

#[test]
fn testUpdateOperationsWithIterator() {
    let Some(case) = set_up("testUpdateOperationsWithIterator") else {
        return;
    };
    let iterator_add = add_operations().into_iter();
    let iterator_remove = remove_operations().into_iter();

    let entry_manager = case.adapter.entry_manager().unwrap();

    let entry = case.first();

    entry_manager
        .apply_operations(entry.get_dn(), iterator_add)
        .unwrap();

    let new_entry = case.first();
    assert_eq!(6, new_entry.get_attribute("mail", true).unwrap().len());

    entry_manager
        .apply_operations(entry.get_dn(), iterator_remove)
        .unwrap();

    let new_new_entry = case.first();
    assert_eq!(2, new_new_entry.get_attribute("mail", true).unwrap().len());
}

#[test]
fn testUpdateOperationsThrowsExceptionWhenAddedDuplicatedValue() {
    let Some(case) = set_up("testUpdateOperationsThrowsExceptionWhenAddedDuplicatedValue") else {
        return;
    };
    let duplicate_iterator = [
        UpdateOperation::new(
            LDAP_MODIFY_BATCH_ADD,
            "mail",
            Some(values(&["fabpot@example.org"])),
        )
        .unwrap(),
        UpdateOperation::new(
            LDAP_MODIFY_BATCH_ADD,
            "mail",
            Some(values(&["fabpot@example.org"])),
        )
        .unwrap(),
    ];

    let entry_manager = case.adapter.entry_manager().unwrap();

    let entry = case.first();

    assert_class(
        entry_manager.apply_operations(entry.get_dn(), duplicate_iterator),
        &Class::UpdateOperation,
    );
}

#[test]
fn testLdapMove() {
    let Some(case) = set_up("testLdapMove") else {
        return;
    };
    let entry = case.first();
    assert!(!entry.get_dn().contains("ou=Ldap"));

    let entry_manager = case.adapter.entry_manager().unwrap();
    entry_manager
        .move_entry(&entry, "ou=Ldap,ou=Components,dc=symfony,dc=com")
        .unwrap();

    let moved_entry = case.first();
    assert!(moved_entry.get_dn().contains("ou=Ldap"));

    // Move back entry
    entry_manager
        .move_entry(&moved_entry, "dc=symfony,dc=com")
        .unwrap();
}
