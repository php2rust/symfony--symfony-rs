//! Port of `Tests/Controller/UserValueResolverTest.php`.
//!
//! Upstream: symfony/security-http Tests/Controller/UserValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_http::attribute::CurrentUser;
use php2rs_rustfony_security_http::controller::UserValueResolver;
use symfony_http_kernel::argument_resolver::{ArgumentResolver, ValueResolverInterface};
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::value_resolver::DefaultValueResolver;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{NullToken, UsernamePasswordToken};
use symfony_security_core::user::InMemoryUser;
use symfony_security_core::user::user_interface::{USER_INTERFACE, UserRef, user_value};

use crate::common::{request, security_error};
use crate::fixtures::{CUSTOM_USER, CustomUser};

const IN_MEMORY_USER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser";
const OAUTH2_USER: &str = "Symfony\\Component\\Security\\Core\\User\\OAuth2User";

fn in_memory_user() -> UserRef {
    InMemoryUser::new(Some("username"), Some("password"), Vec::new(), true)
        .unwrap()
        .into_ref()
}

/// A token storage holding a `UsernamePasswordToken` of `user`.
fn storage_with(user: &UserRef) -> Arc<TokenStorage> {
    let storage = Arc::new(TokenStorage::new());
    let token = UsernamePasswordToken::new(Arc::clone(user), "provider", Vec::new()).unwrap();
    storage.set_token(Some(token.into_ref())).unwrap();
    storage
}

/// `new ArgumentMetadata($name, $type, false, $hasDefault, $default,
/// $nullable, $attributes)`.
fn metadata(
    type_name: Option<&str>,
    default: Option<Value>,
    nullable: bool,
    attributes: Vec<Value>,
) -> ArgumentMetadata {
    let has_default = default.is_some();
    ArgumentMetadata::new(
        "foo",
        type_name,
        false,
        has_default,
        default.unwrap_or(Value::Null),
        nullable,
        attributes,
        "n/a",
    )
}

fn same(values: &[Value], user: &UserRef) -> bool {
    values.len() == 1 && values[0].identical(&user_value(user))
}

#[test]
fn testSupportsFailsWithNoType() {
    let resolver = UserValueResolver::new(Arc::new(TokenStorage::new()));
    let metadata = metadata(None, None, false, Vec::new());

    assert_eq!(resolver.resolve(&request(), &metadata).unwrap().len(), 0);
}

#[test]
fn testSupportsFailsWhenDefaultValAndNoUser() {
    let resolver = UserValueResolver::new(Arc::new(TokenStorage::new()));
    let default = in_memory_user();
    let metadata = metadata(
        Some(USER_INTERFACE),
        Some(user_value(&default)),
        false,
        Vec::new(),
    );

    assert!(same(
        &resolver.resolve(&request(), &metadata).unwrap(),
        &default
    ));
}

#[test]
fn testResolveSucceedsWithUserInterface() {
    let user = in_memory_user();
    let resolver = UserValueResolver::new(storage_with(&user));
    let metadata = metadata(Some(USER_INTERFACE), None, false, Vec::new());

    assert!(same(
        &resolver.resolve(&request(), &metadata).unwrap(),
        &user
    ));
}

#[test]
fn testResolveSucceedsWithSubclassType() {
    let user = in_memory_user();
    let resolver = UserValueResolver::new(storage_with(&user));
    let metadata = metadata(
        Some(IN_MEMORY_USER),
        None,
        false,
        vec![CurrentUser::new().object()],
    );

    assert!(same(
        &resolver.resolve(&request(), &metadata).unwrap(),
        &user
    ));
}

#[test]
fn testResolveSucceedsWithNullableParamAndNoUser() {
    let storage = Arc::new(TokenStorage::new());
    storage.set_token(Some(NullToken::new_ref())).unwrap();
    let resolver = UserValueResolver::new(storage);
    let metadata = metadata(
        Some(IN_MEMORY_USER),
        None,
        true,
        vec![CurrentUser::new().object()],
    );

    let values = resolver.resolve(&request(), &metadata).unwrap();
    assert!(matches!(values.as_slice(), [Value::Null]));
}

