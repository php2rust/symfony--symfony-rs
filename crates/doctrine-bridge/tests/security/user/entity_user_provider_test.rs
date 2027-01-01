//! Port of Symfony\Bridge\Doctrine\Tests\Security\User\EntityUserProviderTest,
//! with its `UserLoaderRepository` and `PasswordUpgraderRepository`
//! classes.
//!
//! PHPUnit's mocks of the two repository classes are entity
//! repositories of those classes (the entity manager's default
//! repository class), declared with the interfaces they implement;
//! their methods record the calls. The mocked `EntityManager` is a real
//! one. The `ObjectRepository` stub is a repository of another object
//! manager ([`crate::entity_resolver_mocks`]).
//!
//! Upstream: symfony/doctrine-bridge Tests/Security/User/EntityUserProviderTest.php

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{Object, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_bridge::security::user::entity_user::EntityUser;
use php2rs_rustfony_doctrine_bridge::security::user::entity_user_provider::EntityUserProvider;
use php2rs_rustfony_doctrine_bridge::security::user::user_loader_interface::USER_LOADER_INTERFACE;
use php2rust_doctrine_orm::collection_object::downcast;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::entity_repository::{EntityRepository, register_repository_method};
use php2rust_doctrine_orm::object::{EntityObject, method, register_method};
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::SchemaTool;
use php2rust_doctrine_persistence::ObjectManager;
use php2rust_doctrine_persistence::php_reflection::{ClassInfo, PropertyInfo, register_class};
use rstest::rstest;
use symfony_security_core::exception::Error;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::password_upgrader_interface::PasswordUpgraderInterface;
use symfony_security_core::user::user_interface::{
    EQUATABLE_INTERFACE, USER_INTERFACE, UserRef, user_of, user_value,
};
use symfony_security_core::user::user_provider_interface::{
    AttributesBasedUserProviderInterface, UserProviderInterface,
};

use crate::doctrine_test_helper::{
    create_test_configuration, create_test_entity_manager, declare_fixtures, fixture,
};
use crate::entity_resolver_mocks::{MockManager, MockRepository};
use crate::mocks::StubRegistry;

const NAMESPACE: &str = "Symfony\\Bridge\\Doctrine\\Tests\\Security\\User\\";
const USER: &str = "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\User";

thread_local! {
    /// The `loadUserByIdentifier()` calls, and what they return.
    static LOAD_CALLS: RefCell<Vec<Vec<Value>>> = const { RefCell::new(Vec::new()) };
    static LOADED: RefCell<Value> = const { RefCell::new(Value::Null) };
    /// The `upgradePassword()` calls.
    static UPGRADE_CALLS: RefCell<Vec<Vec<Value>>> = const { RefCell::new(Vec::new()) };
}

type MethodFuture<'a> = Pin<Box<dyn Future<Output = Result<Value, Thrown>> + Send + 'a>>;

/// The mocked `loadUserByIdentifier()`.
fn load_user_by_identifier(_: &EntityRepository, arguments: Vec<Value>) -> MethodFuture<'_> {
    LOAD_CALLS.with_borrow_mut(|calls| calls.push(arguments));
    let loaded = LOADED.with_borrow(Clone::clone);
    Box::pin(async move { Ok(loaded) })
}

/// The mocked `upgradePassword()`.
fn upgrade_password(_: &EntityRepository, arguments: Vec<Value>) -> MethodFuture<'_> {
    UPGRADE_CALLS.with_borrow_mut(|calls| calls.push(arguments));
    Box::pin(async { Ok(Value::Null) })
}

/// Declares `UserLoaderRepository`, `PasswordUpgraderRepository` and
/// the methods of the `User` fixture, once.
fn declare_classes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        declare_fixtures();
        register_class(ClassInfo::interface(USER_LOADER_INTERFACE));
        register_class(
            ClassInfo::class(format!("{NAMESPACE}UserLoaderRepository"))
                .extends("Doctrine\\ORM\\EntityRepository")
                .implements(USER_LOADER_INTERFACE),
        );
        register_class(
            ClassInfo::class(format!("{NAMESPACE}PasswordUpgraderRepository"))
                .extends("Doctrine\\ORM\\EntityRepository")
                .implements("Symfony\\Component\\Security\\Core\\User\\PasswordUpgraderInterface"),
        );
        register_repository_method(
            &format!("{NAMESPACE}UserLoaderRepository"),
            "loadUserByIdentifier",
            load_user_by_identifier,
        );
        register_repository_method(
            &format!("{NAMESPACE}PasswordUpgraderRepository"),
            "upgradePassword",
            upgrade_password,
        );
        register_method(
            USER,
            "getUserIdentifier",
            method(|this, _| {
                Ok(downcast::<EntityObject>(this)
                    .and_then(|user| user.get("name"))
                    .unwrap_or(Value::Null))
            }),
        );
    });
}

