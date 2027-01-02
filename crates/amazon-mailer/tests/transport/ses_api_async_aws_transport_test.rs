//! Port of Symfony\Component\Mailer\Bridge\Amazon\Tests\Transport\SesApiAsyncAwsTransportTest.php.
//!
//! Upstream: symfony/amazon-mailer Tests/Transport/SesApiAsyncAwsTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use php2rs_rustfony_amazon_mailer::transport::SesApiAsyncAwsTransport;
use rstest::rstest;
use symfony_http_client::MockResponse;
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::exception::Class;
use symfony_mailer::header::MetadataHeader;
use symfony_mailer::test::api::{
    array, assert_json, at, callback_client, envelope, exchange, get, has_key, json_body, mail,
    path, string_of, strings_of, zero_bodies,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::{
    Envelope, EnvelopeRef, RemoteTemplateEmail, RemoteTemplateEmailExt as _, SharedMessage,
};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::raw_message::RawMessage;
use symfony_mime::stream::Stream;
use symfony_mime::{Address, Email};

use crate::support::{
    address, base64_decoded, hello_email, message_id_response, mocked_ses_client, options,
    ses_client, teapot_response,
};

const KEYS: [(&str, &str); 2] = [
    ("accessKeyId", "ACCESS_KEY"),
    ("accessKeySecret", "SECRET_KEY"),
];

/// `new SesApiAsyncAwsTransport(new SesClient(Configuration::create(
/// ['sharedConfigFile' => false, 'accessKeyId' => 'ACCESS_KEY',
/// 'accessKeySecret' => 'SECRET_KEY'] + $extra)))`.
fn keyed(extra: &[(&str, &str)]) -> SesApiAsyncAwsTransport {
    let mut strings = KEYS.to_vec();
    strings.extend_from_slice(extra);
    SesApiAsyncAwsTransport::new(ses_client(&options(&strings)), None, None)
}

/// `[['Name' => 'tagName1', 'Value' => 'tag Value1'], ['Name' =>
/// 'tagName2', 'Value' => 'tag Value2']]`.
pub fn email_tags() -> Value {
    let tag = |name: &str, value: &str| {
        let mut tag = PhpArray::new();
        tag.insert("Name", Value::from(name));
        tag.insert("Value", Value::from(value));
        Value::Array(tag)
    };
    Value::Array(PhpArray::list([
        tag("tagName1", "tag Value1"),
        tag("tagName2", "tag Value2"),
    ]))
}

/// `['ContactListName' => 'TestContactList', 'TopicName' =>
/// 'TestNewsletter']`.
pub fn list_management_options() -> Value {
    let mut options = PhpArray::new();
    options.insert("ContactListName", Value::from("TestContactList"));
    options.insert("TopicName", Value::from("TestNewsletter"));
    Value::Array(options)
}

/// `new SesApiAsyncAwsTransport(new SesClient(Configuration::create(
/// ['sharedConfigFile' => false]), new NullProvider(), $client))`.
fn mocked(
    callback: impl Fn(&str, &str, &PhpArray) -> symfony_http_client::mock_http_client::Returned
    + Send
    + Sync
    + 'static,
) -> SesApiAsyncAwsTransport {
    SesApiAsyncAwsTransport::new(
        mocked_ses_client(&options(&[]), callback_client(callback)),
        None,
        None,
    )
}

#[rstest]
#[case::default_region(keyed(&[]), "ses+api://ACCESS_KEY@us-east-1")]
#[case::region(keyed(&[("region", "us-west-1")]), "ses+api://ACCESS_KEY@us-west-1")]
#[case::endpoint(keyed(&[("endpoint", "https://example.com")]), "ses+api://ACCESS_KEY@example.com")]
#[case::endpoint_port(keyed(&[("endpoint", "https://example.com:99")]), "ses+api://ACCESS_KEY@example.com:99")]
#[case::session_token(keyed(&[("sessionToken", "SESSION_TOKEN")]), "ses+api://ACCESS_KEY@us-east-1")]
#[case::region_session_token(
    keyed(&[("region", "us-west-1"), ("sessionToken", "SESSION_TOKEN")]),
    "ses+api://ACCESS_KEY@us-west-1"
)]
#[case::endpoint_session_token(
    keyed(&[("endpoint", "https://example.com"), ("sessionToken", "SESSION_TOKEN")]),
    "ses+api://ACCESS_KEY@example.com"
)]
#[case::endpoint_port_session_token(
    keyed(&[("endpoint", "https://example.com:99"), ("sessionToken", "SESSION_TOKEN")]),
    "ses+api://ACCESS_KEY@example.com:99"
)]
fn testToString(#[case] transport: SesApiAsyncAwsTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let transport = mocked(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://email.us-east-1.amazonaws.com/v2/email/outbound-emails",
            url
        );

        let content = json_body(options);
        let simple = get(at(&content, "Content"), "Simple");
        let destination = at(&content, "Destination");

        assert_eq!("Hello!", string_of(get(get(simple, "Subject"), "Data")));
        assert_eq!(
            "\"Saif Eddin\" <saif.gmati@symfony.com>",
            string_of(get(get(destination, "ToAddresses"), 0))
        );
        assert_eq!(
            "=?UTF-8?B?SsOpcsOpbXk=?= <jeremy@derusse.com>",
            string_of(get(get(destination, "CcAddresses"), 0))
        );
        assert_eq!(
            "=?UTF-8?B?RmFiacOpbg==?= <fabpot@symfony.com>",
            string_of(at(&content, "FromEmailAddress"))
        );
        assert_eq!(
            "Hello There!",
            string_of(get(get(get(simple, "Body"), "Text"), "Data"))
        );
        assert_eq!(
            "<b>Hello There!</b>",
            string_of(get(get(get(simple, "Body"), "Html"), "Data"))
        );
        assert_eq!(
            vec!["replyto-1@example.com", "replyto-2@example.com"],
            strings_of(at(&content, "ReplyToAddresses"))
        );
        assert_eq!(
            "aws-configuration-set-name",
            string_of(at(&content, "ConfigurationSetName"))
        );
        assert_eq!(
            "aws-source-arn",
            string_of(at(&content, "FromEmailAddressIdentityArn"))
        );
        assert_eq!(
            "bounces@example.com",
            string_of(at(&content, "FeedbackForwardingEmailAddress"))
        );
        assert_eq!(email_tags(), *at(&content, "EmailTags"));
        assert_eq!(
            list_management_options(),
            *at(&content, "ListManagementOptions")
        );
        let mut header = PhpArray::new();
        header.insert("Name", Value::from("X-Custom-Header"));
        header.insert("Value", Value::from("foobar"));
        assert_eq!(
            Value::Array(PhpArray::list([Value::Array(header)])),
            *get(simple, "Headers")
        );

        message_id_response()
    });

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").unwrap();
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .unwrap();
    mail.cc([address("jeremy@derusse.com", "Jérémy")]).unwrap();
    mail.from([address("fabpot@symfony.com", "Fabién")])
        .unwrap();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .unwrap();
    mail.html(Some(Body::from("<b>Hello There!</b>")), "utf-8")
        .unwrap();
    mail.reply_to([
        Address::create("replyto-1@example.com").unwrap(),
        Address::create("replyto-2@example.com").unwrap(),
    ])
    .unwrap();
    mail.return_path(Address::create("bounces@example.com").unwrap())
        .unwrap();

    mail.get_headers_mut()
        .add_text_header("X-SES-CONFIGURATION-SET", "aws-configuration-set-name")
        .unwrap()
        .add_text_header("X-SES-SOURCE-ARN", "aws-source-arn")
        .unwrap()
        .add_text_header(
            "X-SES-LIST-MANAGEMENT-OPTIONS",
            "contactListName=TestContactList;topicName=TestNewsletter",
        )
        .unwrap()
        .add_text_header("X-Custom-Header", "foobar")
        .unwrap()
        .add(MetadataHeader::create("tagName1", "tag Value1").unwrap())
        .unwrap()
        .add(MetadataHeader::create("tagName2", "tag Value2").unwrap())
        .unwrap();

    let message = transport
        .send(&SharedMessage::new(mail), None)
        .unwrap()
        .unwrap();

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testSendWithNonAsciiCustomHeaders() {
    let transport = mocked(|_, _, options| {
        let content = json_body(options);

        let mut headers = std::collections::HashMap::new();
        if let Value::Array(list) = get(get(at(&content, "Content"), "Simple"), "Headers") {
            for header in list.values() {
                headers.insert(
                    string_of(get(header, "Name")),
                    string_of(get(header, "Value")),
                );
            }
        }

        // ASCII header should be sent as-is
        assert_eq!("foobar", headers["X-Ascii-Header"]);

        // Non-ASCII header should be base64-encoded per RFC 2047
        assert_eq!(
            format!("=?UTF-8?B?{}?=", base64::encode("éééééééé".as_bytes())),
            headers["X-NonAscii-Header"]
        );

        // Ensure the encoded value only contains printable ASCII characters (char codes 32-126)
        assert!(
            headers["X-NonAscii-Header"]
                .bytes()
                .all(|b| (0x20..=0x7e).contains(&b))
        );

        message_id_response()
    });

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").unwrap();
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .unwrap();
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .unwrap();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .unwrap();

    mail.get_headers_mut()
        .add_text_header("X-Ascii-Header", "foobar")
        .unwrap()
        .add_text_header("X-NonAscii-Header", "éééééééé")
        .unwrap();

    transport.send(&SharedMessage::new(mail), None).unwrap();
}

