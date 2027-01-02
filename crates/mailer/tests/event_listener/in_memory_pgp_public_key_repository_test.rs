//! Upstream: symfony/mailer Tests/EventListener/InMemoryPgpPublicKeyRepositoryTest.php

use php2rs_rustfony_mailer::event_listener::{
    InMemoryPgpPublicKeyRepository, PgpPublicKeyRepositoryInterface,
};

fn find(repository: &InMemoryPgpPublicKeyRepository, email: &str) -> Option<String> {
    repository
        .find_public_key_path_for(email)
        .expect("no exception")
}

#[test]
fn testReturnsTheConfiguredKeyPath() {
    let repository = InMemoryPgpPublicKeyRepository::new([
        ("jane@example.com", "/path/to/jane.asc"),
        ("john@example.com", "/path/to/john.asc"),
    ]);

    assert_eq!(
        Some("/path/to/jane.asc"),
        find(&repository, "jane@example.com").as_deref()
    );
    assert_eq!(
        Some("/path/to/john.asc"),
        find(&repository, "john@example.com").as_deref()
    );
}

#[test]
fn testIgnoresTheCaseOfTheAddress() {
    let repository = InMemoryPgpPublicKeyRepository::new([
        ("jane@example.com", "/path/to/jane.asc"),
        ("John@example.com", "/path/to/john.asc"),
    ]);

    assert_eq!(
        Some("/path/to/jane.asc"),
        find(&repository, "Jane@Example.com").as_deref()
    );
    assert_eq!(
        Some("/path/to/john.asc"),
        find(&repository, "john@example.com").as_deref()
    );
}

#[test]
fn testReturnsNullForUnknownAddress() {
    let repository =
        InMemoryPgpPublicKeyRepository::new([("jane@example.com", "/path/to/jane.asc")]);

    assert_eq!(None, find(&repository, "unknown@example.com"));
}

#[test]
fn testReturnsNullWhenEmpty() {
    let repository = InMemoryPgpPublicKeyRepository::default();

    assert_eq!(None, find(&repository, "jane@example.com"));
}