/// `new User($id1, $id2, $name)`.
fn user(id1: Option<i64>, id2: Option<i64>, name: &str) -> Object {
    declare_classes();
    fixture(
        "User",
        &[
            ("id1", id1.map_or(Value::Null, Value::Int)),
            ("id2", id2.map_or(Value::Null, Value::Int)),
            ("name", Value::from(name)),
        ],
    )
}

/// `createTestEntityManager()`, with `createSchema()`.
fn entity_manager() -> Arc<EntityManager> {
    declare_classes();
    let em = create_test_entity_manager(None);
    let tool = SchemaTool::new(&(Arc::clone(&em) as Arc<dyn EntityManagerInterface>));
    run_now(tool.create_schema(&[em.get_class_metadata(USER).unwrap()])).unwrap();
    em
}

/// An entity manager whose repositories are of the class `short`: the
/// mocked repository.
fn entity_manager_with_repository(short: &str) -> Arc<EntityManager> {
    declare_classes();
    let config = create_test_configuration();
    config
        .set_default_repository_class_name(&format!("{NAMESPACE}{short}"))
        .unwrap();
    create_test_entity_manager(Some(config))
}

/// `getManager($em)`: a registry whose `getManager()` gives `$em`.
fn get_manager(em: Arc<dyn ObjectManager>) -> Arc<StubRegistry> {
    Arc::new(StubRegistry {
        managers: vec![("default".to_owned(), em)],
        ..StubRegistry::default()
    })
}

fn provider(em: Arc<dyn ObjectManager>, property: Option<&str>) -> EntityUserProvider {
    EntityUserProvider::new(get_manager(em), USER, property, None)
}

fn persist(em: &EntityManager, users: &[&Object]) {
    for user in users {
        em.persist(user).unwrap();
    }
    run_now(em.flush()).unwrap();
}

/// `assertSame($expected, $user)`.
fn same(expected: &Object, user: &UserRef) -> bool {
    std::ptr::addr_eq(
        Arc::as_ptr(expected),
        Arc::as_ptr(&EntityUser::object(user)),
    )
}

/// The class and the message of an error.
fn error<T>(result: Result<T, Error>) -> (String, String) {
    let Err(error) = result else {
        panic!("an exception");
    };
    (error.class.name(), error.message)
}

#[rstest]
fn testRefreshUserGetsUserByPrimaryKey() {
    let em = entity_manager();
    let user1 = user(Some(1), Some(1), "user1");
    let user2 = user(Some(1), Some(2), "user2");
    persist(&em, &[&user1, &user2]);
    let provider = provider(em, Some("name"));

    // try to change the user identity
    downcast::<EntityObject>(&user1)
        .unwrap()
        .assign("name", Value::from("user2"))
        .unwrap();

    assert!(same(
        &user1,
        &provider
            .refresh_user(&EntityUser::user(Object::clone(&user1)))
            .unwrap()
    ));
}

/// `$token->getUser()` gives the object of the application, and not a copy.
#[rstest]
fn the_value_of_a_user_is_its_entity() {
    let user = user(Some(1), Some(1), "user1");
    let value = user_value(&EntityUser::user(Object::clone(&user)));
    let object = value.as_object().unwrap();
    assert!(std::ptr::addr_eq(Arc::as_ptr(object), Arc::as_ptr(&user)));
}

#[rstest]
fn testLoadUserByIdentifier() {
    let em = entity_manager();
    let user = user(Some(1), Some(1), "user1");
    persist(&em, &[&user]);
    let provider = provider(em, Some("name"));

    assert!(same(
        &user,
        &provider.load_user_by_identifier("user1").unwrap()
    ));
}

