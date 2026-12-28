//! Upstream: symfony/octopush-notifier Tests/OctopushTransportFactoryTest.php

use php2rs_rustfony_octopush_notifier::OctopushTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> OctopushTransportFactory {
    OctopushTransportFactory::default()
}

#[rstest]
#[case::d0(
    "octopush://host.test?from=Heyliot&type=FR",
    "octopush://userLogin:apiKey@host.test?from=Heyliot&type=FR"
)]
fn testCreate(factory: OctopushTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "octopush://userLogin:apiKey@default?from=Heyliot&type=FR")]
#[case::d1(false, "somethingElse://userLogin:apiKet@default?from=Heyliot&type=FR")]
fn testSupports(factory: OctopushTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://userLogin:apiKey@default?from=0611223344", None)]
#[case::d1("somethingElse://userLogin:apiKey@default", None)]
fn testUnsupportedSchemeException(
    factory: OctopushTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("octopush://userLogin@default?from=Heyliot&type=FR", None)]
#[case::d1("octopush://:apiKey@default?from=Heyliot&type=FR", None)]
fn testIncompleteDsnException(
    factory: OctopushTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("octopush://userLogin:apiKey@default?type=FR", None)]
#[case::missing_option_type("octopush://userLogin:apiKey@default?from=Heyliot", None)]
fn testMissingRequiredOptionException(
    factory: OctopushTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
