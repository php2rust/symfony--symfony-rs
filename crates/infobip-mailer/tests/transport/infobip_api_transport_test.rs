//! Port of Symfony\Component\Mailer\Bridge\Infobip\Tests\Transport\InfobipApiTransportTest.php.
//!
//! The anonymous `MockHttpClient` subclass of `setUp()` turns a generator
//! body into a string; the port sends the body as a string already.
//!
//! Upstream: symfony/infobip-mailer Tests/Transport/InfobipApiTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_infobip_mailer::transport::InfobipApiTransport;
use rstest::{fixture, rstest};
use symfony_http_client::MockResponse;
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::test::api::{at, callback_client, string_of};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::{SentMessage, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;

/// `InfobipApiTransportTest::KEY`.
const KEY: &str = "k3y";

const MINIMAL_BODY: &str = r#"--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="from"

from@example.com
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="subject"

Subject of the email
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="to"

to@example.com
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="text"

Some text
--%s--"#;

const FULL_BODY: &str = r#"--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="from"

"From" <from@example.com>
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="subject"

Subject of the email
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="to"

to1@example.com
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="to"

to2@example.com
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="cc"

cc@example.com
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="bcc"

bcc@example.com
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="replyto"

replyTo@example.com
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="text"

Some text
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="HTML"

<html><p>Hello!</p></html>
--%s--"#;

const ATTACHMENTS_BODY: &str = r#"%a
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="text"

foobar
--%s
Content-Type: text/plain
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="attachment"; filename="attachment.txt"

some attachment
--%s
Content-Type: text/plain
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="inlineImage"; filename="inline.txt"

some inline attachment
--%s--"#;

const HEADERS_BODY: &str = r#"%a
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="intermediateReport"

true
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="notifyUrl"

https://foo.bar
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="notifyContentType"

application/json
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="messageId"

RANDOM-CUSTOM-ID
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="track"

false
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="trackingUrl"

https://bar.foo
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="trackClicks"

true
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="trackOpens"

true
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="ipPoolId"

pool-123
--%s--"#;

const CASE_INSENSITIVE_BODY: &str = r#"%a
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="messageId"

RANDOM-CUSTOM-ID
--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: 8bit
Content-Disposition: form-data; name="track"

false
--%s--"#;

const MINIMAL_MESSAGE: &str = r"Subject: Subject of the email
From: from@example.com
To: to@example.com
Message-ID: <%x@example.com>
MIME-Version: %f
Date: %s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: quoted-printable

Some text";

const FULL_MESSAGE: &str = r"Subject: Subject of the email
From: From <from@example.com>
To: to1@example.com, to2@example.com
Cc: cc@example.com
Date: Thu, 28 Apr 2022 14:00:00 +0000
Reply-To: replyTo@example.com
Message-ID: <%x@example.com>
MIME-Version: 1.0
Content-Type: multipart/alternative; boundary=%s

--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: quoted-printable

Some text
--%s
Content-Type: text/html; charset=utf-8
Content-Transfer-Encoding: quoted-printable

<html><p>Hello!</p></html>
--%s--";

const ATTACHMENTS_MESSAGE: &str = r"%a
Content-Type: multipart/mixed; boundary=%s

--%s
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: quoted-printable

foobar
--%s
Content-Type: text/plain; name=attachment.txt
Content-Transfer-Encoding: base64
Content-Disposition: attachment; name=attachment.txt;
 filename=attachment.txt

c29tZSBhdHRhY2htZW50
--%s
Content-Type: text/plain; name=inline.txt
Content-Transfer-Encoding: base64
Content-Disposition: inline; name=inline.txt; filename=inline.txt

c29tZSBpbmxpbmUgYXR0YWNobWVudA==
--%s--";

const HEADERS_MESSAGE: &str = r"%a
X-Infobip-IntermediateReport: true
X-Infobip-NotifyUrl: https://foo.bar
X-Infobip-NotifyContentType: application/json
X-Infobip-MessageId: RANDOM-CUSTOM-ID
X-Infobip-Track: false
X-Infobip-TrackingUrl: https://bar.foo
X-Infobip-TrackClicks: true
X-Infobip-TrackOpens: true
X-Infobip-IpPoolId: pool-123
%a";

/// `assertStringMatchesFormat()` (PHPUnit compares with `\n` line ends).
fn assert_matches_format(format: &str, actual: &[u8]) {
    let actual = String::from_utf8_lossy(actual).replace("\r\n", "\n");
    assert!(
        string_matches_format(format.as_bytes(), actual.as_bytes()),
        "{actual}\ndoes not match\n{format}"
    );
}

/// `setUp()`: the response the client gives, and the transport.
struct Setup {
    response: Arc<Mutex<Arc<MockResponse>>>,
    transport: InfobipApiTransport,
}

impl Setup {
    /// `$this->response = $response`.
    fn set_response(&self, response: Arc<MockResponse>) {
        *self.response.lock().unwrap_or_else(PoisonError::into_inner) = response;
    }

    /// `$this->response`.
    fn response(&self) -> Arc<MockResponse> {
        Arc::clone(&self.response.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// `$this->response->getRequestOptions()['body']`.
    fn body(&self) -> String {
        string_of(at(&self.response().get_request_options(), "body"))
    }

    /// `$this->transport->send($email)`.
    fn send(&self, email: Email) -> symfony_mailer::Result<SentMessage> {
        self.transport
            .send(&SharedMessage::new(email), None)
            .map(|sent| sent.expect("a sent message"))
    }
}

#[fixture]
fn setup() -> Setup {
    let response = Arc::new(Mutex::new(MockResponse::new("{}", PhpArray::new())));
    let current = Arc::clone(&response);
    let client = callback_client(move |_, _, _| {
        Returned::from(Arc::clone(
            &current.lock().unwrap_or_else(PoisonError::into_inner),
        ))
    });
    let transport = InfobipApiTransport::new(KEY, Some(client), None, None)
        .expect("transport")
        .set_host(Some("99999.api.infobip.com"));
    Setup {
        response,
        transport,
    }
}

/// `basicValidEmail()`.
fn basic_valid_email() -> Email {
    let mut email = Email::new(None, None);
    email.subject("Email sent").expect("subject");
    email.from(["foo@example.com"]).expect("from");
    email.to(["bar@example.com"]).expect("to");
    email
        .text(Some(Body::from("foobar")), "utf-8")
        .expect("text");
    email
}

fn minimal_email() -> Email {
    let mut email = Email::new(None, None);
    email.subject("Subject of the email").expect("subject");
    email.from(["from@example.com"]).expect("from");
    email.to(["to@example.com"]).expect("to");
    email
        .text(Some(Body::from("Some text")), "utf-8")
        .expect("text");
    email
}

fn full_email() -> Email {
    let mut email = Email::new(None, None);
    email.subject("Subject of the email").expect("subject");
    email.from(["From <from@example.com>"]).expect("from");
    email
        .to(["to1@example.com", "to2@example.com"])
        .expect("to");
    email
        .text(Some(Body::from("Some text")), "utf-8")
        .expect("text");
    email
        .html(Some(Body::from("<html><p>Hello!</p></html>")), "utf-8")
        .expect("html");
    email.bcc(["bcc@example.com"]).expect("bcc");
    email.cc(["cc@example.com"]).expect("cc");
    // upstream writes '2022-04-28 14:00.00', which PHP reads as 14:00:00;
    // the date port does not read that form
    email
        .date(
            DateTimeImmutable::new("2022-04-28 14:00:00", Some(&DateTimeZone::utc()))
                .expect("date"),
        )
        .expect("date");
    email.reply_to(["replyTo@example.com"]).expect("reply to");
    email
}

fn email_with_attachments() -> Email {
    let mut email = basic_valid_email();
    email
        .text(Some(Body::from("foobar")), "utf-8")
        .expect("text");
    email.add_part(
        DataPart::new(
            "some attachment",
            Some(b"attachment.txt"),
            Some("text/plain"),
            None,
        )
        .expect("part"),
    );
    let mut inline = DataPart::new(
        "some inline attachment",
        Some(b"inline.txt"),
        Some("text/plain"),
        None,
    )
    .expect("part");
    inline.as_inline();
    email.add_part(inline);
    email
}

fn email_with_headers() -> Email {
    let mut email = basic_valid_email();
    let headers = email.get_headers_mut();
    for (name, value) in [
        ("X-Infobip-IntermediateReport", "true"),
        ("X-Infobip-NotifyUrl", "https://foo.bar"),
        ("X-Infobip-NotifyContentType", "application/json"),
        ("X-Infobip-MessageId", "RANDOM-CUSTOM-ID"),
        ("X-Infobip-Track", "false"),
        ("X-Infobip-TrackingUrl", "https://bar.foo"),
        ("X-Infobip-TrackClicks", "true"),
        ("X-Infobip-TrackOpens", "true"),
        ("X-Infobip-IpPoolId", "pool-123"),
    ] {
        headers.add_text_header(name, value).expect("header");
    }
    email
}

#[rstest]
fn testToString(setup: Setup) {
    assert_eq!(
        "infobip+api://99999.api.infobip.com",
        setup.transport.to_string()
    );
}

#[rstest]
fn testInfobipShouldBeCalledWithTheRightMethodAndUrlAndHeaders(setup: Setup) {
    setup.send(basic_valid_email()).expect("sent");

    let response = setup.response();
    assert_eq!(Some("POST"), response.get_request_method().as_deref());
    assert_eq!(
        "https://99999.api.infobip.com/email/3/send",
        response
            .get_request_url()
            .map_or_default(|u| u.to_string_lossy().into_owned())
    );
    let options = response.get_request_options();
    let Value::Array(headers) = at(&options, "headers") else {
        panic!("headers");
    };
    let header = |i: i64| string_of(headers.get(&Key::Int(i)).unwrap_or(&Value::Null));
    assert_eq!(4, headers.len());
    assert!(string_matches_format(
        b"Content-Type: multipart/form-data; boundary=%s",
        header(0).as_bytes()
    ));
    assert_eq!("Authorization: App k3y", header(1));
    assert_eq!("Accept: application/json", header(2));
    assert!(string_matches_format(
        b"Content-Length: %d",
        header(3).as_bytes()
    ));
}

#[rstest]
fn testSendMinimalEmailShouldCalledInfobipWithTheRightParameters(setup: Setup) {
    setup.send(minimal_email()).expect("sent");

    assert_matches_format(MINIMAL_BODY, setup.body().as_bytes());
}

#[rstest]
fn testSendFullEmailShouldCalledInfobipWithTheRightParameters(setup: Setup) {
    setup.send(full_email()).expect("sent");

    assert_matches_format(FULL_BODY, setup.body().as_bytes());
}

#[rstest]
fn testSendEmailWithAttachmentsShouldCalledInfobipWithTheRightParameters(setup: Setup) {
    setup.send(email_with_attachments()).expect("sent");

    assert_matches_format(ATTACHMENTS_BODY, setup.body().as_bytes());
}

#[rstest]
fn testSendEmailWithInlineImagesShouldReferenceThemByFileName(setup: Setup) {
    let mut image =
        DataPart::new("some image", Some(b"logo.png"), Some("image/png"), None).expect("part");
    image.as_inline();
    let cid = image.get_content_id().expect("cid");

    let mut email = basic_valid_email();
    email
        .html(
            Some(Body::from(format!(
                "<img src=\"cid:{cid}\"><img src=\"cid:photo.jpg\">"
            ))),
            "utf-8",
        )
        .expect("html");
    email.add_part(image);
    email
        .embed("some photo", Some(b"photo.jpg"), Some("image/jpeg"))
        .expect("embed");

    setup.send(email).expect("sent");

    let body = setup.body();
    assert!(body.contains(
        "name=\"HTML\"\r\n\r\n<img src=\"cid:logo.png\"><img src=\"cid:photo.jpg\">\r\n"
    ));
    assert!(body.contains("name=\"inlineImage\"; filename=\"logo.png\""));
    assert!(body.contains("name=\"inlineImage\"; filename=\"photo.jpg\""));
}

#[rstest]
#[case::double_quote("logo\" width=\"1.png")]
#[case::single_quote("logo' width='1.png")]
#[case::space("logo width=1.png")]
#[case::tab("logo\twidth=1.png")]
#[case::angle_brackets("logo><b>.png")]
#[case::backtick("logo`.png")]
fn testSendEmailWithInlineImagesReferencedByContentIdKeepsTheMarkup(
    setup: Setup,
    #[case] name: &str,
) {
    let mut image =
        DataPart::new("some image", Some(name.as_bytes()), Some("image/png"), None).expect("part");
    image.as_inline();
    let content_id = image.get_content_id().expect("cid");
    let mut email = basic_valid_email();
    email
        .html(
            Some(Body::from(format!(
                "<img src=\"cid:{content_id}\" alt=logo>"
            ))),
            "utf-8",
        )
        .expect("html");
    email.add_part(image);

    setup.send(email).expect("sent");

    let body = setup.body();
    assert!(body.contains(&format!(
        "name=\"HTML\"\r\n\r\n<img src=\"cid:{content_id}\" alt=logo>\r\n"
    )));
    assert!(body.contains(&format!("name=\"inlineImage\"; filename=\"{content_id}\"")));
}

#[rstest]
fn testSendEmailWithHeadersShouldCalledInfobipWithTheRightParameters(setup: Setup) {
    setup.send(email_with_headers()).expect("sent");

    assert_matches_format(HEADERS_BODY, setup.body().as_bytes());
}

#[rstest]
fn testHeaderNamesAreCaseInsensitive(setup: Setup) {
    let mut email = basic_valid_email();
    email
        .get_headers_mut()
        .add_text_header("x-infobip-messageid", "RANDOM-CUSTOM-ID")
        .expect("header")
        .add_text_header("X-INFOBIP-TRACK", "false")
        .expect("header");

    setup.send(email).expect("sent");

    assert_matches_format(CASE_INSENSITIVE_BODY, setup.body().as_bytes());
}

#[rstest]
fn testSendMinimalEmailWithSuccess(setup: Setup) {
    let sent_message = setup.send(minimal_email()).expect("sent");

    assert_matches_format(MINIMAL_MESSAGE, &sent_message.to_string().expect("string"));
}

#[rstest]
fn testSendFullEmailWithSuccess(setup: Setup) {
    let sent_message = setup.send(full_email()).expect("sent");

    assert_matches_format(FULL_MESSAGE, &sent_message.to_string().expect("string"));
    let bcc = sent_message
        .get_original_message()
        .with_email_mut(|email| email.get_bcc())
        .expect("an Email");
    assert_eq!(
        vec![Address::new("bcc@example.com", "").expect("address")],
        bcc
    );
}

#[rstest]
fn testSendEmailWithAttachmentsWithSuccess(setup: Setup) {
    let sent_message = setup.send(email_with_attachments()).expect("sent");

    assert_matches_format(
        ATTACHMENTS_MESSAGE,
        &sent_message.to_string().expect("string"),
    );
}

#[rstest]
fn testSendEmailWithHeadersWithSuccess(setup: Setup) {
    let sent_message = setup.send(email_with_headers()).expect("sent");

    assert_matches_format(HEADERS_MESSAGE, &sent_message.to_string().expect("string"));
}

#[rstest]
fn testSentMessageShouldCaptureInfobipMessageId(setup: Setup) {
    setup.set_response(MockResponse::new(
        r#"{"messages": [{"messageId": "somexternalMessageId0"}]}"#,
        PhpArray::new(),
    ));

    let sent_message = setup.send(basic_valid_email()).expect("sent");

    assert_eq!("somexternalMessageId0", sent_message.get_message_id());
}

fn http_transport_error(setup: &Setup) -> symfony_mailer::Error {
    let error = setup
        .send(basic_valid_email())
        .expect_err("an HttpTransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    error
}

#[rstest]
fn testInfobipResponseShouldNotBeEmpty(setup: Setup) {
    setup.set_response(MockResponse::new("", PhpArray::new()));

    let error = http_transport_error(&setup);
    assert!(error.message().contains("Unable to send an email: \"\""));
}

#[rstest]
fn testInfobipResponseShouldBeStatusCode200(setup: Setup) {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::from(400));
    setup.set_response(MockResponse::new(
        r#"{"requestError": {"serviceException": {"messageId": "string","text": "string"}}}"#,
        info,
    ));

    let error = http_transport_error(&setup);
    assert!(error.message().contains(
        r#"Unable to send an email: "{"requestError": {"serviceException": {"messageId": "string","text": "string"}}}" (code 400)"#
    ));
}

#[rstest]
fn testInfobipHttpConnectionFailed(setup: Setup) {
    let mut info = PhpArray::new();
    info.insert("error", Value::from("Test error"));
    setup.set_response(MockResponse::new("", info));

    let error = http_transport_error(&setup);
    assert!(
        error
            .message()
            .contains("Could not reach the remote Infobip server.")
    );
}

/// Adds a tracking header with both flags `on`.
fn track(email: &mut Email, on: bool) {
    email
        .get_headers_mut()
        .add(TrackingHeader::create(Some(on), Some(on)).expect("tracking"))
        .expect("header");
}

/// `assertMatchesRegularExpression('/name="$name"\R\R$value\R/s', $body)`
/// for both tracking fields.
fn assert_tracking(body: &str, opens: &str, clicks: &str) {
    for (name, value) in [("trackOpens", opens), ("trackClicks", clicks)] {
        assert!(
            body.contains(&format!("name=\"{name}\"\r\n\r\n{value}\r\n")),
            "{name}: {body}"
        );
    }
}

#[rstest]
fn testTrackingHeaderMapsToTrackOpensAndTrackClicks(setup: Setup) {
    let mut enabled = basic_valid_email();
    track(&mut enabled, true);
    setup.send(enabled).expect("sent");
    assert_tracking(&setup.body(), "true", "true");

    let mut disabled = basic_valid_email();
    track(&mut disabled, false);
    setup.send(disabled).expect("sent");
    assert_tracking(&setup.body(), "false", "false");
}

#[rstest]
fn testExplicitInfobipTrackingHeadersOverrideGenericTrackingHeaderRegardlessOfOrder(setup: Setup) {
    let native = |email: &mut Email| {
        email
            .get_headers_mut()
            .add_text_header("X-Infobip-TrackClicks", "false")
            .expect("header");
    };

    let mut tracking_header_first = basic_valid_email();
    track(&mut tracking_header_first, true);
    native(&mut tracking_header_first);
    setup.send(tracking_header_first).expect("sent");
    assert_tracking(&setup.body(), "true", "false");

    let mut native_header_first = basic_valid_email();
    native(&mut native_header_first);
    track(&mut native_header_first, true);
    setup.send(native_header_first).expect("sent");
    assert_tracking(&setup.body(), "true", "false");
}

#[test]
fn testRejectedEmailIsNotReportedAsSent() {
    let setup = setup();
    setup.set_response(MockResponse::new(
        r#"{"messages":[{"messageId":"123","status":{"groupName":"REJECTED","name":"REJECTED_SENDER"}}]}"#,
        PhpArray::new(),
    ));

    let error = setup
        .send(basic_valid_email())
        .expect_err("an HttpTransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert!(error.message().contains("REJECTED_SENDER"));
}

#[test]
fn testPartialRejectionDoesNotTriggerFailover() {
    let setup = setup();
    setup.set_response(MockResponse::new(
        r#"{"messages":[{"messageId":"123","status":{"groupName":"REJECTED"}},{"messageId":"456","status":{"groupName":"PENDING"}}]}"#,
        PhpArray::new(),
    ));

    assert!(setup.send(basic_valid_email()).is_ok());
}

#[test]
fn testBodiesEqualToZero() {
    let setup = setup();
    let mut email = basic_valid_email();
    email
        .text(Some(Body::from("0")), "utf-8")
        .expect("text")
        .html(Some(Body::from("0")), "utf-8")
        .expect("html");

    setup.send(email).expect("sent");

    let body = setup.body();
    assert!(body.contains("name=\"text\"\r\n\r\n0\r\n"));
    assert!(body.contains("name=\"HTML\"\r\n\r\n0\r\n"));
}
