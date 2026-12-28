//! Port of the upstream tests `Tests/Authentication/Token/AbstractTokenTest.php`,
//! `NullTokenTest.php`, `PreAuthenticatedTokenTest.php`, `RememberMeTokenTest.php`,
//! `SwitchUserTokenTest.php`, `UsernamePasswordTokenTest.php` and
//! `Tests/Authentication/Token/Storage/TokenStorageTest.php`.
//!
//! Upstream: symfony/security-core Tests/Authentication/Token/AbstractTokenTest.php Tests/Authentication/Token/NullTokenTest.php Tests/Authentication/Token/PreAuthenticatedTokenTest.php Tests/Authentication/Token/RememberMeTokenTest.php Tests/Authentication/Token/SwitchUserTokenTest.php Tests/Authentication/Token/UsernamePasswordTokenTest.php Tests/Authentication/Token/Storage/TokenStorageTest.php

use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::{Classes, TryConstructor, serialize};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_security_core::authentication::authentication_method;
use php2rs_rustfony_security_core::authentication::token::abstract_token::AbstractToken;
use php2rs_rustfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface,
};
use php2rs_rustfony_security_core::authentication::token::token_interface::{
    register_token_class, token_of, token_value,
};
use php2rs_rustfony_security_core::authentication::token::{
    NullToken, PreAuthenticatedToken, RememberMeToken, SwitchUserToken, TokenInterface, TokenRef,
    UsernamePasswordToken,
};
use php2rs_rustfony_security_core::php::{parent_user, unserialize};
use php2rs_rustfony_security_core::user::{UserInterface, UserRef};

use crate::common::{ConcreteToken, roles, same, user};

/// `new ConcreteToken(...)`, with `unserialize()` able to build it again.
fn concrete(roles: Vec<String>) -> ConcreteToken {
    register_token_class::<ConcreteToken>();
    ConcreteToken::new(roles)
}

/// The class table that builds `ConcreteToken` from its
/// `[$credentials, $parentState]`.
fn concrete_classes() -> Classes {
    let mut classes = Classes::new();
    let constructor: TryConstructor = Arc::new(|data: PhpArray| {
        let token = ConcreteToken::new(Vec::new());
        let parent = match data.get(&Key::Int(1)) {
            Some(Value::Array(parent)) => parent.clone(),
            _ => PhpArray::new(),
        };
        token
            .base
            .unserialize_data(&parent, parent_user(&parent))
            .map_err(|e| e.to_thrown())?;
        Ok(Arc::new(token) as Object)
    });
    classes.allow_with_try(ConcreteToken::new(Vec::new()).class, constructor);
    classes
}

/// `unserialize(serialize($token))`.
fn round_trip(token: &TokenRef, classes: &Classes) -> TokenRef {
    let data = serialize(&token_value(token));
    token_of(&unserialize(data.as_bytes(), classes).unwrap().unwrap()).unwrap()
}

// AbstractTokenTest

#[test]
fn testGetUserIdentifier() {
    // provideUsers()
    let user = user("fabien", None, &[]);
    let token = concrete(roles(&["ROLE_FOO"]));
    token.set_user(user).unwrap();
    assert_eq!("fabien", token.get_user_identifier());
}

#[test]
fn testSerialize() {
    let token = concrete(roles(&["ROLE_FOO", "ROLE_BAR"]));
    token.set_attributes(php_array! { "foo" => "bar" }).unwrap();
    let token = token.into_ref();

    let u_token = round_trip(&token, &concrete_classes());

    assert_eq!(token.get_role_names(), u_token.get_role_names());
    assert_eq!(token.get_attributes(), u_token.get_attributes());
}

#[test]
fn testConstructor() {
    let token = concrete(roles(&["ROLE_FOO"]));
    assert_eq!(roles(&["ROLE_FOO"]), token.get_role_names());
}

#[test]
fn testAuthenticationProofs() {
    let token = concrete(Vec::new());
    assert_eq!(Some(PhpArray::new()), token.get_authentication_proofs());

    let proofs = php_array! {
        authentication_method::PASSWORD => 1_789_140_200,
        authentication_method::ONE_TIME_PASSWORD => 1_789_133_290,
    };
    token
        .set_authentication_proofs(proofs.clone())
        .unwrap()
        .unwrap();
    assert_eq!(Some(proofs.clone()), token.get_authentication_proofs());
    let u_token = round_trip(&token.into_ref(), &concrete_classes());
    assert_eq!(Some(proofs), u_token.get_authentication_proofs());
}

// NullTokenTest

#[test]
fn testItHoldsNoAuthenticationProof() {
    assert_eq!(Some(PhpArray::new()), NullToken.get_authentication_proofs());
}

