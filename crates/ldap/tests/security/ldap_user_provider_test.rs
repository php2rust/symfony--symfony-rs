//! Port of Symfony\Component\Ldap\Tests\Security\LdapUserProviderTest.php.
//!
//! Upstream: symfony/ldap Tests/Security/LdapUserProviderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_ldap::exception::Class;
use php2rs_rustfony_ldap::security::ldap_user_provider::{DefaultRoles, LdapUserProviderOptions};
use php2rs_rustfony_ldap::security::{
    LdapUser, LdapUserProvider, MemberOfRoles, RoleFetcherInterface,
};
use php2rs_rustfony_ldap::{Entry, Error as LdapError, LdapInterface};
use symfony_security_core::Error;
use symfony_security_core::exception::Class as SecurityClass;
use symfony_security_core::user::user_interface::UserInterface;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use crate::support::{MockCollection, MockLdap, MockQuery, array, list, lock};

const BASE_DN: &str = "ou=MyBusiness,dc=symfony,dc=com";

fn options(
    uid_key: &str,
    filter: &str,
    password_attribute: Option<&str>,
    extra_fields: &[&str],
) -> LdapUserProviderOptions {
    LdapUserProviderOptions {
        uid_key: Some(uid_key.to_owned()),
        filter: Some(filter.to_owned()),
        password_attribute: password_attribute.map(str::to_owned),
        extra_fields: extra_fields.iter().map(|f| (*f).to_owned()).collect(),
        ..LdapUserProviderOptions::default()
    }
}

/// The mocks of a test: the collection, the query, the LDAP service.
struct Mocks {
    result: Arc<MockCollection>,
    query: Arc<MockQuery>,
    ldap: Arc<MockLdap>,
}

fn mocks(count: usize, entry: Option<Entry>, ldap: MockLdap) -> Mocks {
    let result = MockCollection::new(count, entry.into_iter().collect());
    let query = MockQuery::new(Arc::clone(&result) as _);
    let ldap = Arc::new(ldap.query_returns(Arc::clone(&query) as _));
    Mocks {
        result,
        query,
        ldap,
    }
}

impl Mocks {
    fn provider(&self, options: LdapUserProviderOptions) -> LdapUserProvider {
        LdapUserProvider::new(
            Arc::clone(&self.ldap) as Arc<dyn LdapInterface>,
            BASE_DN,
            options,
        )
    }

    /// The `expects($this->once())` of the test.
    fn assert_once(&self, offset_get: bool) {
        assert_eq!(1, *lock(&self.query.executed));
        assert_eq!(1, *lock(&self.result.count_calls));
        assert_eq!(1, lock(&self.ldap.escapes).len());
        assert_eq!(1, lock(&self.ldap.queries).len());
        if offset_get {
            assert_eq!(vec![0], *lock(&self.result.offset_get_calls));
        }
    }
}

fn entry(dn: &str, attributes: &[(&str, &[&str])]) -> Entry {
    Entry::new(dn, attributes.iter().map(|(k, v)| (*k, v.to_vec())))
}

fn assert_class(error: &Error, class: &str) {
    assert!(error.is_a(class), "{error:?}");
}

#[test]
fn testLoadUserByIdentifierFailsIfCantConnectToLdap() {
    let ldap = Arc::new(MockLdap {
        bind: Box::new(|_, _| Err(LdapError::empty(Class::Connection))),
        ..MockLdap::default()
    });

    let provider = LdapUserProvider::new(
        Arc::clone(&ldap) as Arc<dyn LdapInterface>,
        BASE_DN,
        LdapUserProviderOptions::default(),
    );
    let error = provider.load_user_by_identifier("foo").unwrap_err();
    assert_class(
        &error,
        "Symfony\\Component\\Ldap\\Exception\\ConnectionException",
    );
    assert_eq!(1, ldap.bind_calls());
}

#[test]
fn testLoadUserByIdentifierFailsIfNoLdapEntries() {
    let mocks = mocks(0, None, MockLdap::default().escape_returns("foo"));
    let provider = mocks.provider(LdapUserProviderOptions::default());
    let error = provider.load_user_by_identifier("foo").unwrap_err();
    assert!(matches!(error.class, SecurityClass::UserNotFound(_)));
    mocks.assert_once(false);
}

