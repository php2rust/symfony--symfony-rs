//! Upstream: symfony/threads-notifier Tests/ThreadsTransportFactoryTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_threads_notifier::ThreadsTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;
use symfony_notifier::transport::Dsn;

#[fixture]
fn factory() -> ThreadsTransportFactory {
    ThreadsTransportFactory::default()
}

#[rstest]
#[case::d0(
    "threads://graph.threads.net?user_id=1234567890&api_version=v1.0",
    "threads://token@default?user_id=1234567890"
)]
fn testCreate(factory: ThreadsTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "threads://token@host.test?user_id=1234567890")]
#[case::d1(false, "somethingElse://token@host.test?user_id=1234567890")]
fn testSupports(factory: ThreadsTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host.test?user_id=1234567890")]
fn testUnsupportedSchemeException(factory: ThreadsTransportFactory, #[case] dsn: &str) {
    test_case::unsupported_scheme_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_token("threads://host.test?user_id=1234567890")]
fn testIncompleteDsnException(factory: ThreadsTransportFactory, #[case] dsn: &str) {
    test_case::incomplete_dsn_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_option("threads://token@host.test")]
fn testMissingRequiredOptionException(factory: ThreadsTransportFactory, #[case] dsn: &str) {
    test_case::missing_required_option_exception(&factory, dsn, None);
}

fn poll_dsn(query: &str) -> Dsn {
    Dsn::new(&format!(
        "threads://token@default?user_id=17841400000000000&{query}"
    ))
    .unwrap()
}

#[rstest]
fn testCreateWithPollOptions(factory: ThreadsTransportFactory) {
    let transport = factory
        .create_threads(&poll_dsn("poll_attempts=3&poll_delay=0.5"))
        .unwrap();

    assert_eq!(3, transport.poll_attempts());
    assert_eq!(Value::Float(0.5), Value::Float(transport.poll_delay()));
}

#[rstest]
fn testCreateWithInvalidPollOptions(factory: ThreadsTransportFactory) {
    for (query, message) in [
        (
            "poll_attempts=abc",
            "Option \"poll_attempts\" of the Threads Notifier transport must be an integer.",
        ),
        (
            "poll_attempts=1.5",
            "Option \"poll_attempts\" of the Threads Notifier transport must be an integer.",
        ),
        (
            "poll_delay=2s",
            "Option \"poll_delay\" of the Threads Notifier transport must be a number.",
        ),
    ] {
        let error = factory.create_threads(&poll_dsn(query)).unwrap_err();
        assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
        assert_eq!(message, error.message(), "{query}");
    }
}