#[test]
fn testAuthenticationProofsCannotBeRecordedOnIt() {
    let proofs = php_array! { authentication_method::PASSWORD => php2rs_compatibility_tools::value::clock::time() };
    let e = NullToken
        .set_authentication_proofs(proofs)
        .unwrap()
        .unwrap_err();
    assert!(e.is_a("BadMethodCallException"));
}

// AbstractTokenTest

#[test]
fn testAttributes() {
    let attributes = php_array! { "foo" => "bar" };
    let token = concrete(Vec::new());
    token.set_attributes(attributes.clone()).unwrap();

    assert_eq!(attributes, token.get_attributes());
    assert_eq!(Value::from("bar"), token.get_attribute("foo").unwrap());
    token.set_attribute("foo", Value::from("foo")).unwrap();
    assert_eq!(Value::from("foo"), token.get_attribute("foo").unwrap());
    assert!(token.has_attribute("foo"));
    assert!(!token.has_attribute("oof"));

    let e = token.get_attribute("foobar").unwrap_err();
    assert!(e.is_a("\\InvalidArgumentException"));
    assert_eq!("This token has no \"foobar\" attribute.", e.message);
}

#[test]
fn testSetUser() {
    let user = user("fabien", None, &[]);
    let token = concrete(Vec::new());
    token.set_user(Arc::clone(&user)).unwrap();
    assert!(same(&user, &token.get_user().unwrap()));
}

// PreAuthenticatedTokenTest

#[test]
fn pre_authenticated_testConstructor() {
    let token = PreAuthenticatedToken::new(
        user("foo", Some("bar"), &["ROLE_FOO"]),
        "key",
        roles(&["ROLE_FOO"]),
    )
    .unwrap();
    assert_eq!(roles(&["ROLE_FOO"]), token.get_role_names());
    assert_eq!("key", token.get_firewall_name());
}

#[test]
fn pre_authenticated_testGetUser() {
    let user = user("foo", Some("bar"), &[]);
    let token = PreAuthenticatedToken::new(Arc::clone(&user), "key", Vec::new()).unwrap();
    assert!(same(&user, &token.get_user().unwrap()));
}

// RememberMeTokenTest

#[test]
fn remember_me_testConstructor() {
    let user = user("John", Some("password"), &["ROLE_FOO"]);
    let token = RememberMeToken::new(Arc::clone(&user), "fookey").unwrap();

    assert_eq!("fookey", token.get_firewall_name());
    assert_eq!(roles(&["ROLE_FOO"]), token.get_role_names());
    assert!(same(&user, &token.get_user().unwrap()));
}

// SwitchUserTokenTest

fn switch_user_token(uri: Option<&str>) -> TokenRef {
    let original_token = UsernamePasswordToken::new(
        user(
            "user",
            Some("foo"),
            &["ROLE_ADMIN", "ROLE_ALLOWED_TO_SWITCH"],
        ),
        "provider-key",
        roles(&["ROLE_ADMIN", "ROLE_ALLOWED_TO_SWITCH"]),
    )
    .unwrap()
    .into_ref();
    SwitchUserToken::new(
        user("admin", Some("bar"), &["ROLE_USER"]),
        "provider-key",
        roles(&["ROLE_USER"]),
        original_token,
        uri,
    )
    .unwrap()
    .into_ref()
}

#[test]
fn switch_user_testSerialize() {
    let token = switch_user_token(Some("https://symfony.com/blog"));

    let unserialized_token = round_trip(&token, &Classes::new());

    let switch = (&*unserialized_token as &dyn PhpObject)
        .downcast_ref::<SwitchUserToken>()
        .unwrap();
    assert_eq!("admin", unserialized_token.get_user_identifier());
    assert_eq!("provider-key", switch.get_firewall_name());
    assert_eq!(roles(&["ROLE_USER"]), unserialized_token.get_role_names());
    assert_eq!(
        Some("https://symfony.com/blog"),
        switch.get_originated_from_uri()
    );

    let unserialized_original_token = switch.get_original_token();

    let original = (&**unserialized_original_token as &dyn PhpObject)
        .downcast_ref::<UsernamePasswordToken>()
        .unwrap();
    assert_eq!("user", unserialized_original_token.get_user_identifier());
    assert_eq!("provider-key", original.get_firewall_name());
    assert_eq!(
        roles(&["ROLE_ADMIN", "ROLE_ALLOWED_TO_SWITCH"]),
        unserialized_original_token.get_role_names()
    );
}

#[test]
fn switch_user_testSerializeNullImpersonateUrl() {
    let token = switch_user_token(None);

    let unserialized_token = round_trip(&token, &Classes::new());

    let switch = (&*unserialized_token as &dyn PhpObject)
        .downcast_ref::<SwitchUserToken>()
        .unwrap();
    assert_eq!(None, switch.get_originated_from_uri());
}

