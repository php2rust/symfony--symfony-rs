//! Port of Symfony\Component\Mailer\Bridge\ZohoCpaas\Tests\Transport\ZohoCpaasApiTransportTest.php.
//!
//! Upstream: symfony/zoho-cpaas-mailer Tests/Transport/ZohoCpaasApiTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_zoho_cpaas_mailer::transport::ZohoCpaasApiTransport;
use rstest::rstest;
use symfony_http_client::MockHttpClient;
use symfony_http_client::mock_http_client::{ResponseFactory, Returned};
use symfony_http_client::response::MockResponse;
use symfony_mailer::SharedMessage;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::test::api::{
    Exchange, array, envelope, exchange, has_key, mail, path, string_of,
};
use symfony_mailer::transport::TransportInterface as _;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mime::part::{Body, DataPart};
use symfony_mime::stream::Stream;
use symfony_mime::{Address, Email};

const OK: (&str, i64) = (r#"{"data":[],"message":"OK","request_id":"req-1234"}"#, 200);

fn transport(client: Option<SharedHttpClient>) -> ZohoCpaasApiTransport {
    ZohoCpaasApiTransport::new("KEY", client, None, None).expect("transport")
}

fn send(email: Email) -> Exchange {
    let sent = exchange(|client| transport(Some(client)), email, None, OK);
    assert!(sent.sent.is_ok());
    sent
}

/// `(new Email())->from('foo@example.com')->to('bar@example.com')
/// ->subject('An email')`.
fn base() -> Email {
    let mut email = mail("foo@example.com", &["bar@example.com"]);
    email.subject("An email").expect("subject");
    email
}

fn html(html: &str) -> Email {
    let mut email = base();
    email.html(Some(Body::from(html)), "utf-8").expect("html");
    email
}

fn text(mut email: Email) -> Email {
    email
        .text(Some(Body::from("Test email body")), "utf-8")
        .expect("text");
    email
}

fn png(name: &str) -> DataPart {
    DataPart::new("bytes", Some(name.as_bytes()), Some("image/png"), None).expect("part")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// `array_column($body[$list], $key)`.
fn column(sent: &Exchange, list: &str, key: &str) -> Vec<String> {
    match path(&sent.body, list) {
        Value::Array(list) => list
            .values()
            .map(|item| string_of(path(item, key)))
            .collect(),
        _ => Vec::new(),
    }
}

#[rstest]
#[case::default(transport(None), "zohocpaas+api://cpaas.zoho.com")]
#[case::host(
    transport(None).set_host(Some("cpaas.zoho.eu")),
    "zohocpaas+api://cpaas.zoho.eu"
)]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "zohocpaas+api://example.com:99"
)]
fn testToString(#[case] transport: ZohoCpaasApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let mut email = text(html(
        "<html lang=\"en\"><body><p>Test email body</p></body></html>",
    ));
    email
        .from([address("foo@example.com", "Ms. Foo Bar")])
        .expect("from")
        .to([address("bar@example.com", "Mr. Recipient")])
        .expect("to")
        .cc(["cc@example.com"])
        .expect("cc")
        .bcc(["bcc@example.com"])
        .expect("bcc")
        .reply_to([
            address("reply@example.com", "Ms. Reply"),
            address("other@example.com", ""),
        ])
        .expect("reply-to");
    email
        .get_headers_mut()
        .add_text_header("List-Unsubscribe", "<https://example.com/unsubscribe>")
        .expect("header");

    let sent = exchange(
        |client| transport(Some(client)).set_host(Some("cpaas.zoho.eu")),
        email,
        None,
        (
            r#"{"data":[{"code":"EM_104","additional_info":[],"message":"Email request received"}],"message":"OK","request_id":"req-1234"}"#,
            200,
        ),
    );

    assert_eq!("POST", sent.method);
    assert_eq!("https://cpaas.zoho.eu/v1.1/email", sent.url);
    assert!(
        sent.headers()
            .contains(&"Authorization: Zoho-enczapikey KEY".to_owned())
    );
    assert_eq!(
        array(
            r#"{
            "from": {"address": "foo@example.com", "name": "Ms. Foo Bar"},
            "to": [{"email_address": {"address": "bar@example.com", "name": "Mr. Recipient"}}],
            "cc": [{"email_address": {"address": "cc@example.com"}}],
            "bcc": [{"email_address": {"address": "bcc@example.com"}}],
            "reply_to": [
                {"address": "reply@example.com", "name": "Ms. Reply"},
                {"address": "other@example.com"}
            ],
            "subject": "An email",
            "htmlbody": "<html lang=\"en\"><body><p>Test email body</p></body></html>",
            "textbody": "Test email body",
            "mime_headers": {"List-Unsubscribe": "<https://example.com/unsubscribe>"}
        }"#
        ),
        sent.body
    );
    assert_eq!("req-1234", sent.message_id());
}

