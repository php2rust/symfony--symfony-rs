//! Upstream: symfony/ovh-cloud-notifier Tests/OvhCloudTransportFactoryTest.php

use php2rs_rustfony_ovh_cloud_notifier::OvhCloudTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> OvhCloudTransportFactory {
    OvhCloudTransportFactory::default()
}

#[rstest]
#[case::d0(
    "ovhcloud://host.test?service_name=serviceName",
    "ovhcloud://key:secret@host.test?consumer_key=consumerKey&service_name=serviceName"
)]
#[case::d1(
    "ovhcloud://host.test?service_name=serviceName&sender=sender",
    "ovhcloud://key:secret@host.test?consumer_key=consumerKey&service_name=serviceName&sender=sender"
)]
#[case::d2(
    "ovhcloud://host.test?service_name=serviceName",
    "ovhcloud://key:secret@host.test?consumer_key=consumerKey&service_name=serviceName&no_stop_clause=0"
)]
#[case::d3(
    "ovhcloud://host.test?service_name=serviceName",
    "ovhcloud://key:secret@host.test?consumer_key=consumerKey&service_name=serviceName&no_stop_clause=1"
)]
#[case::d4(
    "ovhcloud://host.test?service_name=serviceName",
    "ovhcloud://key:secret@host.test?consumer_key=consumerKey&service_name=serviceName&no_stop_clause=true"
)]
fn testCreate(factory: OvhCloudTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    true,
    "ovhcloud://key:secret@default?consumer_key=consumerKey&service_name=serviceName&sender=sender"
)]
#[case::d1(
    true,
    "ovhcloud://key:secret@default?consumer_key=consumerKey&service_name=serviceName&no_stop_clause=1"
)]
#[case::d2(
    false,
    "somethingElse://key:secret@default?consumer_key=consumerKey&service_name=serviceName&sender=sender"
)]
fn testSupports(factory: OvhCloudTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    "somethingElse://key:secret@default?consumer_key=consumerKey&service_name=serviceName&sender=sender",
    None
)]
#[case::d1("somethingElse://key:secret@default?service_name=serviceName", None)]
#[case::d2("somethingElse://key:secret@default?consumer_key=consumerKey", None)]
#[case::d3("somethingElse://key:secret@default?sender=sender", None)]
fn testUnsupportedSchemeException(
    factory: OvhCloudTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("ovhcloud://key@default?service_name=serviceName&sender=sender", None)]
#[case::d1(
    "ovhcloud://:secret@default?service_name=serviceName&sender=sender",
    None
)]
fn testIncompleteDsnException(
    factory: OvhCloudTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_consumer_key("ovhcloud://key:secret@default?service_name=serviceName", None)]
#[case::missing_option_service_name("ovhcloud://key:secret@default?consumer_key=consumerKey", None)]
fn testMissingRequiredOptionException(
    factory: OvhCloudTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
