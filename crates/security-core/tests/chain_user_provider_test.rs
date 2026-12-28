//! Port of the upstream test `Tests/User/ChainUserProviderTest.php`.
//!
//! Upstream: symfony/security-core Tests/User/ChainUserProviderTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_security_core::exception::{Class, Error};
use php2rs_rustfony_security_core::user::chain_user_provider::UserProviderRef;
use php2rs_rustfony_security_core::user::password_upgrader_interface::PasswordUpgraderInterface;
use php2rs_rustfony_security_core::user::user_provider_interface::{
    AttributesBasedUserProviderInterface, UserProviderInterface,
};
use php2rs_rustfony_security_core::user::{ChainUserProvider, UserRef};
use rstest::{fixture, rstest};

use crate::common::{same, user};

/// What a mocked method does when it is called.
#[derive(Clone)]
enum Answer {
    User(UserRef),
    Throw(Class),
}

impl Answer {
    fn result(&self) -> Result<UserRef, Error> {
        match self {
            Self::User(user) => Ok(Arc::clone(user)),
            Self::Throw(class) => Err(Error::new(class.clone(), "mocked")),
        }
    }
}

/// The kinds of class the tests mock.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `createMock(InMemoryUserProvider::class)` or
    /// `createMock(UserProviderInterface::class)`.
    Plain,
    /// `createMock(AttributesBasedUserProviderInterface::class)` or
    /// `createMock(ChainUserProvider::class)`.
    AttributesBased,
    /// `createMock(MigratingProvider::class)`.
    Migrating,
}

/// A mocked user provider: each method answers as set, and records its
/// calls.
#[expect(clippy::struct_excessive_bools, reason = "one flag per mocked answer")]
struct MockProvider {
    kind: Kind,
    load: Option<Answer>,
    refresh: Option<Answer>,
    supports: bool,
    upgrade_throws: bool,
    calls: Mutex<Vec<String>>,
}

impl MockProvider {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            load: None,
            refresh: None,
            supports: false,
            upgrade_throws: false,
            calls: Mutex::new(Vec::new()),
        }
    }

    fn loading(mut self, answer: Answer) -> Self {
        self.load = Some(answer);
        self
    }

    fn supporting(mut self, supports: bool) -> Self {
        self.supports = supports;
        self
    }

    fn refreshing(mut self, answer: Answer) -> Self {
        self.refresh = Some(answer);
        self
    }

    fn record(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn unexpected(method: &str) -> Error {
        Error::php("LogicException", format!("unexpected call of {method}()"))
    }
}

impl UserProviderInterface for MockProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        self.record(format!("refreshUser({})", user.get_user_identifier()));
        self.refresh
            .as_ref()
            .map_or_else(|| Err(Self::unexpected("refreshUser")), Answer::result)
    }

    fn supports_class(&self, class: &str) -> bool {
        self.record(format!("supportsClass({class})"));
        self.supports
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        self.record(format!("loadUserByIdentifier({identifier})"));
        self.load.as_ref().map_or_else(
            || Err(Self::unexpected("loadUserByIdentifier")),
            Answer::result,
        )
    }

    fn as_password_upgrader(&self) -> Option<&dyn PasswordUpgraderInterface> {
        (self.kind == Kind::Migrating).then_some(self)
    }

    fn as_attributes_based(&self) -> Option<&dyn AttributesBasedUserProviderInterface> {
        (self.kind == Kind::AttributesBased).then_some(self)
    }
}

impl AttributesBasedUserProviderInterface for MockProvider {
    fn load_user_by_identifier_with_attributes(
        &self,
        identifier: &str,
        attributes: &PhpArray,
    ) -> Result<UserRef, Error> {
        self.record(format!(
            "loadUserByIdentifier({identifier}, {attributes:?})"
        ));
        self.load.as_ref().map_or_else(
            || Err(Self::unexpected("loadUserByIdentifier")),
            Answer::result,
        )
    }
}

impl PasswordUpgraderInterface for MockProvider {
    fn upgrade_password(&self, user: &UserRef, new_hashed_password: &str) -> Result<(), Error> {
        self.record(format!(
            "upgradePassword({}, {new_hashed_password})",
            user.get_user_identifier()
        ));
        if self.upgrade_throws {
            return Err(Error::new(Class::UnsupportedUser, "unsupported"));
        }
        Ok(())
    }
}

