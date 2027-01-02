//! Upstream: symfony/zendesk-notifier Tests/ZendeskTransportFactoryTest.php

use php2rs_rustfony_zendesk_notifier::ZendeskTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> ZendeskTransportFactory {
    ZendeskTransportFactory::default()
}

#[rstest]
#[case::d0(
    "zendesk://subdomain.zendesk.com",
    "zendesk://email:token@subdomain.zendesk.com"
)]
#[case::d9(
    "zendesk://subdomain.zendesk.com:8080",
    "zendesk://email:token@subdomain.zendesk.com:8080"
)]
fn testCreate(factory: ZendeskTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "zendesk://host")]
#[case::d1(false, "somethingElse://host")]
fn testSupports(factory: ZendeskTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://email:token@host", None)]
fn testUnsupportedSchemeException(
    factory: ZendeskTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_email_or_token("zendesk://testOneOfEmailOrToken@host", None)]
#[case::wrong_host("zendesk://testEmail:Token@host.com", None)]
fn testIncompleteDsnException(
    factory: ZendeskTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
