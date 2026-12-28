//! Upstream: symfony/instagram-notifier Tests/InstagramTransportFactoryTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_instagram_notifier::InstagramTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;
use symfony_notifier::transport::Dsn;

#[fixture]
fn factory() -> InstagramTransportFactory {
    InstagramTransportFactory::default()
}

#[rstest]
#[case::d0(
    "instagram://graph.instagram.com?user_id=17841400000000000&api_version=v22.0",
    "instagram://token@default?user_id=17841400000000000&api_version=v22.0"
)]
fn testCreate(factory: InstagramTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "instagram://token@host.test?user_id=17841400000000000")]
#[case::d1(false, "somethingElse://token@host.test?user_id=17841400000000000")]
fn testSupports(factory: InstagramTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host.test?user_id=17841400000000000")]
fn testUnsupportedSchemeException(factory: InstagramTransportFactory, #[case] dsn: &str) {
    test_case::unsupported_scheme_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_token("instagram://host.test?user_id=17841400000000000")]
fn testIncompleteDsnException(factory: InstagramTransportFactory, #[case] dsn: &str) {
    test_case::incomplete_dsn_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_option("instagram://token@host.test")]
fn testMissingRequiredOptionException(factory: InstagramTransportFactory, #[case] dsn: &str) {
    test_case::missing_required_option_exception(&factory, dsn, None);
}

fn poll_dsn(query: &str) -> Dsn {
    Dsn::new(&format!(
        "instagram://token@default?user_id=17841400000000000&{query}"
    ))
    .unwrap()
}

#[rstest]
fn testCreateWithPollOptions(factory: InstagramTransportFactory) {
    let transport = factory
        .create_instagram(&poll_dsn("poll_attempts=3&poll_delay=0.5"))
        .unwrap();

    assert_eq!(3, transport.poll_attempts());
    assert_eq!(Value::Float(0.5), Value::Float(transport.poll_delay()));
}

#[rstest]
fn testCreateWithInvalidPollOptions(factory: InstagramTransportFactory) {
    for (query, message) in [
        (
            "poll_attempts=abc",
            "Option \"poll_attempts\" of the Instagram Notifier transport must be an integer.",
        ),
        (
            "poll_attempts=1.5",
            "Option \"poll_attempts\" of the Instagram Notifier transport must be an integer.",
        ),
        (
            "poll_delay=2s",
            "Option \"poll_delay\" of the Instagram Notifier transport must be a number.",
        ),
    ] {
        let error = factory.create_instagram(&poll_dsn(query)).unwrap_err();
        assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
        assert_eq!(message, error.message(), "{query}");
    }
}
