//! Port of `Tests/Controller/SecurityTokenValueResolverTest.php`.
//!
//! Upstream: symfony/security-http Tests/Controller/SecurityTokenValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_http::controller::SecurityTokenValueResolver;
use symfony_http_kernel::argument_resolver::{ArgumentResolver, ValueResolverInterface};
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::exception::{HttpException, Throwable};
use symfony_http_kernel::value_resolver::DefaultValueResolver;
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::token_interface::{
    TOKEN_INTERFACE, TokenRef, token_value,
};
use symfony_security_core::authentication::token::username_password_token::USERNAME_PASSWORD_TOKEN;
use symfony_security_core::user::InMemoryUser;

use crate::common::request;

/// `new UsernamePasswordToken(new InMemoryUser('username', 'password'),
/// 'provider')`.
fn token() -> TokenRef {
    let user = InMemoryUser::new(Some("username"), Some("password"), Vec::new(), true)
        .unwrap()
        .into_ref();
    UsernamePasswordToken::new(user, "provider", Vec::new())
        .unwrap()
        .into_ref()
}

/// A token storage holding `token`.
fn storage_with(token: &TokenRef) -> Arc<TokenStorage> {
    let storage = Arc::new(TokenStorage::new());
    storage.set_token(Some(Arc::clone(token))).unwrap();
    storage
}

/// `new ArgumentMetadata('foo', $type, false, false, null, $nullable)`.
fn metadata(type_name: &str, nullable: bool) -> ArgumentMetadata {
    ArgumentMetadata::new(
        "foo",
        Some(type_name),
        false,
        false,
        Value::Null,
        nullable,
        Vec::new(),
        "n/a",
    )
}

fn same(values: &[Value], token: &TokenRef) -> bool {
    values.len() == 1 && values[0].identical(&token_value(token))
}

/// `static function (<parameter>) {}`.
fn closure(parameter: Parameter) -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null))).with_parameters([parameter])
}

/// An `HttpException` with the message of an empty token storage.
fn assert_no_token(e: &Throwable) {
    let e = e.downcast_ref::<HttpException>().expect("an HttpException");
    assert_eq!(
        e.get_message().to_string_lossy(),
        "A security token is required but the token storage is empty."
    );
    assert_eq!(401, e.get_status_code());
}

#[test]
fn testResolveSucceedsWithTokenInterface() {
    let token = token();
    let resolver = SecurityTokenValueResolver::new(storage_with(&token));
    let metadata = metadata(TOKEN_INTERFACE, false);

    assert!(same(
        &resolver.resolve(&request(), &metadata).unwrap(),
        &token
    ));
}

#[test]
fn testResolveSucceedsWithSubclassType() {
    let token = token();
    let resolver = SecurityTokenValueResolver::new(storage_with(&token));
    let metadata = metadata(USERNAME_PASSWORD_TOKEN, false);

    assert!(same(
        &resolver.resolve(&request(), &metadata).unwrap(),
        &token
    ));
}

#[test]
fn testResolveSucceedsWithNullableParamAndNoToken() {
    let resolver = SecurityTokenValueResolver::new(Arc::new(TokenStorage::new()));
    let metadata = metadata(TOKEN_INTERFACE, true);

    assert_eq!(0, resolver.resolve(&request(), &metadata).unwrap().len());
}

#[test]
fn testResolveThrowsUnauthenticatedWithNoToken() {
    let resolver = SecurityTokenValueResolver::new(Arc::new(TokenStorage::new()));
    let metadata = metadata(USERNAME_PASSWORD_TOKEN, false);

    assert_no_token(&resolver.resolve(&request(), &metadata).unwrap_err());
}

#[test]
fn testIntegration() {
    let token = token();
    let resolver: Arc<dyn ValueResolverInterface> =
        Arc::new(SecurityTokenValueResolver::new(storage_with(&token)));
    let argument_resolver = ArgumentResolver::new(None, vec![(None, resolver)], None);

    let controller = closure(Parameter::new("token").typed(TOKEN_INTERFACE));
    let arguments = argument_resolver
        .get_arguments(&request(), &controller, None)
        .unwrap();
    assert!(same(&arguments, &token));
}

#[test]
fn testIntegrationNoToken() {
    let resolver: Arc<dyn ValueResolverInterface> = Arc::new(SecurityTokenValueResolver::new(
        Arc::new(TokenStorage::new()),
    ));
    let default: Arc<dyn ValueResolverInterface> = Arc::new(DefaultValueResolver);
    let argument_resolver =
        ArgumentResolver::new(None, vec![(None, resolver), (None, default)], None);

    let controller = closure(Parameter::new("token").typed(TOKEN_INTERFACE).nullable());
    let arguments = argument_resolver
        .get_arguments(&request(), &controller, None)
        .unwrap();
    assert!(matches!(arguments.as_slice(), [Value::Null]));
}

#[test]
fn testIntegrationNonNullablwWithNoToken() {
    let resolver: Arc<dyn ValueResolverInterface> = Arc::new(SecurityTokenValueResolver::new(
        Arc::new(TokenStorage::new()),
    ));
    let default: Arc<dyn ValueResolverInterface> = Arc::new(DefaultValueResolver);
    let argument_resolver =
        ArgumentResolver::new(None, vec![(None, resolver), (None, default)], None);

    let controller = closure(Parameter::new("token").typed(TOKEN_INTERFACE));
    let e = argument_resolver
        .get_arguments(&request(), &controller, None)
        .unwrap_err();
    assert_no_token(&e);
}
