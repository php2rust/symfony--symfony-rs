//! Upstream: symfony/microsoft-teams-notifier Tests/MicrosoftTeamsTransportFactoryTest.php

use php2rs_rustfony_microsoft_teams_notifier::MicrosoftTeamsTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> MicrosoftTeamsTransportFactory {
    MicrosoftTeamsTransportFactory::default()
}

#[rstest]
#[case::d0("microsoftteams://host/webhook", "microsoftteams://host/webhook")]
#[case::d1(
    "microsoftteams://default.89.environment.api.powerplatform.com:443/powerautomate/automations/direct/workflows/abc/triggers/manual/paths/invoke?api-version=1&sp=%2Ftriggers%2Fmanual%2Frun&sv=1.0&sig=zzz-pke5SoaQgnoI8",
    "microsoftteams://default.89.environment.api.powerplatform.com:443/powerautomate/automations/direct/workflows/abc/triggers/manual/paths/invoke?api-version=1&sp=%2Ftriggers%2Fmanual%2Frun&sv=1.0&sig=zzz-pke5SoaQgnoI8"
)]
fn testCreate(factory: MicrosoftTeamsTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "microsoftteams://host/webhook")]
#[case::d1(false, "somethingElse://host/webhook")]
fn testSupports(
    factory: MicrosoftTeamsTransportFactory,
    #[case] expected: bool,
    #[case] dsn: &str,
) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://host/webhook", None)]
fn testUnsupportedSchemeException(
    factory: MicrosoftTeamsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}
