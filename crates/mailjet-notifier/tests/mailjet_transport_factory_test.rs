//! Upstream: symfony/mailjet-notifier Tests/MailjetTransportFactoryTest.php

use php2rs_rustfony_mailjet_notifier::MailjetTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> MailjetTransportFactory {
    MailjetTransportFactory::default()
}

#[rstest]
#[case::d0("mailjet://Mailjet@host.test", "mailjet://Mailjet:authtoken@host.test")]
fn testCreate(factory: MailjetTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "mailjet://Mailjet:authtoken@default")]
#[case::d1(false, "somethingElse://Mailjet:authtoken@default")]
fn testSupports(factory: MailjetTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://default", None)]
#[case::d1("somethingElse://authtoken@default", None)]
fn testUnsupportedSchemeException(
    factory: MailjetTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_from("mailjet://authtoken@default", Some("Password is not set."))]
fn testIncompleteDsnException(
    factory: MailjetTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