#[rstest]
fn testLoadUserByIdentifierWithUserLoaderRepositoryAndWithoutProperty() {
    let user = user(Some(1), Some(1), "user1");
    LOADED.set(Value::Object(Object::clone(&user)));
    LOAD_CALLS.take();
    let em = entity_manager_with_repository("UserLoaderRepository");
    let provider = provider(em, None);

    let loaded = provider.load_user_by_identifier("user1").unwrap();

    assert!(same(&user, &loaded) && LOAD_CALLS.take() == [vec![Value::from("user1")]]);
}

#[rstest]
fn testLoadUserByIdentifierWithNonUserLoaderRepositoryAndWithoutProperty() {
    let em = entity_manager();
    let user = user(Some(1), Some(1), "user1");
    persist(&em, &[&user]);
    let provider = provider(em, None);

    assert_eq!(
        error(provider.load_user_by_identifier("user1")),
        (
            "InvalidArgumentException".to_owned(),
            "You must either make the \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\User\" entity Doctrine Repository (\"Doctrine\\ORM\\EntityRepository\") implement \"Symfony\\Bridge\\Doctrine\\Security\\User\\UserLoaderInterface\" or set the \"property\" option in the corresponding entity provider configuration.".to_owned()
        )
    );
}

#[rstest]
fn testRefreshUserRequiresId() {
    declare_classes();
    let em = create_test_entity_manager(None);
    let user1 = user(None, None, "user1");
    let provider = provider(em, Some("name"));

    let (class, message) = error(provider.refresh_user(&EntityUser::user(user1)));

    assert_eq!(
        (class.as_str(), message.contains("You cannot refresh a user from the EntityUserProvider that does not contain an identifier. The user object has to be serialized with its own identifier mapped by Doctrine")),
        ("InvalidArgumentException", true)
    );
}

#[rstest]
fn testRefreshInvalidUser() {
    let em = entity_manager();
    let user1 = user(Some(1), Some(1), "user1");
    persist(&em, &[&user1]);
    let provider = provider(em, Some("name"));
    let user2 = user(Some(1), Some(2), "user2");

    let (class, message) = error(provider.refresh_user(&EntityUser::user(user2)));

    assert_eq!(
        (
            class.as_str(),
            message.contains("User with id {\"id1\":1,\"id2\":2} not found")
        ),
        (
            "Symfony\\Component\\Security\\Core\\Exception\\UserNotFoundException",
            true
        )
    );
}

#[rstest]
fn testSupportProxy() {
    let em = entity_manager();
    let user1 = user(Some(1), Some(1), "user1");
    persist(&em, &[&user1]);
    em.clear().unwrap();
    let provider = provider(Arc::clone(&em) as Arc<dyn ObjectManager>, Some("name"));

    let user2 = run_now(em.get_reference(USER, Value::Array(php_array!["id1" => 1, "id2" => 1])))
        .unwrap()
        .unwrap();

    assert!(provider.supports_class(user2.class()));
}

#[rstest]
fn testLoadUserByIdentifierShouldLoadUserWhenProperInterfaceProvided() {
    LOADED.set(Value::new_object(
        InMemoryUser::new(Some("John"), Some("password"), Vec::new(), true).unwrap(),
    ));
    LOAD_CALLS.take();
    let em = entity_manager_with_repository("UserLoaderRepository");
    let provider = provider(em, None);

    provider.load_user_by_identifier("name").unwrap();

    assert_eq!(LOAD_CALLS.take(), [vec![Value::from("name")]]);
}

#[rstest]
fn testLoadUserByIdentifierShouldPassAttributesToTheUserLoader() {
    LOADED.set(Value::new_object(
        InMemoryUser::new(Some("John"), Some("password"), Vec::new(), true).unwrap(),
    ));
    LOAD_CALLS.take();
    let em = entity_manager_with_repository("UserLoaderRepository");
    let provider = provider(em, None);

    provider
        .load_user_by_identifier_with_attributes("name", &php_array!["foo" => "bar"])
        .unwrap();

    assert_eq!(
        LOAD_CALLS.take(),
        [vec![
            Value::from("name"),
            Value::Array(php_array!["foo" => "bar"])
        ]]
    );
}

