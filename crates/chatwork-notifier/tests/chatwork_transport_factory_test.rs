//! Upstream: symfony/chatwork-notifier Tests/ChatworkTransportFactoryTest.php

use php2rs_rustfony_chatwork_notifier::ChatworkTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> ChatworkTransportFactory {
    ChatworkTransportFactory::default()
}

#[rstest]
#[case::d0(true, "chatwork://host?room_id=testRoomId")]
#[case::d1(false, "somethingElse://host?room_id=testRoomId")]
fn testSupports(factory: ChatworkTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    "chatwork://host.test?room_id=testRoomId",
    "chatwork://token@host.test?room_id=testRoomId"
)]
fn testCreate(factory: ChatworkTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::missing_token("chatwork://host.test?room_id=testRoomId")]
fn testIncompleteDsnException(factory: ChatworkTransportFactory, #[case] dsn: &str) {
    test_case::incomplete_dsn_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_option_room_id("chatwork://token@host")]
fn testMissingRequiredOptionException(factory: ChatworkTransportFactory, #[case] dsn: &str) {
    test_case::missing_required_option_exception(&factory, dsn, None);
}

#[rstest]
#[case::d0("somethingElse://token@host?room_id=testRoomId")]
#[case::d1("somethingElse://token@host")]
fn testUnsupportedSchemeException(factory: ChatworkTransportFactory, #[case] dsn: &str) {
    test_case::unsupported_scheme_exception(&factory, dsn, None);
}