#[test]
fn testResolveSucceedsWithNullableAttribute() {
    let user = in_memory_user();
    let resolver = UserValueResolver::new(storage_with(&user));
    let metadata = metadata(None, None, false, vec![CurrentUser::new().object()]);

    assert!(same(
        &resolver.resolve(&request(), &metadata).unwrap(),
        &user
    ));
}

#[test]
fn testResolveSucceedsWithTypedAttribute() {
    let user = in_memory_user();
    let resolver = UserValueResolver::new(storage_with(&user));
    let metadata = metadata(
        Some(IN_MEMORY_USER),
        None,
        false,
        vec![CurrentUser::new().object()],
    );

    assert!(same(
        &resolver.resolve(&request(), &metadata).unwrap(),
        &user
    ));
}

#[test]
fn testResolveSucceedsWithUnionTypedAttribute() {
    let user = in_memory_user();
    let resolver = UserValueResolver::new(storage_with(&user));
    let union = format!("{IN_MEMORY_USER}|{OAUTH2_USER}");
    let metadata = metadata(Some(&union), None, false, vec![CurrentUser::new().object()]);

    assert!(same(
        &resolver.resolve(&request(), &metadata).unwrap(),
        &user
    ));
}

#[test]
fn testResolveThrowsAccessDeniedWithWrongUserClass() {
    let user = CustomUser::new_ref("John", &["ROLE_USER"], Some("password"), Some(true));
    let resolver = UserValueResolver::new(storage_with(&user));
    let metadata = metadata(
        Some(IN_MEMORY_USER),
        None,
        false,
        vec![CurrentUser::new().object()],
    );

    let e = resolver.resolve(&request(), &metadata).unwrap_err();
    let e = security_error(&e);
    assert!(e.is_a("AccessDeniedException"));
    assert_eq!(
        e.message,
        format!(
            "The logged-in user is an instance of \"{CUSTOM_USER}\" but a user of type \"Symfony\\Component\\Security\\Core\\User\\InMemoryUser\" is expected."
        )
    );
}

#[test]
fn testResolveThrowsAccessDeniedWithAttributeAndNoUser() {
    let resolver = UserValueResolver::new(Arc::new(TokenStorage::new()));
    let metadata = metadata(
        Some(USER_INTERFACE),
        None,
        false,
        vec![CurrentUser::new().object()],
    );

    let e = resolver.resolve(&request(), &metadata).unwrap_err();
    let e = security_error(&e);
    assert!(e.is_a("AccessDeniedException"));
    assert_eq!(
        e.message,
        "There is no logged-in user to pass to $foo, make the argument nullable if you want to allow anonymous access to the action."
    );
}

#[test]
fn testResolveThrowsAcessDeniedWithNoToken() {
    let resolver = UserValueResolver::new(Arc::new(TokenStorage::new()));
    let metadata = metadata(Some(USER_INTERFACE), None, false, Vec::new());

    let e = resolver.resolve(&request(), &metadata).unwrap_err();
    assert!(security_error(&e).is_a("AccessDeniedException"));
}

/// `static function (UserInterface $user) {}` and its nullable variant.
fn closure(parameter: Parameter) -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null))).with_parameters([parameter])
}

#[test]
fn testIntegration() {
    let user = in_memory_user();
    let resolver: Arc<dyn ValueResolverInterface> =
        Arc::new(UserValueResolver::new(storage_with(&user)));
    let argument_resolver = ArgumentResolver::new(None, vec![(None, resolver)], None);

    let controller = closure(Parameter::new("user").typed(USER_INTERFACE));
    let arguments = argument_resolver
        .get_arguments(&request(), &controller, None)
        .unwrap();
    assert!(same(&arguments, &user));
}

#[test]
fn testIntegrationNoUser() {
    let resolver: Arc<dyn ValueResolverInterface> =
        Arc::new(UserValueResolver::new(Arc::new(TokenStorage::new())));
    let default: Arc<dyn ValueResolverInterface> = Arc::new(DefaultValueResolver);
    let argument_resolver =
        ArgumentResolver::new(None, vec![(None, resolver), (None, default)], None);

    let mut parameter = Parameter::new("user").typed(USER_INTERFACE).nullable();
    parameter.default = Some(Value::Null);
    let arguments = argument_resolver
        .get_arguments(&request(), &closure(parameter), None)
        .unwrap();
    assert!(matches!(arguments.as_slice(), [Value::Null]));
}
