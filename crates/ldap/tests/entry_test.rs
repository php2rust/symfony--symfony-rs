//! Port of Symfony\Component\Ldap\Tests\EntryTest.php.
//!
//! Upstream: symfony/ldap Tests/EntryTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_ldap::Entry;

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

/// An array of attributes, each with one value.
fn attributes<'a>(
    attributes: impl IntoIterator<Item = &'a (String, Vec<PhpString>)>,
) -> Vec<(&'a str, String)> {
    attributes
        .into_iter()
        .map(|(name, values)| {
            assert_eq!(1, values.len());
            (name.as_str(), values[0].to_string_lossy().into_owned())
        })
        .collect()
}

#[test]
fn testChangedAttributes() {
    let mut entry = Entry::new(
        "cn=fabpot,dc=symfony,dc=com",
        [("mail", vec!["fabpot@symfony.com"]), ("sn", vec!["fabpot"])],
    );
    let mail = ("mail", "fabpot@symfony.com".to_owned());

    assert_eq!(
        vec![mail.clone(), ("sn", "fabpot".to_owned())],
        attributes(entry.get_changed_attributes())
    );

    entry.mark_as_unchanged();
    assert_eq!(0, entry.get_changed_attributes().count());

    entry.set_attribute("givenName", vec![PhpString::from("Fabien")]);
    entry.set_attribute("sn", vec![PhpString::from("potencier")]);
    entry.remove_attribute("givenName");

    let sn = ("sn", "potencier".to_owned());
    assert_eq!(vec![sn.clone()], attributes(entry.get_changed_attributes()));
    assert_eq!(vec![mail, sn], attributes(entry.get_attributes()));

    // Not upstream: the unchanged attributes stay after `serialize()`.
    let entry = Entry::from_properties(&entry.properties()).unwrap();
    assert_eq!(1, entry.get_changed_attributes().count());
}

#[test]
fn testChangedAttributesOfAnEntrySerializedByPreviousVersions() {
    let property = |name: &str| format!("\0Symfony\\Component\\Ldap\\Entry\0{name}");
    let mut mail = PhpArray::new();
    mail.insert(
        "mail",
        Value::Array(PhpArray::list([Value::from("fabpot@symfony.com")])),
    );
    let mut lower_map = PhpArray::new();
    lower_map.insert("mail", Value::from("mail"));
    let mut properties = PhpArray::new();
    properties.insert(property("attributes").as_str(), Value::Array(mail));
    properties.insert(property("lowerMap").as_str(), Value::Array(lower_map));
    properties.insert(
        property("dn").as_str(),
        Value::from("cn=fabpot,dc=symfony,dc=com"),
    );
    let entry = Entry::from_properties(&properties).unwrap();

    assert_eq!("cn=fabpot,dc=symfony,dc=com", entry.get_dn());
    assert_eq!(
        vec![("mail", "fabpot@symfony.com".to_owned())],
        attributes(entry.get_changed_attributes())
    );
}
