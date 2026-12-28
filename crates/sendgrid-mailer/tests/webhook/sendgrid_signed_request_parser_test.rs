//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Tests\Webhook\SendgridSignedRequestParserTest.php
//! (`ClockMock` is php-value's mocked clock).
//!
//! Upstream: symfony/sendgrid-mailer Tests/Webhook/SendgridSignedRequestParserTest.php

use php2rs_compatibility_tools::value::{base64, clock};
use php2rs_rustfony_sendgrid_mailer::remote_event::SendgridPayloadConverter;
use php2rs_rustfony_sendgrid_mailer::webhook::SendgridRequestParser;
use rsa::pkcs1::DecodeRsaPrivateKey as _;
use rsa::signature::{SignatureEncoding as _, Signer as _};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_webhook::Result;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, equals_recorded, mock_clock, recorded_fixture,
};

use super::{TIMESTAMP, crlf, fixtures, rejected, rejection, request};

/// `PRIVATE_KEY`: the base64 body of its `RSA PRIVATE KEY` PEM.
const PRIVATE_KEY: &str = concat!(
    "MIICWgIBAAKBgHH/ZmiTGDi6/1IIx4vOKedN24Zuxj9G0ioNpCbNssQlukWijQiz",
    "UaOZ98JgEA11jGY1gFwCKYVSH5e1ZWN+m4hdxNQoNn8QaODzyo2ocGbobzrIuMJp",
    "mroyl6WmNa0jW8DMoW1Mpsxo/Vw9FrkAL+eSYgR8ZFWeXbcD8yRfVm/lAgMBAAEC",
    "gYBDqSUtWHD96u9zz0Yw0pLIeMudBM6h6/T9hM8zQM+j4AipIAu5aEVCZzZIph+g",
    "/W3xlDu1YIsoWE/sCXw+C31gLgDAd/4++G+3nuQumv5TgdWyZkXrFZ+HiPk77fqh",
    "F6U+5vTSYS/BOueisDUY7ndgf9pFVZtj5rKHHOmL26KFgQJBAK6npY3H1UyYHi/t",
    "vaxH/5KVqBDWuUE1+MjyVF0KbjyZOzMka7/4DenbBsZRDCqNrP8psuCwOFPf+vwN",
    "uVmE7vECQQCnF4F/INbeZkL3EQTMhCF3kIuY9jtB/ah+FQ/zom0gcw4zNAzKVeFm",
    "SmCTAeZbqq+fTFgwueIE4mPv4hiT0Hg1AkBIqoGr6p+pPYUZxd1rh40i7Nc/Ikdz",
    "hUQcPw6woz1YQxypW5blCQyo5rL74g6gyc9XXn8JEuhspTzkj8U1JKTRAkASdDAj",
    "IDda3KRssP58r+MaV2ZzgE5PHXqsYhse50NyIALjeM4o0o9QQsqjscQFP7ahu0bK",
    "Kt1heLdc2PWp7Y45AkAdAVZd//vS9FLU397DZAf7h+5qhUmPkm8vxnehCH+olQXq",
    "SPExlMI7PVpISz7jk9hRF31NStTZok//CUcq+yxJ",
);

/// `SECRET`: the public key of [`PRIVATE_KEY`].
const SECRET: &str = "MIGeMA0GCSqGSIb3DQEBAQUAA4GMADCBiAKBgHH/ZmiTGDi6/1IIx4vOKedN24Zuxj9G0ioNpCbNssQlukWijQizUaOZ98JgEA11jGY1gFwCKYVSH5e1ZWN+m4hdxNQoNn8QaODzyo2ocGbobzrIuMJpmroyl6WmNa0jW8DMoW1Mpsxo/Vw9FrkAL+eSYgR8ZFWeXbcD8yRfVm/lAgMBAAE=";

const SIGNATURE_HEADER: &str = "X-Twilio-Email-Event-Webhook-Signature";

/// `base64_encode(openssl_sign($data, $signature, self::PRIVATE_KEY,
/// \OPENSSL_ALGO_SHA256))`: PKCS #1 v1.5 signatures are deterministic, so
/// this is PHP's signature.
fn sign(data: &str) -> String {
    let der = base64::decode_strict(PRIVATE_KEY.as_bytes()).expect("base64");
    let key = rsa::PrivateKey::from_pkcs1_der(&der).expect("an RSA key");
    let signature = rsa::pkcs1v15::SigningKey::<sha2::Sha256>::new(key).sign(data.as_bytes());
    base64::encode(&signature.to_vec())
}

