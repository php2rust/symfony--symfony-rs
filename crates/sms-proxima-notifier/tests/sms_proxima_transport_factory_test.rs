//! Upstream: symfony/sms-proxima-notifier Tests/SmsProximaTransportFactoryTest.php

use php2rs_rustfony_sms_proxima_notifier::SmsProximaTransportFactory;
use symfony_notifier::test::http::{Returned, callback_client, mock_response};
use symfony_notifier::test::messages::sms;
use symfony_notifier::transport::{Dsn, TransportFactoryInterface, TransportInterface as _};

#[test]
fn testCreateWithValidDsn() {
    let transport = SmsProximaTransportFactory::default()
        .create_sms_proxima(&Dsn::new("sms-proxima://my-token@default?from=BOUTIQUE").unwrap())
        .unwrap();

    assert_eq!(
        "sms-proxima://sms-proxima.com?from=BOUTIQUE",
        transport.to_string()
    );
}

#[test]
fn testCreateWithCustomHost() {
    let dsn = Dsn::new("sms-proxima://my-token@example.com:8080?from=BOUTIQUE").unwrap();
    let transport = SmsProximaTransportFactory::default().create(&dsn).unwrap();

    assert_eq!(
        "sms-proxima://example.com:8080?from=BOUTIQUE",
        transport.to_string()
    );
}

#[test]
fn testSendWithDefaultHostTargetsSmsProximaApi() {
    let client = callback_client(|method, url, _| {
        assert_eq!("POST", method);
        assert_eq!("https://sms-proxima.com/api/sms/send", url);

        Returned::Response(mock_response(r#"{"ticket":"abc123"}"#, 200))
    });
    let transport = SmsProximaTransportFactory::new(None, Some(client))
        .create(&Dsn::new("sms-proxima://my-token@default?from=BOUTIQUE").unwrap())
        .unwrap();

    let sent_message = transport
        .send(&sms("+33612345678", "Hello"))
        .unwrap()
        .unwrap();

    assert_eq!(Some("abc123"), sent_message.get_message_id().as_deref());
}

#[test]
fn testCreateThrowsOnUnsupportedScheme() {
    let error = SmsProximaTransportFactory::default()
        .create_sms_proxima(&Dsn::new("other-scheme://token@default").unwrap())
        .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\UnsupportedSchemeException"));
}
