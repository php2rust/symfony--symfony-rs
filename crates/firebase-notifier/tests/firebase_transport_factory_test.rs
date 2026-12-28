//! Upstream: symfony/firebase-notifier Tests/FirebaseTransportFactoryTest.php

use php2rs_rustfony_firebase_notifier::FirebaseTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;
use symfony_notifier::transport::{Dsn, TransportFactoryInterface as _};

#[fixture]
fn factory() -> FirebaseTransportFactory {
    FirebaseTransportFactory::default()
}

#[rstest]
#[case::d0(
    "firebase://fcm.googleapis.com",
    "firebase://firebase-adminsdk@iam.gserviceaccount.com@default?project_id=PROJECT_ID&private_key_id=PRIVATE_KEY_ID&private_key=PRIVATE_KEY"
)]
fn testCreate(factory: FirebaseTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "firebase://username:password@default")]
#[case::d1(
    true,
    "firebase://firebase-adminsdk@iam.gserviceaccount.com@default?project_id=PROJECT_ID&private_key_id=PRIVATE_KEY_ID&private_key=PRIVATE_KEY"
)]
#[case::d2(false, "somethingElse://username:password@default")]
fn testSupports(factory: FirebaseTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://username:password@default", None)]
fn testUnsupportedSchemeException(
    factory: FirebaseTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("firebase://:password@default", None)]
fn testIncompleteDsnException(
    factory: FirebaseTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_project_id(
    "firebase://firebase-adminsdk@iam.gserviceaccount.com@default?private_key_id=PRIVATE_KEY_ID&private_key=PRIVATE_KEY",
    Some("project_id")
)]
#[case::missing_private_key_id(
    "firebase://firebase-adminsdk@iam.gserviceaccount.com@default?project_id=PROJECT_ID&private_key=PRIVATE_KEY",
    Some("private_key_id")
)]
#[case::missing_private_key(
    "firebase://firebase-adminsdk@iam.gserviceaccount.com@default?project_id=PROJECT_ID&private_key_id=PRIVATE_KEY_ID",
    Some("private_key")
)]
fn testMissingRequiredOptionException(
    factory: FirebaseTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}

#[rstest]
fn testLegacyDsnIsDeprecated(factory: FirebaseTransportFactory) {
    let (transport, deprecations) = symfony_deprecation_contracts::collect(|| {
        factory.create(&Dsn::new("firebase://username:password@default").unwrap())
    });

    assert_eq!(
        "firebase://fcm.googleapis.com",
        transport.unwrap().to_string()
    );
    assert_eq!(
        vec![
            "Since symfony/firebase-notifier 8.2: Using the \"firebase://USERNAME:PASSWORD@default\" DSN is deprecated, it cannot send messages since Google shut down the legacy Firebase Cloud Messaging API. Use \"firebase://CLIENT_EMAIL@default?project_id=...&private_key_id=...&private_key=...\" instead."
        ],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message))
            .collect::<Vec<_>>()
    );
}
