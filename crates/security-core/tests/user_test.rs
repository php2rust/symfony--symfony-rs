//! Port of the upstream tests `Tests/User/InMemoryUserTest.php`,
//! `InMemoryUserProviderTest.php`, `InMemoryUserCheckerTest.php`,
//! `ChainUserCheckerTest.php` and
//! `Tests/Exception/CustomUserMessageAuthenticationExceptionTest.php`,
//! `UserNotFoundExceptionTest.php`.
//!
//! Upstream: symfony/security-core Tests/User/InMemoryUserTest.php Tests/User/InMemoryUserProviderTest.php Tests/User/InMemoryUserCheckerTest.php Tests/User/ChainUserCheckerTest.php Tests/Exception/CustomUserMessageAuthenticationExceptionTest.php Tests/Exception/UserNotFoundExceptionTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::serialize::{Classes, TryConstructor, serialize};
use php2rs_compatibility_tools::value::{
    Key, Object, PhpArray, PhpObject, Thrown, Value, php_array,
};
use php2rs_rustfony_security_core::authentication::token::token_interface::{
    token_of, token_value,
};
use php2rs_rustfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use php2rs_rustfony_security_core::exception::{Class, Error};
use php2rs_rustfony_security_core::exception_object::ExceptionObject;
use php2rs_rustfony_security_core::php::unserialize;
use php2rs_rustfony_security_core::user::chain_user_checker::ChainUserChecker;
use php2rs_rustfony_security_core::user::in_memory_user_checker::InMemoryUserChecker;
use php2rs_rustfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use php2rs_rustfony_security_core::user::user_checker_interface::UserCheckerInterface;
use php2rs_rustfony_security_core::user::user_interface::{EquatableInterface, user_value};
use php2rs_rustfony_security_core::user::user_provider_interface::UserProviderInterface;
use php2rs_rustfony_security_core::user::{InMemoryUser, UserInterface, UserRef};
use rstest::rstest;

use crate::common::{roles, same, user};

fn in_memory(username: &str, password: &str, roles: &[&str], enabled: bool) -> InMemoryUser {
    InMemoryUser::new(
        Some(username),
        Some(password),
        crate::common::roles(roles),
        enabled,
    )
    .unwrap()
}

/// `$user->$method()` through PHP.
fn call(user: &UserRef, method: &str) -> Value {
    user.call_method(method, &[]).unwrap().unwrap()
}

// InMemoryUserTest

#[test]
fn testConstructorException() {
    let e = InMemoryUser::new(Some(""), Some("superpass"), Vec::new(), true).unwrap_err();
    assert!(e.is_a("\\InvalidArgumentException"));
}

#[test]
fn testGetRoles() {
    let user = in_memory("fabien", "superpass", &[], true);
    assert_eq!(Vec::<String>::new(), user.get_roles());

    let user = in_memory("fabien", "superpass", &["ROLE_ADMIN"], true);
    assert_eq!(roles(&["ROLE_ADMIN"]), user.get_roles());
}

#[test]
fn testGetPassword() {
    let user = in_memory("fabien", "superpass", &[], true).into_ref();
    assert_eq!(Value::from("superpass"), call(&user, "getPassword"));
}

#[test]
fn testGetUserIdentifier() {
    let user = in_memory("fabien", "superpass", &[], true);
    assert_eq!("fabien", user.get_user_identifier());
}

#[test]
fn testIsEnabled() {
    let user = in_memory("mathilde", "k", &[], true);
    assert!(user.is_enabled());

    let user = in_memory("robin", "superpass", &[], false);
    assert!(!user.is_enabled());
}

#[test]
fn testToString() {
    let user = in_memory("fabien", "superpass", &[], true).into_ref();
    assert_eq!(
        "fabien",
        php2rs_compatibility_tools::value::ops::to_string(&user_value(&user))
            .unwrap()
            .to_string_lossy()
    );
}