#[test]
fn testLoadUserByIdentifierFailsIfMoreThanOneLdapEntry() {
    let mocks = mocks(2, None, MockLdap::default().escape_returns("foo"));
    let provider = mocks.provider(LdapUserProviderOptions::default());
    let error = provider.load_user_by_identifier("foo").unwrap_err();
    assert!(matches!(error.class, SecurityClass::UserNotFound(_)));
    mocks.assert_once(false);
}

#[test]
fn testLoadUserByIdentifierFailsIfMoreThanOneLdapPasswordsInEntry() {
    let mocks = mocks(
        1,
        Some(entry(
            "foo",
            &[
                ("sAMAccountName", &["foo"]),
                ("userpassword", &["bar", "baz"]),
            ],
        )),
        MockLdap::default().escape_returns("foo"),
    );
    let provider = mocks.provider(options(
        "sAMAccountName",
        "({uid_key}={user_identifier})",
        Some("userpassword"),
        &[],
    ));
    let error = provider.load_user_by_identifier("foo").unwrap_err();
    assert!(matches!(error.class, SecurityClass::InvalidArgument));
    mocks.assert_once(true);
}

#[test]
fn testLoadUserByIdentifierFailsIfEntryHasNoUidKeyAttribute() {
    let mocks = mocks(
        1,
        Some(entry("foo", &[])),
        MockLdap::default().escape_returns("foo"),
    );
    let provider = mocks.provider(options(
        "sAMAccountName",
        "({uid_key}={user_identifier})",
        None,
        &[],
    ));
    let error = provider.load_user_by_identifier("foo").unwrap_err();
    assert!(matches!(error.class, SecurityClass::UserNotFound(_)));
    mocks.assert_once(true);
}

#[test]
fn testLoadUserByIdentifierFailsIfEntryHasNoPasswordAttribute() {
    let mocks = mocks(
        1,
        Some(entry("foo", &[("sAMAccountName", &["foo"])])),
        MockLdap::default().escape_returns("foo"),
    );
    let provider = mocks.provider(options(
        "sAMAccountName",
        "({uid_key}={user_identifier})",
        Some("userpassword"),
        &[],
    ));
    let error = provider.load_user_by_identifier("foo").unwrap_err();
    assert!(matches!(error.class, SecurityClass::InvalidArgument));
    mocks.assert_once(true);
}

#[test]
fn testLoadUserByIdentifierIsSuccessfulWithoutPasswordAttribute() {
    let mocks = mocks(
        1,
        Some(entry("foo", &[("sAMAccountName", &["foo"])])),
        MockLdap::default().escape_returns("foo"),
    );
    let provider = mocks.provider(LdapUserProviderOptions::default());
    let user = provider.load_user_by_identifier("foo").unwrap();
    assert!(LdapUser::of(&user).is_some());
    mocks.assert_once(true);
}

#[test]
fn testLoadUserByIdentifierIsSuccessfulWithoutPasswordAttributeAndWrongCase() {
    let mocks = mocks(
        1,
        Some(entry("foo", &[("sAMAccountName", &["foo"])])),
        MockLdap::default().escape_returns("Foo"),
    );
    let provider = mocks.provider(LdapUserProviderOptions::default());
    assert_eq!(
        "foo",
        provider
            .load_user_by_identifier("Foo")
            .unwrap()
            .get_user_identifier()
    );
    mocks.assert_once(true);
}

#[test]
fn testLoadUserByIdentifierIsSuccessfulWithPasswordAttribute() {
    let mocks = mocks(
        1,
        Some(entry(
            "foo",
            &[
                ("sAMAccountName", &["foo"]),
                ("userpassword", &["bar"]),
                ("email", &["elsa@symfony.com"]),
            ],
        )),
        MockLdap::default().escape_returns("foo"),
    );
    let provider = mocks.provider(options(
        "sAMAccountName",
        "({uid_key}={user_identifier})",
        Some("userpassword"),
        &["email"],
    ));
    let user = provider.load_user_by_identifier("foo").unwrap();
    assert!(LdapUser::of(&user).is_some());
    mocks.assert_once(true);
}