#[test]
fn testSendAcceptsCreated() {
    // The live API answers a send with 201, the documentation shows 200
    let sent = exchange(
        |client| transport(Some(client)),
        text(base()),
        None,
        (r#"{"data":[],"message":"OK","request_id":"req-5678"}"#, 201),
    );

    assert_eq!("req-5678", sent.message_id());
}

#[test]
fn testSendWithAttachmentAndInlineImage() {
    let mut email = html("<html lang=\"en\"><body><img src=\"cid:logo\"></body></html>");
    email
        .attach("some text", Some(b"notes.txt"), Some("text/plain"))
        .expect("attach")
        .embed("image-bytes", Some(b"logo"), Some("image/png"))
        .expect("embed");

    let sent = send(email);

    assert_eq!(
        &array(r#"[{"content":"c29tZSB0ZXh0","mime_type":"text/plain","name":"notes.txt"}]"#),
        path(&sent.body, "attachments")
    );
    assert_eq!(
        &array(
            r#"[{"content":"aW1hZ2UtYnl0ZXM=","mime_type":"image/png","name":"logo","cid":"logo"}]"#
        ),
        path(&sent.body, "inline_images")
    );
}

fn tracked(opens: Option<bool>, clicks: Option<bool>) -> Email {
    let mut email = text(base());
    email
        .get_headers_mut()
        .add(TrackingHeader::create(opens, clicks).expect("tracking"))
        .expect("header");
    email
}

#[test]
fn testSendWithTrackingHeader() {
    let sent = send(tracked(Some(false), Some(true)));

    assert_eq!(&Value::from(false), path(&sent.body, "track_opens"));
    assert_eq!(&Value::from(true), path(&sent.body, "track_clicks"));
    assert!(!has_key(&sent.body, "mime_headers"));
}

#[test]
fn testSendLeavesTrackingToTheAgentWithoutTheHeader() {
    let sent = send(text(base()));

    assert!(!has_key(&sent.body, "track_opens"));
    assert!(!has_key(&sent.body, "track_clicks"));
}

#[test]
fn testSendWithCustomEnvelope() {
    let sent = exchange(
        |client| transport(Some(client)),
        text(base()),
        Some(&envelope("sender@example.com", &["envelope@example.com"])),
        OK,
    );

    assert!(sent.sent.is_ok());
    assert_eq!(
        &array(r#"{"address":"sender@example.com"}"#),
        path(&sent.body, "from")
    );
    assert_eq!(
        &array(r#"[{"email_address":{"address":"envelope@example.com"}}]"#),
        path(&sent.body, "to")
    );
}

#[test]
fn testSendWithSeveralRecipients() {
    let mut email = text(base());
    email
        .to(["one@example.com", "two@example.com"])
        .expect("to")
        .cc(["cc1@example.com", "cc2@example.com"])
        .expect("cc");

    let sent = send(email);

    assert_eq!(
        &array(
            r#"[{"email_address":{"address":"one@example.com"}},{"email_address":{"address":"two@example.com"}}]"#
        ),
        path(&sent.body, "to")
    );
    assert_eq!(
        &array(
            r#"[{"email_address":{"address":"cc1@example.com"}},{"email_address":{"address":"cc2@example.com"}}]"#
        ),
        path(&sent.body, "cc")
    );
    assert!(!has_key(&sent.body, "bcc"));
}

#[test]
fn testSendKeepsDisplayNamesAsGiven() {
    let mut email = text(base());
    email
        .from([address("foo@example.com", "Müller, Hans \"Hansi\"")])
        .expect("from")
        .to([address("bar@example.com", "Zoë Öztürk")])
        .expect("to");

    let sent = send(email);

    assert_eq!(
        &array(r#"{"address":"foo@example.com","name":"Müller, Hans \"Hansi\""}"#),
        path(&sent.body, "from")
    );
    assert_eq!(
        &array(r#"[{"email_address":{"address":"bar@example.com","name":"Zoë Öztürk"}}]"#),
        path(&sent.body, "to")
    );
}

#[rstest]
#[case::text_only(text(base()), "textbody", "htmlbody")]
#[case::html_only(html("<p>Html</p>"), "htmlbody", "textbody")]
fn testSendCarriesOnlyTheBodiesTheMailHas(
    #[case] email: Email,
    #[case] expected: &str,
    #[case] absent: &str,
) {
    let sent = send(email);

    assert!(has_key(&sent.body, expected));
    assert!(!has_key(&sent.body, absent));
}

/// `(new DataPart('bytes', 'logo.png', 'image/png'))
/// ->setContentId('logo@example.com')`.
fn logo_with_id() -> DataPart {
    let mut part = png("logo.png");
    part.set_content_id("logo@example.com").expect("cid");
    part
}

fn inline(mut part: DataPart) -> DataPart {
    part.as_inline();
    part
}

#[rstest]
#[case::embed_by_name("<img src=\"cid:logo.png\">", inline(png("logo.png")), "logo.png")]
#[case::attach_that_the_html_refers_to("<img src=\"cid:logo.png\">", png("logo.png"), "logo.png")]
#[case::an_explicit_content_id_the_html_refers_to(
    "<img src=\"cid:logo@example.com\">",
    inline(logo_with_id()),
    "logo@example.com"
)]
#[case::an_attached_part_with_a_content_id_the_html_refers_to(
    "<img src=\"cid:logo@example.com\">",
    logo_with_id(),
    "logo@example.com"
)]
#[case::an_explicit_content_id_the_html_refers_to_the_name(
    "<img src=\"cid:logo.png\">",
    inline(logo_with_id()),
    "logo.png"
)]
#[case::a_background_image(
    "<table background=\"cid:bg.png\"></table>",
    inline(png("bg.png")),
    "bg.png"
)]
fn testSendGivesAnInlineImageTheCidTheHtmlRefersTo(
    #[case] body: &str,
    #[case] part: DataPart,
    #[case] cid: &str,
    #[values(false, true)] build_body_first: bool,
) {
    let mut email = html(body);
    email.add_part(part);
    if build_body_first {
        // A listener, such as a DKIM signer, builds the MIME body first, and
        // Symfony then gives the part a content id
        email.get_body().expect("body");
    }

    let sent = send(email);

    assert!(!has_key(&sent.body, "attachments"));
    assert_eq!(vec![cid], column(&sent, "inline_images", "cid"));
    assert!(string_of(path(&sent.body, "htmlbody")).contains(&format!("cid:{cid}\"")));
}