#[rstest]
fn testLoadUserByIdentifierShouldDeclineInvalidInterface() {
    declare_classes();
    let (manager, _) = MockManager::with_repository(MockRepository::default());
    let provider = provider(manager, None);

    assert_eq!(
        error(provider.load_user_by_identifier("name")).0,
        "InvalidArgumentException"
    );
}

#[rstest]
fn testPasswordUpgrades() {
    let user = user(Some(1), Some(1), "user1");
    UPGRADE_CALLS.take();
    let em = entity_manager_with_repository("PasswordUpgraderRepository");
    let provider = provider(em, None);

    provider
        .upgrade_password(&EntityUser::user(Object::clone(&user)), "foobar")
        .unwrap();

    let calls = UPGRADE_CALLS.take();
    assert!(
        calls.len() == 1
            && calls[0].len() == 2
            && calls[0][0].identical(&Value::Object(user))
            && calls[0][1] == Value::from("foobar")
    );
}

#[rstest]
fn testRefreshedUserProxyIsLoaded() {
    let em = entity_manager();
    let user = user(Some(1), Some(1), "user1");
    persist(&em, &[&user]);
    em.clear().unwrap();

    // store a proxy in the identity map
    run_now(em.get_reference(USER, Value::Array(php_array!["id1" => 1, "id2" => 1]))).unwrap();

    let provider = provider(Arc::clone(&em) as Arc<dyn ObjectManager>, None);
    let refreshed = EntityUser::object(&provider.refresh_user(&EntityUser::user(user)).unwrap());

    let name = downcast::<EntityObject>(&refreshed).and_then(|user| user.get("name"));
    assert_eq!(
        (em.is_uninitialized_object(&Value::Object(refreshed)), name),
        (false, Some(Value::from("user1")))
    );
}

/// `new EquatableUser($id, $name)`, whose `isEqualTo()` compares the names
/// without case.
fn equatable_user(name: &str) -> Object {
    static ONCE: Once = Once::new();
    let class = format!("{NAMESPACE}EquatableUser");
    ONCE.call_once(|| {
        register_class(
            ClassInfo::class(class.clone())
                .implements(USER_INTERFACE)
                .implements(EQUATABLE_INTERFACE)
                .property(PropertyInfo::new("name")),
        );
        register_method(
            &class,
            "isEqualTo",
            method(|this, call| {
                let name = |user: &Object| {
                    downcast::<EntityObject>(user)
                        .and_then(|user| user.get("name"))
                        .and_then(|name| name.to_php_string())
                        .map(|name| name.as_bytes().to_ascii_lowercase())
                };
                Ok(Value::Bool(matches!(
                    call.arguments.first(),
                    Some(Value::Object(other)) if name(other) == name(this)
                )))
            }),
        );
    });
    let user = EntityObject::object(&class).unwrap();
    downcast::<EntityObject>(&user)
        .unwrap()
        .set("name", Value::from(name));
    user
}

/// The port's own: the user is equatable when its class is, and its
/// `isEqualTo()` answers.
#[rstest]
#[case::equal("ALICE", true)]
#[case::other("bob", false)]
fn an_equatable_entity_compares_itself(#[case] other: &str, #[case] expected: bool) {
    let user = EntityUser::user(equatable_user("alice"));
    let other = EntityUser::user(equatable_user(other));
    let equatable = user.as_equatable().unwrap();
    assert_eq!(expected, equatable.is_equal_to_ref(&other));
    assert_eq!(expected, equatable.is_equal_to(&*other));

    let in_memory = InMemoryUser::new(Some("alice"), None, Vec::new(), true).unwrap();
    assert!(!equatable.is_equal_to_ref(&in_memory.into_ref()));
}

#[rstest]
fn an_entity_without_the_interface_is_not_equatable() {
    let user = EntityUser::user(user(Some(1), Some(1), "user1"));
    assert!(user.as_equatable().is_none());
}

/// The token of a session holds the entity: a provider makes it a user
/// again.
#[rstest]
fn an_entity_from_the_session_is_a_user() {
    provider(entity_manager(), None);
    let entity = equatable_user("alice");
    let user = user_of(&Value::Object(Object::clone(&entity))).unwrap();
    assert!(same(&entity, &user));
    assert!(user.as_equatable().is_some());
}