/// `new InMemoryUser('John', 'password')`.
#[fixture]
fn account() -> UserRef {
    user("John", Some("password"), &[])
}

fn not_found() -> Answer {
    Answer::Throw(Class::UserNotFound(None))
}

fn unsupported() -> Answer {
    Answer::Throw(Class::UnsupportedUser)
}

fn chain(providers: &[&Arc<MockProvider>]) -> ChainUserProvider {
    ChainUserProvider::new(
        providers
            .iter()
            .map(|provider| Arc::clone(provider) as UserProviderRef),
    )
}

fn once(call: &str) -> Vec<String> {
    vec![call.to_owned()]
}

#[rstest]
fn testLoadUserByIdentifier(account: UserRef) {
    let provider1 = Arc::new(MockProvider::new(Kind::Plain).loading(not_found()));
    let provider2 =
        Arc::new(MockProvider::new(Kind::Plain).loading(Answer::User(Arc::clone(&account))));

    let provider = chain(&[&provider1, &provider2]);
    assert!(same(
        &account,
        &provider.load_user_by_identifier("foo").unwrap()
    ));
    assert_eq!(once("loadUserByIdentifier(foo)"), provider1.calls());
    assert_eq!(once("loadUserByIdentifier(foo)"), provider2.calls());
}

#[rstest]
fn testLoadUserByIdentifierWithAttributes(account: UserRef) {
    let provider0 = Arc::new(MockProvider::new(Kind::AttributesBased).loading(not_found()));
    let provider1 = Arc::new(MockProvider::new(Kind::Plain).loading(not_found()));
    let provider2 = Arc::new(
        MockProvider::new(Kind::AttributesBased).loading(Answer::User(Arc::clone(&account))),
    );

    let provider = chain(&[&provider0, &provider1, &provider2]);
    let loaded = provider
        .load_user_by_identifier_with_attributes("foo", &php_array! { "attr" => 5 })
        .unwrap();
    assert!(same(&account, &loaded));
    let with_attributes = format!(
        "loadUserByIdentifier(foo, {:?})",
        php_array! { "attr" => 5 }
    );
    assert_eq!(vec![with_attributes.clone()], provider0.calls());
    assert_eq!(once("loadUserByIdentifier(foo)"), provider1.calls());
    assert_eq!(vec![with_attributes], provider2.calls());
}

#[test]
fn testLoadUserByIdentifierThrowsUserNotFoundException() {
    let provider1 = Arc::new(MockProvider::new(Kind::Plain).loading(not_found()));
    let provider2 = Arc::new(MockProvider::new(Kind::Plain).loading(not_found()));

    let provider = chain(&[&provider1, &provider2]);

    let e = provider.load_user_by_identifier("foo").unwrap_err();
    assert!(e.is_a("Symfony\\Component\\Security\\Core\\Exception\\UserNotFoundException"));
    assert_eq!(once("loadUserByIdentifier(foo)"), provider1.calls());
    assert_eq!(once("loadUserByIdentifier(foo)"), provider2.calls());
}

#[rstest]
fn testRefreshUser(account: UserRef) {
    let provider1 = Arc::new(MockProvider::new(Kind::Plain).supporting(false));
    let provider2 = Arc::new(
        MockProvider::new(Kind::Plain)
            .supporting(true)
            .refreshing(unsupported()),
    );
    let provider3 = Arc::new(
        MockProvider::new(Kind::Plain)
            .supporting(true)
            .refreshing(Answer::User(Arc::clone(&account))),
    );

    let provider = chain(&[&provider1, &provider2, &provider3]);
    let refreshed = provider
        .refresh_user(&user("John", Some("password"), &[]))
        .unwrap();
    assert!(same(&account, &refreshed));
    let supports = "supportsClass(Symfony\\Component\\Security\\Core\\User\\InMemoryUser)";
    assert_eq!(once(supports), provider1.calls());
    assert_eq!(
        vec![supports.to_owned(), "refreshUser(John)".to_owned()],
        provider2.calls()
    );
    assert_eq!(
        vec![supports.to_owned(), "refreshUser(John)".to_owned()],
        provider3.calls()
    );
}