#[test]
fn testLoadUserByIdentifierIsSuccessfulWithMultipleExtraAttributes() {
    let member_of = [
        "cn=foo,ou=MyBusiness,dc=symfony,dc=com",
        "cn=bar,ou=MyBusiness,dc=symfony,dc=com",
    ];
    let mocks = mocks(
        1,
        Some(entry(
            "foo",
            &[
                ("sAMAccountName", &["foo"]),
                ("userpassword", &["bar"]),
                ("memberOf", &member_of),
            ],
        )),
        MockLdap::default().escape_returns("foo"),
    );
    let provider = mocks.provider(options(
        "sAMAccountName",
        "({uid_key}={user_identifier})",
        Some("userpassword"),
        &["memberOf"],
    ));
    let user = provider.load_user_by_identifier("foo").unwrap();
    let user = LdapUser::of(&user).unwrap();
    assert_eq!(
        &array(&[("memberOf", list(&member_of))]),
        user.get_extra_fields()
    );
    mocks.assert_once(true);
}

#[test]
fn testLoadUserByIdentifierFetchesUidKeyAndPasswordAttributeWithExtraFields() {
    let mocks = mocks(
        1,
        Some(entry(
            "uid=alice,ou=MyBusiness,dc=symfony,dc=com",
            &[
                ("uid", &["alice"]),
                ("userpassword", &["bar"]),
                ("memberOf", &["cn=foo,ou=MyBusiness,dc=symfony,dc=com"]),
            ],
        )),
        MockLdap::default().escape_argument(),
    );
    let provider = mocks.provider(options(
        "uid",
        "(|({uid_key}={user_identifier})(mail={user_identifier}))",
        Some("userpassword"),
        &["memberOf"],
    ));
    let user = provider
        .load_user_by_identifier("alice@symfony.com")
        .unwrap();
    assert_eq!("alice", user.get_user_identifier());
    assert_eq!(
        Some("bar".to_owned()),
        LdapUser::of(&user).unwrap().password()
    );
    mocks.assert_once(true);
    assert_eq!(
        vec![(
            BASE_DN.to_owned(),
            "(|(uid=alice@symfony.com)(mail=alice@symfony.com))".to_owned(),
            array(&[("filter", list(&["uid", "userpassword", "memberOf"]))]),
        )],
        *lock(&mocks.ldap.queries)
    );
}

#[test]
fn testLoadUserByIdentifierUsesTheSingleUidOfTheEntry() {
    let mocks = mocks(
        1,
        Some(entry(
            "uid=alice,ou=MyBusiness,dc=symfony,dc=com",
            &[("uid", &["alice"]), ("mail", &["alice@symfony.com"])],
        )),
        MockLdap::default().escape_argument(),
    );
    let provider = mocks.provider(options(
        "uid",
        "(|({uid_key}={user_identifier})(mail={user_identifier}))",
        None,
        &[],
    ));
    assert_eq!(
        "alice",
        provider
            .load_user_by_identifier("alice@symfony.com")
            .unwrap()
            .get_user_identifier()
    );
    mocks.assert_once(true);
    assert_eq!(
        vec![(
            BASE_DN.to_owned(),
            "(|(uid=alice@symfony.com)(mail=alice@symfony.com))".to_owned(),
            array(&[("filter", Value::from("*"))]),
        )],
        *lock(&mocks.ldap.queries)
    );
}

#[test]
fn testLoadUserByIdentifierReadsTheUidKeyAttributeCaseInsensitively() {
    let mocks = mocks(
        1,
        Some(entry(
            "cn=alice,ou=MyBusiness,dc=symfony,dc=com",
            &[("sAMAccountName", &["alice"])],
        )),
        MockLdap::default().escape_argument(),
    );
    let provider = mocks.provider(LdapUserProviderOptions {
        uid_key: Some("samaccountname".to_owned()),
        ..LdapUserProviderOptions::default()
    });
    assert_eq!(
        "alice",
        provider
            .load_user_by_identifier("Alice")
            .unwrap()
            .get_user_identifier()
    );
    mocks.assert_once(true);
}

#[test]
fn testLoadUserByIdentifierUsesTheUidThatMatchesTheIdentifierWhenTheEntryHasSeveral() {
    let mocks = mocks(
        1,
        Some(entry(
            "uid=alice,ou=MyBusiness,dc=symfony,dc=com",
            &[("uid", &["bob", "Alice"])],
        )),
        MockLdap::default().escape_argument(),
    );
    let provider = mocks.provider(options("uid", "({uid_key}={user_identifier})", None, &[]));
    assert_eq!(
        "Alice",
        provider
            .load_user_by_identifier("alice")
            .unwrap()
            .get_user_identifier()
    );
    mocks.assert_once(true);
}

