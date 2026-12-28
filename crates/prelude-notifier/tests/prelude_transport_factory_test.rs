//! Upstream: symfony/prelude-notifier Tests/PreludeTransportFactoryTest.php

use php2rs_rustfony_prelude_notifier::PreludeTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> PreludeTransportFactory {
    PreludeTransportFactory::default()
}

#[rstest]
#[case::d0(
    "prelude://host.test?sender=0611223344",
    "prelude://apiKey@host.test?sender=0611223344"
)]
fn testCreate(factory: PreludeTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "prelude://apiKey@default?sender=0611223344")]
#[case::d1(false, "somethingElse://apiKey@default?sender=0611223344")]
fn testSupports(factory: PreludeTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey@default?sender=0611223344", None)]
fn testUnsupportedSchemeException(
    factory: PreludeTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_api_key("prelude://default?sender=0611223344", None)]
fn testIncompleteDsnException(
    factory: PreludeTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