#[rstest]
#[case::same(true, in_memory("username", "password", &[], true), in_memory("username", "password", &[], true))]
#[case::role_added(false, in_memory("username", "password", &["ROLE"], true), in_memory("username", "password", &[], true))]
#[case::role_changed(false, in_memory("username", "password", &["ROLE"], true), in_memory("username", "password", &["NO ROLE"], true))]
#[case::other_user(false, in_memory("diff", "diff", &[], true), in_memory("username", "password", &[], true))]
#[case::disabled(false, in_memory("diff", "diff", &[], false), in_memory("username", "password", &[], true))]
fn testIsEqualTo(#[case] expectation: bool, #[case] a: InMemoryUser, #[case] b: InMemoryUser) {
    assert_eq!(expectation, a.is_equal_to(&b));
    assert_eq!(expectation, b.is_equal_to(&a));
}

/// `createStub(UserInterface::class)`.
#[derive(Debug)]
struct UserStub;

impl PhpObject for UserStub {
    fn class(&self) -> &'static str {
        "MockObject_UserInterface"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl UserInterface for UserStub {
    fn get_roles(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_user_identifier(&self) -> String {
        String::new()
    }
}

#[test]
fn testIsEqualToWithDifferentUser() {
    let user = in_memory("username", "password", &[], true);
    assert!(!user.is_equal_to(&UserStub));
}

// InMemoryUserProviderTest

fn create_provider() -> InMemoryUserProvider {
    InMemoryUserProvider::new(&php_array! {
        "fabien" => php_array! {
            "password" => "foo",
            "enabled" => false,
            "roles" => php_array!["ROLE_USER"],
        },
    })
    .unwrap()
}

#[test]
fn provider_testConstructor() {
    let provider = create_provider();

    let user = provider.load_user_by_identifier("fabien").unwrap();
    assert_eq!(Value::from("foo"), call(&user, "getPassword"));
    assert_eq!(roles(&["ROLE_USER"]), user.get_roles());
    assert_eq!(Value::Bool(false), call(&user, "isEnabled"));
}

#[test]
fn testRefresh() {
    let user = in_memory("fabien", "bar", &[], true).into_ref();

    let provider = create_provider();

    let refreshed_user = provider.refresh_user(&user).unwrap();
    assert_eq!(Value::from("foo"), call(&refreshed_user, "getPassword"));
    assert_eq!(roles(&["ROLE_USER"]), refreshed_user.get_roles());
    assert_eq!(Value::Bool(false), call(&refreshed_user, "isEnabled"));
}

#[test]
fn testCreateUser() {
    let provider = InMemoryUserProvider::default();
    provider
        .create_user(&in_memory("fabien", "foo", &[], true).into_ref())
        .unwrap();

    let user = provider.load_user_by_identifier("fabien").unwrap();
    assert_eq!(Value::from("foo"), call(&user, "getPassword"));
}

#[test]
fn testCreateUserAlreadyExist() {
    let provider = InMemoryUserProvider::default();
    provider
        .create_user(&in_memory("fabien", "foo", &[], true).into_ref())
        .unwrap();

    let e = provider
        .create_user(&in_memory("fabien", "foo", &[], true).into_ref())
        .unwrap_err();
    assert!(e.is_a("\\LogicException"));
}

#[test]
fn testLoadUserByIdentifierDoesNotExist() {
    let e = InMemoryUserProvider::default()
        .load_user_by_identifier("fabien")
        .unwrap_err();
    assert!(e.is_a("UserNotFoundException"));
}

// InMemoryUserCheckerTest

#[test]
fn testCheckPostAuthNotAdvancedUserInterface() {
    let checker = InMemoryUserChecker;

    assert!(
        checker
            .check_post_auth(&in_memory("John", "password", &[], true).into_ref(), None)
            .is_ok()
    );
}

#[test]
fn testCheckPostAuthPass() {
    let checker = InMemoryUserChecker;
    assert!(
        checker
            .check_post_auth(&in_memory("John", "password", &[], true).into_ref(), None)
            .is_ok()
    );
}

#[test]
fn testCheckPreAuthDisabled() {
    let e = InMemoryUserChecker
        .check_pre_auth(&in_memory("John", "password", &[], false).into_ref())
        .unwrap_err();
    assert!(e.is_a("DisabledException"));
}

// ChainUserCheckerTest

/// `createMock(UserCheckerInterface::class)`: the users each method saw.
#[derive(Default)]
struct MockChecker {
    pre: Arc<Mutex<Vec<UserRef>>>,
    post: Arc<Mutex<Vec<UserRef>>>,
}

impl UserCheckerInterface for MockChecker {
    fn check_pre_auth(&self, user: &UserRef) -> Result<(), Error> {
        self.pre.lock().unwrap().push(Arc::clone(user));
        Ok(())
    }

    fn check_post_auth(&self, user: &UserRef, _token: Option<&TokenRef>) -> Result<(), Error> {
        self.post.lock().unwrap().push(Arc::clone(user));
        Ok(())
    }
}

/// The users that one checker saw.
type Seen = Arc<Mutex<Vec<UserRef>>>;

/// Three mocked checkers in a chain, and what each saw (pre, post).
fn chain() -> (ChainUserChecker, Vec<(Seen, Seen)>) {
    let checkers: Vec<MockChecker> = (0..3).map(|_| MockChecker::default()).collect();
    let seen = checkers
        .iter()
        .map(|c| (Arc::clone(&c.pre), Arc::clone(&c.post)))
        .collect();
    let checkers = checkers
        .into_iter()
        .map(|c| Box::new(c) as Box<dyn UserCheckerInterface>)
        .collect();
    (ChainUserChecker::new(checkers), seen)
}

#[test]
fn testForwardsPreAuthToAllUserCheckers() {
    let user = in_memory("John", "password", &[], true).into_ref();
    let (checker, seen) = chain();

    checker.check_pre_auth(&user).unwrap();

    for (pre, _) in seen {
        let pre = pre.lock().unwrap();
        assert_eq!(1, pre.len());
        assert!(same(&user, &pre[0]));
    }
}

#[test]
fn testForwardsPostAuthToAllUserCheckers() {
    let user = in_memory("John", "password", &[], true).into_ref();
    let (checker, seen) = chain();

    checker.check_post_auth(&user, None).unwrap();

    for (_, post) in seen {
        let post = post.lock().unwrap();
        assert_eq!(1, post.len());
        assert!(same(&user, &post[0]));
    }
}

// CustomUserMessageAuthenticationExceptionTest

#[test]
fn testConstructWithSAfeMessage() {
    let e = Error::custom_user_message("SAFE MESSAGE", php_array! { "foo" => true });

    assert_eq!("SAFE MESSAGE", e.message_key());
    assert_eq!(php_array! { "foo" => true }, e.message_data());
    assert_eq!("SAFE MESSAGE", e.message);
}

/// `ChildCustomUserMessageAuthenticationException`: a subclass with a
/// public `$childMember`, serialized as `[$childMember,
/// parent::__serialize()]`.
#[derive(Debug)]
struct ChildCustomUserMessageAuthenticationException {
    parent: ExceptionObject,
    child_member: Value,
}

const CHILD_CLASS: &str = "Symfony\\Component\\Security\\Core\\Tests\\Exception\\ChildCustomUserMessageAuthenticationException";
const CUSTOM_USER_MESSAGE: &str =
    "Symfony\\Component\\Security\\Core\\Exception\\CustomUserMessageAuthenticationException";

impl PhpObject for ChildCustomUserMessageAuthenticationException {
    fn class(&self) -> &str {
        CHILD_CLASS
    }

    fn properties(&self) -> PhpArray {
        php_array! { "childMember" => self.child_member.clone() }
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        Some(PhpArray::list([
            self.child_member.clone(),
            Value::Array(self.parent.serialize_data()?),
        ]))
    }
}

/// The class table `unserialize()` reads the child class with.
fn child_classes() -> Classes {
    let mut classes = Classes::new();
    let constructor: TryConstructor = Arc::new(|data: PhpArray| {
        let at = |index: i64| data.get(&Key::Int(index)).cloned().unwrap_or_default();
        let Value::Array(parent) = at(1) else {
            return Err(Thrown::new("TypeError", "parent data", 0));
        };
        let parent = ExceptionObject::unserialize(CUSTOM_USER_MESSAGE, &parent)
            .map_err(|e| e.to_thrown())?;
        Ok(Arc::new(ChildCustomUserMessageAuthenticationException {
            parent,
            child_member: at(0),
        }) as Object)
    });
    classes.allow_with_try(CHILD_CLASS, constructor);
    classes
}

/// `new UsernamePasswordToken(new InMemoryUser('foo', 'bar',
/// ['ROLE_USER']), 'main', ['ROLE_USER'])`.
fn main_token() -> TokenRef {
    UsernamePasswordToken::new(
        user("foo", Some("bar"), &["ROLE_USER"]),
        "main",
        roles(&["ROLE_USER"]),
    )
    .unwrap()
    .into_ref()
}

/// `assertEquals()` of two tokens: equal serializations.
fn assert_equal_tokens(expected: &TokenRef, actual: &Value) {
    assert_eq!(serialize(&token_value(expected)), serialize(actual));
}

#[test]
fn testSharedSerializedData() {
    let token = main_token();

    let mut exception = Error::new(Class::CustomUserMessageAuthentication(Box::default()), "");
    exception.set_token(Arc::clone(&token));
    exception.set_safe_message("message", php_array! { "token" => token_value(&token) });

    let processed = unserialize(
        serialize(&ExceptionObject::value(exception)).as_bytes(),
        &Classes::new(),
    )
    .unwrap()
    .unwrap();
    let processed = ExceptionObject::of(&processed).unwrap();
    let processed_token = processed.token.clone().unwrap();
    assert_eq!(token.get_role_names(), processed_token.get_role_names());
    assert_equal_tokens(&token, &token_value(&processed_token));
    let data_token = processed
        .message_data()
        .get(&Key::from("token"))
        .cloned()
        .unwrap();
    assert_equal_tokens(&token, &data_token);
    assert!(same(&processed_token, &token_of(&data_token).unwrap()));
}

#[test]
fn testSharedSerializedDataFromChild() {
    let token = main_token();

    let mut parent = Error::new(Class::CustomUserMessageAuthentication(Box::default()), "");
    parent.set_token(Arc::clone(&token));
    let exception = Value::new_object(ChildCustomUserMessageAuthenticationException {
        parent: ExceptionObject::new(parent),
        child_member: token_value(&token),
    });

    let processed = unserialize(serialize(&exception).as_bytes(), &child_classes())
        .unwrap()
        .unwrap();
    let Value::Object(processed) = processed else {
        panic!("an object");
    };
    let processed = (&*processed as &dyn PhpObject)
        .downcast_ref::<ChildCustomUserMessageAuthenticationException>()
        .unwrap();
    let processed_token = processed.parent.error().token.clone().unwrap();
    assert_eq!(token.get_role_names(), processed_token.get_role_names());
    assert_equal_tokens(&token, &processed.child_member);
    assert_equal_tokens(&token, &token_value(&processed_token));
    assert!(same(
        &processed_token,
        &token_of(&processed.child_member).unwrap()
    ));
}

// UserNotFoundExceptionTest

#[test]
fn testGetMessageData() {
    let mut exception = Error::new(Class::UserNotFound(None), "Username could not be found.");
    assert_eq!(
        php_array! { "{{ username }}" => Value::Null, "{{ user_identifier }}" => Value::Null },
        exception.message_data()
    );
    exception.class = Class::UserNotFound(Some("username".to_owned()));
    assert_eq!(
        php_array! { "{{ username }}" => "username", "{{ user_identifier }}" => "username" },
        exception.message_data()
    );
}

#[test]
fn testUserIdentifierIsNotSetByDefault() {
    let exception = Error::new(Class::UserNotFound(None), "");

    assert!(matches!(exception.class, Class::UserNotFound(None)));
}
