//! Port of Symfony\Component\Mailer\Bridge\Scaleway\Tests\Webhook\ScalewayRequestParserSignatureTest.php.
//!
//! Upstream: symfony/scaleway-mailer Tests/Webhook/ScalewayRequestParserSignatureTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, clock};
use php2rs_rustfony_scaleway_mailer::remote_event::ScalewayPayloadConverter;
use php2rs_rustfony_scaleway_mailer::webhook::ScalewayRequestParser;
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_http_client::HttpClientInterface;
use symfony_remote_event::event::MailerDeliveryEvent;
use symfony_webhook::client::{Parsed, RequestParserInterface as _};
use symfony_webhook::{Error, ExceptionClass, Result};

use super::support::{
    CERT_URL, NOW, TIMESTAMP, TOPIC_ARN, client, fixture, path, request, sign_envelope,
};

/// The arguments of `createSignedEnvelope()`.
struct Envelope<'a> {
    message_type: &'a str,
    key: &'a str,
    cert_url: &'a str,
    signature_version: &'a str,
    timestamp: &'a str,
    topic_arn: &'a str,
}

impl Default for Envelope<'_> {
    fn default() -> Self {
        Self {
            message_type: "Notification",
            key: "signing.key",
            cert_url: CERT_URL,
            signature_version: "2",
            timestamp: TIMESTAMP,
            topic_arn: TOPIC_ARN,
        }
    }
}

impl Envelope<'_> {
    /// `createSignedEnvelope(...)`.
    fn create(&self) -> PhpArray {
        let notification = self.message_type == "Notification";
        let mut envelope = PhpArray::new();
        for (key, value) in [
            ("Type", self.message_type),
            ("MessageId", "9ae5c56c-6c9c-42e5-b0b1-0fe0f8bbdbf7"),
            ("TopicArn", self.topic_arn),
            (
                "Message",
                if notification {
                    r#"{"type":"email_delivered","id":"af5c1aac-cf1b-4d4d-9e46-e6d0cd40b81c","email_id":"d4fbec9d-eed9-44d5-af47-c1126467a5ca","created_at":"2026-01-15T10:30:00Z","email_to":"recipient@example.com"}"#
                } else {
                    "You have chosen to subscribe to a topic."
                },
            ),
            ("Timestamp", self.timestamp),
            ("SignatureVersion", self.signature_version),
            ("SigningCertURL", self.cert_url),
        ] {
            envelope.insert(key, Value::from(value));
        }
        let keys: &[&str] = if notification {
            &["Message", "MessageId", "Timestamp", "TopicArn", "Type"]
        } else {
            envelope.insert("Token", Value::from("abc"));
            envelope.insert(
                "SubscribeURL",
                Value::from("https://messaging.s3.fr-par.scw.cloud/subscribe?token=abc"),
            );
            &[
                "Message",
                "MessageId",
                "SubscribeURL",
                "Timestamp",
                "Token",
                "TopicArn",
                "Type",
            ]
        };
        sign_envelope(&mut envelope, keys, self.key);
        envelope
    }
}

/// `createSignedEnvelope(type: $type)`.
fn of_type(message_type: &str) -> PhpArray {
    Envelope {
        message_type,
        ..Envelope::default()
    }
    .create()
}

/// `createParser($client)`.
fn create_parser(client: Arc<dyn HttpClientInterface>) -> ScalewayRequestParser {
    ScalewayRequestParser::new(ScalewayPayloadConverter, Some(client))
        .with_trust_chain(path("trust-chain.pem"))
}

/// `createCertClient()`.
fn cert_client() -> Arc<dyn HttpClientInterface> {
    client(|_, _| fixture("signing.crt"))
}

/// `new MockHttpClient(static fn () => throw new \LogicException(...))`.
fn no_client() -> Arc<dyn HttpClientInterface> {
    client(|_, url| panic!("a request of {url}"))
}

/// `$parser->parse($this->createRequest($envelope), $secret)`.
fn parse(
    parser: &ScalewayRequestParser,
    envelope: &PhpArray,
    secret: &str,
) -> Result<Option<Parsed>> {
    let _clock = clock::mock(NOW);
    parser.parse(&mut request(envelope), secret)
}