#[test]
fn testSendKeepsAnAttachmentThatTheHtmlDoesNotReferTo() {
    let mut email = html("<p><img src=\"cid:logo.png\"></p>");
    email
        .attach("notes", Some(b"logo"), Some("text/plain"))
        .expect("attach");

    let sent = send(email);

    // "logo" is only the start of the reference "logo.png", not a reference
    // itself
    assert!(!has_key(&sent.body, "inline_images"));
    assert_eq!("logo", string_of(path(&sent.body, "attachments.0.name")));
}

#[test]
fn testSendMatchesTheCidPrefixInAnyCaseButTheNameExactly() {
    let mut email = html("<p><IMG SRC=\"CID:logo.png\"><img src=\"cid:BANNER.png\"></p>");
    email.add_part(png("logo.png")).add_part(png("banner.png"));

    let sent = send(email);

    assert_eq!(vec!["logo.png"], column(&sent, "inline_images", "cid"));
    assert_eq!(vec!["banner.png"], column(&sent, "attachments", "name"));
}

#[rstest]
#[case::text("text", false, "Streamed ÄÖÜ body")]
#[case::html("html", false, "<p>Streamed ÄÖÜ body</p>")]
#[case::text_read_to_its_end_before("text", true, "Streamed ÄÖÜ body")]
#[case::html_read_to_its_end_before("html", true, "<p>Streamed ÄÖÜ body</p>")]
#[case::text_with_the_content_0("text", false, "0")]
#[case::html_with_the_content_0("html", false, "0")]
#[case::text_with_the_content_0_read_to_its_end_before("text", true, "0")]
fn testSendReadsBodiesGivenAsStreams(
    #[case] kind: &str,
    #[case] at_the_end: bool,
    #[case] content: &str,
) {
    let stream = Stream::memory(content);
    if at_the_end {
        stream.read_rest().expect("read");
    }
    let mut email = base();
    if kind == "text" {
        email.text(Some(stream.into()), "utf-8").expect("text");
    } else {
        email.html(Some(stream.into()), "utf-8").expect("html");
    }

    let sent = send(email);

    assert_eq!(content, string_of(path(&sent.body, &format!("{kind}body"))));
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    let sent = send(tracked(Some(false), None));

    assert_eq!(&Value::from(false), path(&sent.body, "track_opens"));
    assert!(!has_key(&sent.body, "track_clicks"));
}

