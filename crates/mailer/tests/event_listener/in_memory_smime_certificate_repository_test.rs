//! Upstream: symfony/mailer Tests/EventListener/InMemorySmimeCertificateRepositoryTest.php

use php2rs_rustfony_mailer::event_listener::{
    InMemorySmimeCertificateRepository, SmimeCertificateRepositoryInterface,
};

fn find(repository: &InMemorySmimeCertificateRepository, email: &str) -> Option<String> {
    repository
        .find_certificate_path_for(email)
        .expect("no exception")
}

#[test]
fn testReturnsTheConfiguredCertificatePath() {
    let repository =
        InMemorySmimeCertificateRepository::new([("user@example.com", "/path/to/user.crt")]);

    assert_eq!(
        Some("/path/to/user.crt"),
        find(&repository, "user@example.com").as_deref()
    );
}

#[test]
fn testIgnoresTheCaseOfTheAddress() {
    let repository = InMemorySmimeCertificateRepository::new([
        ("jane@example.com", "/path/to/jane.crt"),
        ("John@example.com", "/path/to/john.crt"),
    ]);

    assert_eq!(
        Some("/path/to/jane.crt"),
        find(&repository, "Jane@Example.com").as_deref()
    );
    assert_eq!(
        Some("/path/to/john.crt"),
        find(&repository, "john@example.com").as_deref()
    );
}

#[test]
fn testReturnsNullForUnknownAddress() {
    let repository = InMemorySmimeCertificateRepository::default();

    assert_eq!(None, find(&repository, "unknown@example.com"));
}
