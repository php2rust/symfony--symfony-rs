//! Upstream: symfony/joli-notif-notifier Tests/JoliNotifTransportFactoryTest.php

use php2rs_rustfony_joli_notif_notifier::JoliNotifTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> JoliNotifTransportFactory {
    JoliNotifTransportFactory::default()
}

#[rstest]
fn testCreate(factory: JoliNotifTransportFactory) {
    test_case::create(
        &factory,
        "jolinotif://host.test",
        "jolinotif://host.test?some_option=true",
    );
}

#[rstest]
#[case::d0(true, "jolinotif://host.test")]
#[case::d1(false, "somethingElse://host.test")]
fn testSupports(factory: JoliNotifTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
fn testUnsupportedSchemeException(factory: JoliNotifTransportFactory) {
    test_case::unsupported_scheme_exception(
        &factory,
        "somethingElse://user:pass@host.test?some_option=88",
        None,
    );
}
