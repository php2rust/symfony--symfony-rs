//! Upstream: symfony/line-bot-notifier Tests/LineBotTransportFactoryTest.php

use php2rs_rustfony_line_bot_notifier::LineBotTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;
use symfony_notifier::transport::Dsn;

const MOCK_TOKEN: &str = "eyJhbGciOiJIUzI1NiJ9.eyJSb2xlIjoiQWRtaW4iL+CJJc3N1ZXIiOiJJc3N1ZXIiLCJVc2VybmFtZSI6IkphdmFJblVzZSIsImV4cCI6MTcyODU1MjA3OSwiaW+F0IjoxNzI4NTUyMDc5fQ.SPKpGKwsXBay2uXDh7tATW20S2vZpw9qcmYjNp46Ir/AB/12345677=";

#[fixture]
fn factory() -> LineBotTransportFactory {
    LineBotTransportFactory::default()
}

#[rstest]
#[case::d0(
    "linebot://api.line.me?receiver=test",
    "linebot://eyJhbGciOiJIUzI1NiJ9.eyJSb2xlIjoiQWRtaW4iL%2BCJJc3N1ZXIiOiJJc3N1ZXIiLCJVc2VybmFtZSI6IkphdmFJblVzZSIsImV4cCI6MTcyODU1MjA3OSwiaW%2BF0IjoxNzI4NTUyMDc5fQ.SPKpGKwsXBay2uXDh7tATW20S2vZpw9qcmYjNp46Ir%2FAB%2F12345677%3D@default?receiver=test"
)]
fn testCreate(factory: LineBotTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "linebot://host?receiver=abc&token=token")]
#[case::d1(true, "linebot://host")]
#[case::d2(false, "somethingElse://host")]
fn testSupports(factory: LineBotTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host", None)]
#[case::d1("somethingElse://token@host?receiver=abc&token=token", None)]
fn testUnsupportedSchemeException(
    factory: LineBotTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("linebot://host.test?receiver=xxx", Some("User is not set."))]
fn testIncompleteDsnException(
    factory: LineBotTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("linebot://token@host", Some("receiver"))]
fn testMissingRequiredOptionException(
    factory: LineBotTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}

#[test]
fn testDsnToken() {
    let encoded_token = String::from_utf8(php2rs_compatibility_tools::value::url::urlencode(
        MOCK_TOKEN.as_bytes(),
    ))
    .unwrap();

    let uri = format!("linebot://{encoded_token}@default?receiver=test");
    let dsn = Dsn::new(&uri).unwrap();

    assert_eq!(Some(MOCK_TOKEN), dsn.get_user());
}
