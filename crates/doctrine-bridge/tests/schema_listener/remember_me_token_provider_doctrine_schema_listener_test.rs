//! Port of `RememberMeTokenProviderDoctrineSchemaListenerTest`, with the
//! real `DoctrineTokenProvider` and `PersistentRememberMeHandler`.
//!
//! Upstream: symfony/doctrine-bridge Tests/SchemaListener/RememberMeTokenProviderDoctrineSchemaListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_doctrine_bridge::schema_listener::RememberMeTokenProviderDoctrineSchemaListener;
use php2rs_rustfony_doctrine_bridge::security::remember_me::DoctrineTokenProvider;
use php2rust_doctrine_dbal::Connection;
use rstest::rstest;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_http::remember_me::{PersistentRememberMeHandler, RememberMeOptions};

use super::{connection, event, has_table, new_schema};

/// `new PersistentRememberMeHandler(new DoctrineTokenProvider($connection),
/// $this->createStub(UserProviderInterface::class), new RequestStack(), [])`.
fn remember_me_handler(connection: &Arc<Connection>) -> PersistentRememberMeHandler {
    PersistentRememberMeHandler::new(
        Arc::new(DoctrineTokenProvider::new(Arc::clone(connection))),
        Arc::new(InMemoryUserProvider::new(&PhpArray::new()).unwrap()),
        RequestStack::default(),
        RememberMeOptions::default(),
        None,
        None,
        None,
        None,
        None,
    )
}

#[rstest]
fn testPostGenerateSchema() {
    let dbal_connection = connection(&[]);
    let event = event(&dbal_connection, new_schema());

    let listener = RememberMeTokenProviderDoctrineSchemaListener::new(vec![Arc::new(
        remember_me_handler(&dbal_connection),
    )]);
    listener.post_generate_schema(&event).unwrap();

    assert!(has_table(&event, "rememberme_token"));
}

#[rstest]
fn testPostGenerateSchemaRespectsSchemaFilter() {
    let dbal_connection = connection(&["rememberme_token"]);
    let event = event(&dbal_connection, new_schema());

    let listener = RememberMeTokenProviderDoctrineSchemaListener::new(vec![Arc::new(
        remember_me_handler(&dbal_connection),
    )]);
    listener.post_generate_schema(&event).unwrap();

    assert!(!has_table(&event, "rememberme_token"));
}