#[test]
fn testPlainTextTrackingHeaderIsResolved() {
    // The "headers" option of the mailer configuration produces a plain text
    // header
    let mut email = text(base());
    email
        .get_headers_mut()
        .add_text_header(TrackingHeader::NAME, "opens=false; clicks=true")
        .expect("header");

    let sent = send(email);

    assert_eq!(&Value::from(false), path(&sent.body, "track_opens"));
    assert_eq!(&Value::from(true), path(&sent.body, "track_clicks"));
    assert!(!has_key(&sent.body, "mime_headers"));
}

#[test]
fn testSendKeepsTheMessageIdWhenTheResponseHasNoRequestId() {
    let sent = exchange(
        |client| transport(Some(client)),
        text(base()),
        None,
        (r#"{"data":[],"message":"OK"}"#, 201),
    );

    assert_ne!("", sent.message_id());
}

#[test]
fn testSendThrowsWhenTheServerCannotBeReached() {
    let client = std::sync::Arc::new(MockHttpClient::new(
        ResponseFactory::callback(|_, _, _| {
            let mut info = PhpArray::new();
            info.insert("error", Value::from("connection refused"));
            Ok(Returned::from(MockResponse::new("", info)))
        }),
        None,
    ));

    let error = transport(Some(client))
        .send(&SharedMessage::new(text(base())), None)
        .expect_err("an HttpTransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!(
        "Could not reach the remote Zoho CPaaS server.",
        error.message()
    );
}

#[rstest]
#[case::documented_shape(
    r#"{"data":{"error_code":"TM_3004","message":"Invalid request"},"message":"error"}"#,
    400,
    "Unable to send an email: Invalid request [TM_3004] (code 400)."
)]
#[case::error_object_with_details(
    r#"{"error":{"code":"TM_5001","details":[{"code":"LE_102","message":"Credit exhausted","target":"credits"}],"message":"Resource Limit Exhausted.","request_id":"req-1234"}}"#,
    429,
    "Unable to send an email: Resource Limit Exhausted. [TM_5001; LE_102 Credit exhausted] (code 429)."
)]
#[case::documented_shape_without_a_code(
    r#"{"data":{"message":"Something went wrong"},"message":"error"}"#,
    400,
    "Unable to send an email: Something went wrong (code 400)."
)]
#[case::unknown_json(
    r#"{"unexpected":true}"#,
    500,
    "Unable to send an email: {\"unexpected\":true} (code 500)."
)]
#[case::not_json("Bad Gateway", 502, "Unable to send an email: Bad Gateway (code 502).")]
fn testSendThrowsForErrorResponse(
    #[case] body: &str,
    #[case] http_code: i64,
    #[case] message: &str,
) {
    let sent = exchange(
        |client| transport(Some(client)),
        text(base()),
        None,
        (body, http_code),
    );

    let error = sent.sent.expect_err("an HttpTransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!(message, error.message());
}