/// The `RejectWebhookException`'s message.
fn rejected(parser: &ScalewayRequestParser, envelope: &PhpArray) -> String {
    let error: Error = parse(parser, envelope, TOPIC_ARN).expect_err("a RejectWebhookException");
    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    error.message()
}

/// The name of the parsed `MailerDeliveryEvent`.
fn delivery(parser: &ScalewayRequestParser, envelope: &PhpArray) -> String {
    match parse(parser, envelope, TOPIC_ARN).expect("parsed") {
        Some(Parsed::Event(event)) => {
            assert!(matches!(
                event,
                symfony_remote_event::Event::MailerDelivery(_)
            ));
            event.remote_event().get_name().to_owned()
        }
        other => panic!("no event: {other:?}"),
    }
}

#[rstest]
#[case::no_milliseconds("2026-01-15T10:30:01Z")]
#[case::no_timezone("2026-01-15T10:30:01.000")]
#[case::unix_time("1768473001")]
#[case::relative("now")]
fn testRejectsMalformedTimestamp(#[case] timestamp: &str) {
    let envelope = Envelope {
        timestamp,
        ..Envelope::default()
    }
    .create();

    assert_eq!(
        "Payload is malformed.",
        rejected(&create_parser(cert_client()), &envelope)
    );
}

#[test]
fn testRejectsTamperedPayload() {
    let mut envelope = Envelope::default().create();
    envelope.insert(
        "Message",
        Value::from(
            r#"{"type":"email_delivered","id":"tampered","email_id":"tampered","created_at":"2026-01-15T10:30:00Z","email_to":"attacker@example.com"}"#,
        ),
    );

    assert_eq!(
        "Signature is invalid.",
        rejected(&create_parser(cert_client()), &envelope)
    );
}

#[rstest]
#[case("Notification", "Message")]
#[case("Notification", "Subject")]
#[case("SubscriptionConfirmation", "SubscribeURL")]
#[case("SubscriptionConfirmation", "Token")]
fn testRejectsNonStringSignedField(#[case] message_type: &str, #[case] field: &str) {
    let mut envelope = of_type(message_type);
    envelope.insert(
        field,
        Value::Array(PhpArray::list([Value::from("not a string")])),
    );

    assert_eq!(
        "Payload is malformed.",
        rejected(&create_parser(cert_client()), &envelope)
    );
}

#[test]
fn testRejectsCertificateNotIssuedByTrustedCA() {
    // the signature itself is valid, but the certificate is not issued by
    // the bundled CA
    let envelope = Envelope {
        key: "rogue.key",
        ..Envelope::default()
    }
    .create();
    let parser = create_parser(client(|_, _| fixture("rogue.crt")));

    assert_eq!("Signature is invalid.", rejected(&parser, &envelope));
}

#[rstest]
#[case::plain_http("http://messaging.s3.fr-par.scw.cloud/certs/cert-11111111.pem")]
#[case::other_domain("https://example.com/cert.pem")]
#[case::other_bucket_on_scaleway_object_storage("https://attacker.s3.fr-par.scw.cloud/cert.pem")]
#[case::lookalike_domain("https://messaging.s3.fr-par.scw.cloud.example.com/cert.pem")]
#[case::userinfo_trick("https://messaging.s3.fr-par.scw.cloud@example.com/cert.pem")]
#[case::private_address("https://169.254.169.254/latest/meta-data/")]
#[case::explicit_port("https://messaging.s3.fr-par.scw.cloud:8443/cert.pem")]
#[case::backslash_after_host("https://messaging.s3.fr-par.scw.cloud\\@example.com/cert.pem")]
#[case::host_without_path("https://messaging.s3.fr-par.scw.cloud")]
#[case::leading_whitespace(" https://messaging.s3.fr-par.scw.cloud/cert.pem")]
fn testRejectsSigningCertUrlOnForeignHostWithoutFetchingIt(#[case] cert_url: &str) {
    let envelope = Envelope {
        cert_url,
        ..Envelope::default()
    }
    .create();

    assert_eq!(
        "The signing certificate URL must point to Scaleway over HTTPS.",
        rejected(&create_parser(no_client()), &envelope)
    );
}

#[test]
fn testAcceptsSigningCertUrlOnEveryScalewayRegion() {
    let envelope = Envelope {
        cert_url: "https://messaging.s3.nl-ams.scw.cloud/nl-ams/sns/sns_certificate_123.crt",
        ..Envelope::default()
    }
    .create();

    delivery(&create_parser(cert_client()), &envelope);
}