struct SendgridSignedRequestParserTest;

impl AbstractRequestParserTestCase for SendgridSignedRequestParserTest {
    /// `new SendgridRequestParser(new SendgridPayloadConverter(), true)`:
    /// the constructor has no second parameter, PHP drops the extra
    /// argument.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(SendgridRequestParser::new(SendgridPayloadConverter))
    }

    fn get_secret(&self) -> String {
        SECRET.to_owned()
    }

    /// Upstream also calls `ClockMock::withClockMock(1600112502)` here; the
    /// tests hold that mock (a guard) while they parse.
    fn create_request(&self, payload: &str) -> Result<Request> {
        let signature = sign(&format!("1600112502{}", crlf(payload)));
        request(
            &[
                ("Content-Type", "application/json"),
                (
                    "HTTP_X-Twilio-Email-Event-Webhook-Signature",
                    signature.as_str(),
                ),
                ("HTTP_X-Twilio-Email-Event-Webhook-Timestamp", "1600112502"),
            ],
            payload,
        )
    }
}

/// `getPayloads()`: every fixture of `Fixtures/`.
#[rstest]
#[case::batch("batch.json")]
#[case::webhook("webhook.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);
    let _clock = clock::mock(TIMESTAMP);

    let parsed = SendgridSignedRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

/// `getToleratedClockOffsets()`.
#[rstest]
#[case::at_the_past_edge(300)]
#[case::at_the_future_edge(-300)]
fn testAcceptSignedRequestWithinTolerance(#[case] offset: i64) {
    let test = SendgridSignedRequestParserTest;
    let mut request = test
        .create_request(&recorded_fixture(fixtures(), "webhook.json").payload)
        .expect("a request");
    let _clock = clock::mock(TIMESTAMP + offset);

    assert!(
        test.create_request_parser()
            .parse(&mut request, &test.get_secret())
            .expect("parsed")
            .is_some()
    );
}

#[test]
fn testRejectUnsignedRequestBeforeParsingThePayload() {
    let test = SendgridSignedRequestParserTest;
    let _clock = clock::mock(TIMESTAMP);
    let mut request = test
        .create_request(r#"{"not":"an event"}"#)
        .expect("a request");
    request.headers_mut().remove(SIGNATURE_HEADER);

    let error = test
        .create_request_parser()
        .parse(&mut request, &test.get_secret())
        .expect_err("a RejectWebhookException");

    assert_eq!(rejected("Signature is required."), rejection(&error));
}

#[test]
fn testRejectForgedSignatureBeforeParsingThePayload() {
    let test = SendgridSignedRequestParserTest;
    let _clock = clock::mock(TIMESTAMP);
    let mut request = test
        .create_request(r#"{"not":"an event"}"#)
        .expect("a request");
    let signature_of_another_payload = test
        .create_request(r#"{"another":"payload"}"#)
        .expect("a request")
        .headers()
        .get(SIGNATURE_HEADER, None)
        .expect("a signature");
    request
        .headers_mut()
        .set(
            SIGNATURE_HEADER.as_bytes(),
            signature_of_another_payload,
            true,
        )
        .expect("set");

    let error = test
        .create_request_parser()
        .parse(&mut request, &test.get_secret())
        .expect_err("a RejectWebhookException");

    assert_eq!(rejected("Signature is wrong."), rejection(&error));
}

#[test]
fn testTheTimestampIsCheckedAgainstTheGivenClock() {
    let test = SendgridSignedRequestParserTest;
    let mut request = test
        .create_request(&recorded_fixture(fixtures(), "webhook.json").payload)
        .expect("a request");
    let _clock = clock::mock(TIMESTAMP + 86400);

    let parser =
        SendgridRequestParser::new(SendgridPayloadConverter).with_clock(mock_clock(TIMESTAMP));

    assert!(
        parser
            .parse(&mut request, &test.get_secret())
            .expect("parsed")
            .is_some()
    );
}