#[rstest]
fn testRefreshUserAgain(account: UserRef) {
    let provider1 = Arc::new(
        MockProvider::new(Kind::Plain)
            .supporting(true)
            .refreshing(not_found()),
    );
    let provider2 = Arc::new(
        MockProvider::new(Kind::Plain)
            .supporting(true)
            .refreshing(Answer::User(Arc::clone(&account))),
    );

    let provider = chain(&[&provider1, &provider2]);
    let refreshed = provider
        .refresh_user(&user("John", Some("password"), &[]))
        .unwrap();
    assert!(same(&account, &refreshed));
    assert_eq!(2, provider1.calls().len());
    assert_eq!(2, provider2.calls().len());
}

#[test]
fn testRefreshUserThrowsUnsupportedUserException() {
    let provider1 = Arc::new(
        MockProvider::new(Kind::Plain)
            .supporting(true)
            .refreshing(unsupported()),
    );
    let provider2 = Arc::new(
        MockProvider::new(Kind::Plain)
            .supporting(true)
            .refreshing(unsupported()),
    );

    let provider = chain(&[&provider1, &provider2]);

    let e = provider
        .refresh_user(&user("John", Some("password"), &[]))
        .unwrap_err();
    assert!(e.is_a("Symfony\\Component\\Security\\Core\\Exception\\UnsupportedUserException"));
    assert_eq!(2, provider1.calls().len());
    assert_eq!(2, provider2.calls().len());
}

#[test]
fn testSupportsClass() {
    let provider1 = Arc::new(MockProvider::new(Kind::Plain).supporting(false));
    let provider2 = Arc::new(MockProvider::new(Kind::Plain).supporting(true));

    let provider = chain(&[&provider1, &provider2]);
    assert!(provider.supports_class("foo"));
    assert_eq!(once("supportsClass(foo)"), provider1.calls());
    assert_eq!(once("supportsClass(foo)"), provider2.calls());
}

#[test]
fn testSupportsClassWhenNotSupported() {
    let provider1 = Arc::new(MockProvider::new(Kind::Plain).supporting(false));
    let provider2 = Arc::new(MockProvider::new(Kind::Plain).supporting(false));

    let provider = chain(&[&provider1, &provider2]);
    assert!(!provider.supports_class("foo"));
    assert_eq!(once("supportsClass(foo)"), provider1.calls());
    assert_eq!(once("supportsClass(foo)"), provider2.calls());
}

/// `new ChainUserProvider(new \ArrayObject([...]))`: any iterable.
#[rstest]
fn testAcceptsTraversable(account: UserRef) {
    let provider1 = Arc::new(
        MockProvider::new(Kind::Plain)
            .supporting(true)
            .refreshing(unsupported()),
    );
    let provider2 = Arc::new(
        MockProvider::new(Kind::Plain)
            .supporting(true)
            .refreshing(Answer::User(Arc::clone(&account))),
    );

    let providers: std::collections::VecDeque<UserProviderRef> = [
        Arc::clone(&provider1) as UserProviderRef,
        Arc::clone(&provider2) as UserProviderRef,
    ]
    .into();
    let provider = ChainUserProvider::new(providers);
    let refreshed = provider
        .refresh_user(&user("John", Some("password"), &[]))
        .unwrap();
    assert!(same(&account, &refreshed));
    assert_eq!(2, provider1.calls().len());
    assert_eq!(2, provider2.calls().len());
}

#[test]
fn testPasswordUpgrades() {
    let user = user("user", Some("pwd"), &[]);

    let mut migrating = MockProvider::new(Kind::Migrating);
    migrating.upgrade_throws = true;
    let provider1 = Arc::new(migrating);
    let provider2 = Arc::new(MockProvider::new(Kind::Migrating));

    let provider = chain(&[&provider1, &provider2]);
    provider.upgrade_password(&user, "foobar").unwrap();
    assert_eq!(once("upgradePassword(user, foobar)"), provider1.calls());
    assert_eq!(once("upgradePassword(user, foobar)"), provider2.calls());
}