#[test]
fn testSendWithAttachment() {
    let transport = mocked(|_, _, options| {
        let content = json_body(options);
        let raw = base64_decoded(get(get(at(&content, "Content"), "Raw"), "Data"));

        assert!(raw.contains("Content-Disposition: attachment; name=foo.txt"));
        assert!(!raw.contains("X-Metadata-tagName1"));
        assert!(!raw.contains("X-Metadata-tagName2"));
        assert_eq!(email_tags(), *at(&content, "EmailTags"));

        message_id_response()
    });

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").unwrap();
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .unwrap();
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .unwrap();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .unwrap();
    mail.add_part(DataPart::new("some attachment", Some(b"foo.txt"), None, None).unwrap());

    mail.get_headers_mut()
        .add(MetadataHeader::create("tagName1", "tag Value1").unwrap())
        .unwrap()
        .add(MetadataHeader::create("tagName2", "tag Value2").unwrap())
        .unwrap();

    let message = transport
        .send(&SharedMessage::new(mail), None)
        .unwrap()
        .unwrap();

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testSendWithEnvelopeKeepsCcAndBccOutOfToAddresses() {
    let transport = mocked(|_, _, options| {
        let content = json_body(options);
        let destination = at(&content, "Destination");

        assert_eq!(
            vec!["bob@example.com", "alice@example.com"],
            strings_of(get(destination, "ToAddresses"))
        );
        assert_eq!(
            vec!["carol@example.com"],
            strings_of(get(destination, "CcAddresses"))
        );
        assert_eq!(
            vec!["dave@example.com", "bob@example.com"],
            strings_of(get(destination, "BccAddresses"))
        );

        message_id_response()
    });

    let bare = |a: &str| Address::create(a).unwrap();
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").unwrap();
    mail.to([bare("alice@example.com"), bare("bob@example.com")])
        .unwrap();
    mail.cc([bare("carol@example.com")]).unwrap();
    mail.bcc([bare("dave@example.com"), bare("bob@example.com")])
        .unwrap();
    mail.from([bare("newsletter@example.com")]).unwrap();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .unwrap();

    let envelope = EnvelopeRef::new(
        Envelope::new(
            bare("bounces@example.com"),
            vec![
                bare("dave@example.com"),
                bare("carol@example.com"),
                bare("bob@example.com"),
                bare("alice@example.com"),
            ],
        )
        .unwrap(),
    );
    let message = transport
        .send(&SharedMessage::new(mail), Some(&envelope))
        .unwrap()
        .unwrap();

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testSendThrowsForErrorResponse() {
    let transport = SesApiAsyncAwsTransport::new(
        mocked_ses_client(&[], callback_client(|_, _, _| teapot_response())),
        None,
        None,
    );

    let error = transport
        .send(&SharedMessage::new(hello_email()), None)
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!(
        "Unable to send an email: i'm a teapot (code 418).",
        error.message()
    );
}

#[test]
fn testSendRawMessage() {
    let transport = mocked(|_, _, options| {
        let content = json_body(options);

        assert_eq!(
            "Subject: Hello!\r\n\r\nHello There!",
            base64_decoded(get(get(at(&content, "Content"), "Raw"), "Data"))
        );
        assert_eq!(
            vec!["saif.gmati@symfony.com"],
            strings_of(get(at(&content, "Destination"), "ToAddresses"))
        );

        message_id_response()
    });

    let envelope = EnvelopeRef::new(
        Envelope::new(
            Address::create("fabpot@symfony.com").unwrap(),
            vec![Address::create("saif.gmati@symfony.com").unwrap()],
        )
        .unwrap(),
    );
    let message = transport
        .send(
            &SharedMessage::new(RawMessage::new("Subject: Hello!\r\n\r\nHello There!")),
            Some(&envelope),
        )
        .unwrap()
        .unwrap();

    assert_eq!("foobar", message.get_message_id());
}

/// Sends an email with `header_tenant` as its `X-SES-TENANT` header over a
/// transport with `tenant`; `check` gets the request's content.
fn send_with_tenant(
    tenant: Option<&str>,
    header_tenant: Option<&str>,
    check: impl Fn(&PhpArray) + Send + Sync + 'static,
) {
    let transport = mocked(move |_, _, options| {
        check(&json_body(options));
        message_id_response()
    });

    let mut mail = hello_email();
    if let Some(tenant) = header_tenant {
        mail.get_headers_mut()
            .add_text_header("X-SES-TENANT", tenant)
            .unwrap();
    }

    transport
        .set_tenant(tenant)
        .send(&SharedMessage::new(mail), None)
        .unwrap();
}

#[test]
fn testSendWithTenant() {
    send_with_tenant(Some("my-tenant"), None, |content| {
        assert_eq!("my-tenant", string_of(at(content, "TenantName")));
    });
}

#[test]
fn testSendWithoutTenant() {
    send_with_tenant(None, None, |content| {
        assert!(!content.contains_key(&"TenantName".into()));
    });
}

#[test]
fn testSendWithTenantHeaderOverridesConfiguredTenant() {
    send_with_tenant(Some("dsn-tenant"), Some("header-tenant"), |content| {
        assert_eq!("header-tenant", string_of(at(content, "TenantName")));
    });
}

#[test]
fn testSendWithTenantHeaderDoesNotLeakAsCustomHeader() {
    send_with_tenant(None, Some("header-tenant"), |content| {
        assert_eq!("header-tenant", string_of(at(content, "TenantName")));
        assert!(!has_key(get(at(content, "Content"), "Simple"), "Headers"));
    });
}

/// `(new RemoteTemplateEmail())->to(...)->from(...)->template('welcome',
/// $variables)`.
fn template_email(variables: PhpArray) -> Email {
    let mut mail = RemoteTemplateEmail::create(None, None);
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .unwrap();
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .unwrap();
    mail.remote_template(Some("welcome"), variables).unwrap();
    mail
}

#[test]
fn testSendRemoteTemplate() {
    let transport = mocked(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://email.us-east-1.amazonaws.com/v2/email/outbound-emails",
            url
        );

        let content = Value::Array(json_body(options));
        let template = path(&content, "Content.Template");
        assert_eq!("welcome", string_of(get(template, "TemplateName")));
        assert_eq!(
            r#"{"firstName":"Fabien"}"#,
            string_of(get(template, "TemplateData"))
        );
        assert_eq!(
            &array(r#"[{"Name": "X-Custom-Header", "Value": "foobar"}]"#),
            get(template, "Headers")
        );
        assert!(!has_key(get(&content, "Content"), "Simple"));

        message_id_response()
    });

    let mut variables = PhpArray::new();
    variables.insert("firstName", Value::from("Fabien"));
    let mut mail = template_email(variables);
    mail.get_headers_mut()
        .add_text_header("X-Custom-Header", "foobar")
        .unwrap();

    let message = transport
        .send(&SharedMessage::new(mail), None)
        .unwrap()
        .expect("a sent message");

    assert_eq!("foobar", message.get_message_id());
}

/// The `InvalidArgumentException` of sending `mail`.
fn invalid_argument(mail: Email) -> String {
    let error = SesApiAsyncAwsTransport::new(ses_client(&options(&[])), None, None)
        .send(&SharedMessage::new(mail), None)
        .unwrap_err();
    assert_eq!(&Class::InvalidArgument, error.class());
    error.message().to_owned()
}

#[test]
fn testRemoteTemplateRejectsSubject() {
    let mut mail = template_email(PhpArray::new());
    mail.subject("Hello!").unwrap();

    assert_eq!(
        "Amazon SES does not support overriding the subject of a template; define the subject in the template itself.",
        invalid_argument(mail)
    );
}

#[test]
fn testRemoteTemplateRejectsAttachments() {
    let mut mail = template_email(PhpArray::new());
    mail.add_part(DataPart::new("some attachment", Some(b"attachment.txt"), None, None).unwrap());

    assert_eq!(
        "The Amazon SES API does not support attachments when using a remote template.",
        invalid_argument(mail)
    );
}

/// `provideCcAndBccSentToApi()`.
#[rstest]
#[case::envelope_redirected_to_another_recipient(
    r#"{"ToAddresses":["dev@example.com"]}"#,
    &["dev@example.com"]
)]
#[case::envelope_with_all_the_recipients(
    r#"{"ToAddresses":["alice@example.com"],"CcAddresses":["carol@example.com","erin@example.com"],"BccAddresses":["dave@example.com"]}"#,
    &["alice@example.com", "carol@example.com", "erin@example.com", "dave@example.com"]
)]
#[case::envelope_with_some_of_the_recipients(
    r#"{"ToAddresses":["alice@example.com"],"CcAddresses":["erin@example.com"]}"#,
    &["alice@example.com", "erin@example.com"]
)]
fn testCcAndBccNotInTheEnvelopeAreNotSent(
    #[case] expected_destination: &str,
    #[case] envelope_recipients: &[&str],
) {
    let mut email = mail("newsletter@example.com", &["alice@example.com"]);
    email
        .subject("Hello!")
        .expect("subject")
        .cc(["carol@example.com", "erin@example.com"])
        .expect("cc")
        .bcc(["dave@example.com"])
        .expect("bcc")
        .text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");

    let body = exchange(
        |client| SesApiAsyncAwsTransport::new(mocked_ses_client(&options(&[]), client), None, None),
        email,
        Some(&envelope("bounces@example.com", envelope_recipients)),
        (r#"{"MessageId": "foobar"}"#, 200),
    )
    .body;

    assert_json(expected_destination, path(&body, "Destination"));
}

#[test]
fn testSendWithBodiesFromResources() {
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&bodies);
    let transport = mocked(move |_, _, options| {
        seen.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(path(&Value::Array(json_body(options)), "Content.Simple.Body").clone());
        Returned::from(MockResponse::new(
            r#"{"MessageId": "foobar"}"#,
            PhpArray::new(),
        ))
    });
    let mut email = mail("fabpot@symfony.com", &["saif.gmati@symfony.com"]);
    email
        .subject("Hello!")
        .expect("subject")
        .text(Some(Body::from(Stream::memory("Hello There!"))), "utf-8")
        .expect("text")
        .html(
            Some(Body::from(Stream::memory("<b>Hello There!</b>"))),
            "iso-8859-1",
        )
        .expect("html");
    let email = SharedMessage::new(email);

    transport.send(&email, None).expect("sent");
    transport.send(&email, None).expect("sent");

    let bodies = bodies
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_json(
        r#"[{"Text":{"Data":"Hello There!","Charset":"utf-8"},"Html":{"Data":"<b>Hello There!</b>","Charset":"iso-8859-1"}},{"Text":{"Data":"Hello There!","Charset":"utf-8"},"Html":{"Data":"<b>Hello There!</b>","Charset":"iso-8859-1"}}]"#,
        &Value::Array(PhpArray::list(bodies)),
    );
}

#[test]
fn testBodiesEqualToZero() {
    let mut email = zero_bodies();
    email.subject("Hello!").expect("subject");

    let body = exchange(
        |client| SesApiAsyncAwsTransport::new(mocked_ses_client(&options(&[]), client), None, None),
        email,
        None,
        (r#"{"MessageId": "foobar"}"#, 200),
    )
    .body;

    assert_eq!("0", string_of(path(&body, "Content.Simple.Body.Text.Data")));
    assert_eq!("0", string_of(path(&body, "Content.Simple.Body.Html.Data")));
}