#[test]
fn testRejectsUnsupportedSignatureVersion() {
    let mut envelope = Envelope::default().create();
    envelope.insert("SignatureVersion", Value::from("3"));

    assert_eq!(
        "Unsupported signature version \"3\".",
        rejected(&create_parser(cert_client()), &envelope)
    );
}

#[test]
fn testAcceptsSha1Signature() {
    let envelope = Envelope {
        signature_version: "1",
        ..Envelope::default()
    }
    .create();

    assert_eq!(
        MailerDeliveryEvent::DELIVERED,
        delivery(&create_parser(cert_client()), &envelope)
    );
}

#[test]
fn testConfirmsSubscription() {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&requests);
    let parser = create_parser(client(move |method, url| {
        seen.lock()
            .unwrap()
            .push((method.to_owned(), url.to_owned()));
        if url == CERT_URL {
            fixture("signing.crt")
        } else {
            "OK".to_owned()
        }
    }));

    let parsed = parse(&parser, &of_type("SubscriptionConfirmation"), TOPIC_ARN).expect("parsed");

    assert!(parsed.is_none());
    let requests = requests.lock().unwrap();
    assert_eq!(2, requests.len());
    assert_eq!(
        (
            "GET".to_owned(),
            "https://messaging.s3.fr-par.scw.cloud/subscribe?token=abc".to_owned()
        ),
        requests[1]
    );
}

#[rstest]
#[case::notification("Notification")]
#[case::subscription_confirmation("SubscriptionConfirmation")]
#[case::unsubscribe_confirmation("UnsubscribeConfirmation")]
fn testRejectsUnexpectedTopicWithoutMakingARequest(#[case] message_type: &str) {
    let envelope = Envelope {
        message_type,
        topic_arn: "arn:scw:sns:fr-par:attacker:mailer-events",
        ..Envelope::default()
    }
    .create();

    assert_eq!(
        "Topic ARN does not match the expected value.",
        rejected(&create_parser(no_client()), &envelope)
    );
}

#[test]
fn testRequiresANonEmptySecret() {
    let error = parse(
        &create_parser(no_client()),
        &of_type("SubscriptionConfirmation"),
        "",
    )
    .expect_err("an InvalidArgumentException");

    let Error::Bridge { class, message, .. } = error else {
        panic!("another exception: {error:?}");
    };
    assert_eq!(
        "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException",
        class
    );
    assert_eq!("A non-empty secret is required.", message);
}

#[test]
fn testIgnoresUnsubscribeConfirmation() {
    let parsed = parse(
        &create_parser(cert_client()),
        &of_type("UnsubscribeConfirmation"),
        TOPIC_ARN,
    );

    assert!(parsed.expect("parsed").is_none());
}

/// A client that counts its requests and answers with the certificate file
/// that `served` names.
fn counting_client(
    served: &Arc<Mutex<&'static str>>,
) -> (Arc<dyn HttpClientInterface>, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let (counter, served) = (Arc::clone(&count), Arc::clone(served));
    let client = client(move |_, _| {
        counter.fetch_add(1, Ordering::SeqCst);
        fixture(*served.lock().unwrap())
    });
    (client, count)
}

#[test]
fn testCertificateIsCached() {
    let (client, count) = counting_client(&Arc::new(Mutex::new("signing.crt")));
    let parser = create_parser(client).with_cache(Arc::new(ArrayAdapter::new()));

    delivery(&parser, &Envelope::default().create());
    delivery(&parser, &Envelope::default().create());

    assert_eq!(1, count.load(Ordering::SeqCst));
}

#[test]
fn testRotatedCertificateIsRefetched() {
    let served = Arc::new(Mutex::new("signing2.crt"));
    let (client, count) = counting_client(&served);
    let parser = create_parser(client).with_cache(Arc::new(ArrayAdapter::new()));

    // prime the cache with the old certificate
    let old = Envelope {
        key: "signing2.key",
        ..Envelope::default()
    }
    .create();
    delivery(&parser, &old);

    // the certificate has been rotated: the cached one no longer matches
    // the signature
    *served.lock().unwrap() = "signing.crt";
    delivery(&parser, &Envelope::default().create());

    assert_eq!(2, count.load(Ordering::SeqCst));
}
