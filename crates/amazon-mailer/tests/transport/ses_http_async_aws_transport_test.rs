//! Port of Symfony\Component\Mailer\Bridge\Amazon\Tests\Transport\SesHttpAsyncAwsTransportTest.php.
//!
//! Upstream: symfony/amazon-mailer Tests/Transport/SesHttpAsyncAwsTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_amazon_mailer::transport::SesHttpAsyncAwsTransport;
use rstest::rstest;
use symfony_mailer::SharedMessage;
use symfony_mailer::header::MetadataHeader;
use symfony_mailer::test::api::{at, callback_client, get, json_body, string_of};
use symfony_mailer::transport::TransportInterface;
use symfony_mime::Email;
use symfony_mime::part::Body;

use crate::support::{
    address, base64_decoded, hello_email, message_id_response, mock_response, mocked_ses_client,
    options, ses_client, teapot_response,
};

const KEYS: [(&str, &str); 2] = [
    ("accessKeyId", "ACCESS_KEY"),
    ("accessKeySecret", "SECRET_KEY"),
];

/// `new SesHttpAsyncAwsTransport(new SesClient(Configuration::create(
/// ['sharedConfigFile' => false, 'accessKeyId' => 'ACCESS_KEY',
/// 'accessKeySecret' => 'SECRET_KEY'] + $extra)))`.
fn keyed(extra: &[(&str, &str)]) -> SesHttpAsyncAwsTransport {
    let mut strings = KEYS.to_vec();
    strings.extend_from_slice(extra);
    SesHttpAsyncAwsTransport::new(ses_client(&options(&strings)), None, None)
}

#[rstest]
#[case::default_region(keyed(&[]), "ses+https://ACCESS_KEY@us-east-1")]
#[case::region(keyed(&[("region", "us-west-1")]), "ses+https://ACCESS_KEY@us-west-1")]
#[case::endpoint(keyed(&[("endpoint", "https://example.com")]), "ses+https://ACCESS_KEY@example.com")]
#[case::endpoint_port(keyed(&[("endpoint", "https://example.com:99")]), "ses+https://ACCESS_KEY@example.com:99")]
#[case::session_token(keyed(&[("sessionToken", "SESSION_TOKEN")]), "ses+https://ACCESS_KEY@us-east-1")]
#[case::region_session_token(
    keyed(&[("region", "us-west-1"), ("sessionToken", "SESSION_TOKEN")]),
    "ses+https://ACCESS_KEY@us-west-1"
)]
#[case::endpoint_session_token(
    keyed(&[("endpoint", "https://example.com"), ("sessionToken", "SESSION_TOKEN")]),
    "ses+https://ACCESS_KEY@example.com"
)]
#[case::endpoint_port_session_token(
    keyed(&[("endpoint", "https://example.com:99"), ("sessionToken", "SESSION_TOKEN")]),
    "ses+https://ACCESS_KEY@example.com:99"
)]
fn testToString(#[case] transport: SesHttpAsyncAwsTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://email.us-east-1.amazonaws.com/v2/email/outbound-emails",
            url
        );

        let body = json_body(options);
        let content = base64_decoded(get(get(at(&body, "Content"), "Raw"), "Data"));

        assert!(content.contains("Hello!"));
        assert!(content.contains("Saif Eddin <saif.gmati@symfony.com>"));
        assert!(content.contains("Fabien <fabpot@symfony.com>"));
        assert!(content.contains("Hello There!"));
        assert!(!content.contains("X-Metadata-tagName1"));
        assert!(!content.contains("X-Metadata-tagName2"));
        assert_eq!(
            "aws-configuration-set-name",
            string_of(at(&body, "ConfigurationSetName"))
        );
        assert_eq!(
            "aws-source-arn",
            string_of(at(&body, "FromEmailAddressIdentityArn"))
        );
        assert_eq!(
            crate::transport::ses_api_async_aws_transport_test::email_tags(),
            *at(&body, "EmailTags")
        );
        assert_eq!(
            crate::transport::ses_api_async_aws_transport_test::list_management_options(),
            *at(&body, "ListManagementOptions")
        );

        message_id_response()
    });

    let transport =
        SesHttpAsyncAwsTransport::new(mocked_ses_client(&options(&[]), client), None, None);

    let mut mail = Email::new(None, None);
    mail.subject("Hello!").unwrap();
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .unwrap();
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .unwrap();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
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
fn testSendThrowsForErrorResponse() {
    let client = callback_client(|_, _, _| teapot_response());

    let transport = SesHttpAsyncAwsTransport::new(mocked_ses_client(&[], client), None, None);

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
fn testSendThrowsTransportExceptionOnNetworkFailure() {
    let client = callback_client(|_, _, _| {
        mock_response("", &[("error", Value::from("Connection timed out"))])
    });

    let transport = SesHttpAsyncAwsTransport::new(mocked_ses_client(&[], client), None, None);

    let error = transport
        .send(&SharedMessage::new(hello_email()), None)
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!("Could not reach the remote Amazon server.", error.message());
}

/// Sends an email with `header_tenant` as its `X-SES-TENANT` header over a
/// transport with `tenant`; `check` gets the request's content.
fn send_with_tenant(
    tenant: Option<&str>,
    header_tenant: Option<&str>,
    check: impl Fn(&PhpArray) + Send + Sync + 'static,
) {
    let client = callback_client(move |_, _, options| {
        check(&json_body(options));
        message_id_response()
    });
    let transport =
        SesHttpAsyncAwsTransport::new(mocked_ses_client(&options(&[]), client), None, None);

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
