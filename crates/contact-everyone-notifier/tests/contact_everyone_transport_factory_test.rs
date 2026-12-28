//! Upstream: symfony/contact-everyone-notifier Tests/ContactEveryoneTransportFactoryTest.php

use php2rs_rustfony_contact_everyone_notifier::ContactEveryoneTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> ContactEveryoneTransportFactory {
    ContactEveryoneTransportFactory::default()
}

#[rstest]
#[case::d0("contact-everyone://host.test", "contact-everyone://token@host.test")]
#[case::d1(
    "contact-everyone://host.test?diffusionname=Symfony",
    "contact-everyone://token@host.test?diffusionname=Symfony"
)]
#[case::d2(
    "contact-everyone://host.test?category=Symfony",
    "contact-everyone://token@host.test?category=Symfony"
)]
#[case::d3(
    "contact-everyone://host.test?diffusionname=Symfony&category=Symfony",
    "contact-everyone://token@host.test?diffusionname=Symfony&category=Symfony"
)]
fn testCreate(factory: ContactEveryoneTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "contact-everyone://token@default")]
#[case::d1(false, "somethingElse://token@default")]
fn testSupports(
    factory: ContactEveryoneTransportFactory,
    #[case] expected: bool,
    #[case] dsn: &str,
) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@default", None)]
fn testUnsupportedSchemeException(
    factory: ContactEveryoneTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("contact-everyone://default", None)]
fn testIncompleteDsnException(
    factory: ContactEveryoneTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
