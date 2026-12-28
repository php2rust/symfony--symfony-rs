//! Upstream: symfony/google-chat-notifier Tests/GoogleChatTransportFactoryTest.php

use php2rs_rustfony_google_chat_notifier::GoogleChatTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> GoogleChatTransportFactory {
    GoogleChatTransportFactory::default()
}

#[rstest]
#[case::d0(
    "googlechat://chat.googleapis.com/AAAAA_YYYYY",
    "googlechat://abcde-fghij:kl_mnopqrstwxyz%3D@chat.googleapis.com/AAAAA_YYYYY"
)]
#[case::d1(
    "googlechat://chat.googleapis.com/AAAAA_YYYYY?thread_key=abcdefg",
    "googlechat://abcde-fghij:kl_mnopqrstwxyz%3D@chat.googleapis.com/AAAAA_YYYYY?thread_key=abcdefg"
)]
fn testCreate(factory: GoogleChatTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "googlechat://host/path")]
#[case::d1(false, "somethingElse://host/path")]
fn testSupports(factory: GoogleChatTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://host/path", None)]
fn testUnsupportedSchemeException(
    factory: GoogleChatTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_credentials(
    "googlechat://chat.googleapis.com/v1/spaces/AAAAA_YYYYY/messages",
    None
)]
fn testIncompleteDsnException(
    factory: GoogleChatTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