#[test]
fn testLoadUserByIdentifierFailsIfNoneOfTheUidsOfTheEntryMatchesTheIdentifier() {
    let mocks = mocks(
        1,
        Some(entry(
            "uid=alice,ou=MyBusiness,dc=symfony,dc=com",
            &[("uid", &["alice", "bob"]), ("mail", &["alice@symfony.com"])],
        )),
        MockLdap::default().escape_argument(),
    );
    let provider = mocks.provider(options(
        "uid",
        "(|({uid_key}={user_identifier})(mail={user_identifier}))",
        None,
        &[],
    ));
    let error = provider
        .load_user_by_identifier("alice@symfony.com")
        .unwrap_err();
    assert!(matches!(error.class, SecurityClass::UserNotFound(_)));
    mocks.assert_once(true);
}

#[test]
fn testRefreshUserShouldReturnUserWithSameProperties() {
    let ldap = Arc::new(MockLdap::default());
    let provider = LdapUserProvider::new(
        ldap,
        BASE_DN,
        options(
            "sAMAccountName",
            "({uid_key}={user_identifier})",
            Some("userpassword"),
            &["email"],
        ),
    );

    let user = LdapUser::new(
        Entry::with_dn("foo"),
        "foo",
        Some("bar"),
        vec!["ROLE_DUMMY".to_owned()],
        array(&[("email", Value::from("foo@symfony.com"))]),
    )
    .unwrap()
    .into_ref();

    let refreshed = provider.refresh_user(&user).unwrap();
    let (user, refreshed) = (
        LdapUser::of(&user).unwrap(),
        LdapUser::of(&refreshed).unwrap(),
    );
    // assertEquals: the same properties (objects compare by their properties).
    assert_eq!(
        (
            user.get_entry(),
            user.get_user_identifier(),
            user.password(),
            user.get_roles(),
            user.get_extra_fields()
        ),
        (
            refreshed.get_entry(),
            refreshed.get_user_identifier(),
            refreshed.password(),
            refreshed.get_roles(),
            refreshed.get_extra_fields()
        )
    );
}

/// The role fetcher stub of the test.
#[derive(Debug)]
struct RoleFetcherStub;

impl RoleFetcherInterface for RoleFetcherStub {
    fn fetch_roles(&self, _entry: &Entry) -> Vec<String> {
        vec!["ROLE_FOO".to_owned(), "ROLE_BAR".to_owned()]
    }
}

#[test]
fn testLoadUserWithCorrectRoles() {
    // Given
    let mocks = mocks(
        1,
        Some(entry("foo", &[("sAMAccountName", &["foo"])])),
        MockLdap::default().escape_returns("foo"),
    );
    let provider = mocks.provider(LdapUserProviderOptions {
        default_roles: DefaultRoles::Fetcher(Arc::new(RoleFetcherStub)),
        ..LdapUserProviderOptions::default()
    });

    // When
    let user = provider.load_user_by_identifier("foo").unwrap();

    // Then
    assert!(LdapUser::of(&user).is_some());
    assert_eq!(vec!["ROLE_FOO", "ROLE_BAR"], user.get_roles());
    assert_eq!(vec![0], *lock(&mocks.result.offset_get_calls));
}

#[test]
fn testMemberOfRoleFetch() {
    // Given
    let role_fetcher = MemberOfRoles::new(
        vec![
            ("Staff".to_owned(), "ROLE_STAFF".to_owned()),
            ("Admin".to_owned(), "ROLE_ADMIN".to_owned()),
        ],
        "memberOf",
        php2rs_rustfony_ldap::security::member_of_roles::DEFAULT_GROUP_NAME_REGEX,
    );

    let entry = entry(
        "uid=elliot.alderson,ou=staff,ou=people,dc=example,dc=com",
        &[(
            "memberOf",
            &[
                "cn=Staff,ou=Groups,dc=example,dc=com",
                "cn=Admin,ou=Groups,dc=example,dc=com",
            ],
        )],
    );

    // When
    let roles = role_fetcher.fetch_roles(&entry);

    // Then
    assert_eq!(vec!["ROLE_STAFF", "ROLE_ADMIN"], roles);
}