/// `Tests\Authentication\Token\Fixtures\CustomUser`.
const CUSTOM_USER: &str =
    "Symfony\\Component\\Security\\Core\\Tests\\Authentication\\Token\\Fixtures\\CustomUser";

/// `class CustomUser implements UserInterface`.
#[derive(Debug)]
struct CustomUser {
    username: String,
    roles: Vec<String>,
}

impl PhpObject for CustomUser {
    fn class(&self) -> &'static str {
        CUSTOM_USER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl UserInterface for CustomUser {
    fn get_roles(&self) -> Vec<String> {
        self.roles.clone()
    }

    fn get_user_identifier(&self) -> String {
        self.username.clone()
    }
}

#[test]
fn switch_user_testUnserializeOldToken() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../upstream/symfony/security-core/Tests/Authentication/Token/Fixtures/switch-user-token-4.4.txt",
    );
    let Ok(data) = std::fs::read(&path) else {
        eprintln!("skipped: {} is not fetched", path.display());
        return;
    };
    php2rs_rustfony_security_core::user::user_interface::register_user_class::<CustomUser>();
    let mut classes = Classes::new();
    let constructor: TryConstructor = Arc::new(|data: PhpArray| {
        let property = |name: &str| {
            data.get(&Key::from(format!("\0{CUSTOM_USER}\0{name}").as_str()))
                .cloned()
                .unwrap_or_default()
        };
        let username = match property("username") {
            Value::String(s) => s.to_string_lossy().into_owned(),
            _ => String::new(),
        };
        let roles = match property("roles") {
            Value::Array(roles) => roles
                .values()
                .filter_map(|r| r.as_string().map(|r| r.to_string_lossy().into_owned()))
                .collect(),
            _ => Vec::new(),
        };
        Ok(Arc::new(CustomUser { username, roles }) as Object)
    });
    classes.allow_with_try(CUSTOM_USER, constructor);

    let token = token_of(&unserialize(&data, &classes).unwrap().unwrap()).unwrap();

    let switch = (&*token as &dyn PhpObject)
        .downcast_ref::<SwitchUserToken>()
        .unwrap();
    assert!(
        (&**switch.get_original_token() as &dyn PhpObject)
            .downcast_ref::<UsernamePasswordToken>()
            .is_some()
    );
    let user: UserRef = token.get_user().unwrap();
    assert!(
        (&*user as &dyn PhpObject)
            .downcast_ref::<CustomUser>()
            .is_some()
    );
    assert_eq!("john", token.get_user_identifier());
    assert_eq!("main", switch.get_firewall_name());
    assert_eq!(roles(&["ROLE_USER"]), token.get_role_names());
    assert_eq!(None, switch.get_originated_from_uri());
}

// UsernamePasswordTokenTest

#[test]
fn username_password_testConstructor() {
    let token = UsernamePasswordToken::new(
        user("foo", Some("bar"), &["ROLE_FOO"]),
        "key",
        roles(&["ROLE_FOO"]),
    )
    .unwrap();
    assert_eq!(roles(&["ROLE_FOO"]), token.get_role_names());
    assert_eq!("key", token.get_firewall_name());
}

#[test]
fn username_password_testToString() {
    let token = UsernamePasswordToken::new(
        user("foo", Some(""), &["A", "B"]),
        "foo",
        roles(&["A", "B"]),
    )
    .unwrap();
    assert_eq!(
        "UsernamePasswordToken(user=\"foo\", roles=\"A, B\")",
        php2rs_compatibility_tools::value::ops::to_string(&token_value(&token.into_ref()))
            .unwrap()
            .to_string_lossy()
    );
}

// TokenStorageTest

#[test]
fn testGetSetToken() {
    let token_storage = TokenStorage::new();
    assert!(token_storage.get_token().unwrap().is_none());
    let token = UsernamePasswordToken::new(
        user("username", Some("password"), &[]),
        "provider",
        Vec::new(),
    )
    .unwrap()
    .into_ref();
    token_storage.set_token(Some(Arc::clone(&token))).unwrap();
    assert!(same(&token, &token_storage.get_token().unwrap().unwrap()));
    token_storage.set_token(None).unwrap();
    assert!(token_storage.get_token().unwrap().is_none());
}

#[test]
fn abstract_token_is_the_default_state() {
    // AbstractToken::__construct(): no user, no attributes
    let base = AbstractToken::new(Vec::new());
    assert!(base.get_user().is_none());
    assert_eq!(PhpArray::new(), base.get_attributes());
}
