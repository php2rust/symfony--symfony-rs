//! Upstream: symfony/gateway-api-notifier Tests/GatewayApiTransportFactoryTest.php

use php2rs_rustfony_gateway_api_notifier::GatewayApiTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> GatewayApiTransportFactory {
    GatewayApiTransportFactory::default()
}

#[rstest]
#[case::d0(
    "gatewayapi://gatewayapi.com?from=Symfony",
    "gatewayapi://token@default?from=Symfony"
)]
fn testCreate(factory: GatewayApiTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "gatewayapi://token@host.test?from=Symfony")]
#[case::d1(false, "somethingElse://token@default?from=Symfony")]
fn testSupports(factory: GatewayApiTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://login:apiKey@default", None)]
fn testUnsupportedSchemeException(
    factory: GatewayApiTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("gatewayapi://host.test?from=Symfony", None)]
fn testIncompleteDsnException(
    factory: GatewayApiTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("gatewayapi://token@host.test", None)]
fn testMissingRequiredOptionException(
    factory: GatewayApiTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
