//! Port of Symfony\Component\Mailer\Bridge\Amazon\Tests\Transport\SesSmtpTransportTest.php.
//!
//! Upstream: symfony/amazon-mailer Tests/Transport/SesSmtpTransportTest.php

use php2rs_rustfony_amazon_mailer::transport::SesSmtpTransport;
use symfony_mailer::header::MetadataHeader;
use symfony_mime::Email;

#[test]
fn testTagAndMetadataAndMessageStreamHeaders() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(MetadataHeader::create("tagName1", "tag Value1").unwrap())
        .unwrap()
        .add(MetadataHeader::create("tagName2", "tag Value2").unwrap())
        .unwrap();

    // new SesSmtpTransport('user', 'pass'), through ReflectionMethod
    SesSmtpTransport::with_credentials("user", "pass")
        .add_ses_headers(email.get_headers_mut())
        .unwrap();

    let headers = email.get_headers();
    assert_eq!(1, headers.to_array().unwrap().len());
    assert!(headers.has("X-SES-MESSAGE-TAGS"));
    assert_eq!(
        "X-SES-MESSAGE-TAGS: tagName1=tag Value1, tagName2=tag Value2",
        String::from_utf8(
            headers
                .get("X-SES-MESSAGE-TAGS")
                .unwrap()
                .to_string()
                .unwrap()
        )
        .unwrap()
    );
}

fn transport(port: i64) -> SesSmtpTransport {
    SesSmtpTransport::new(
        "user",
        "pass",
        Some("eu-west-1"),
        None,
        None,
        "default",
        port,
    )
}

#[test]
fn testImplicitTlsPortDoesNotRequireStartTls() {
    assert!(!transport(465).is_tls_required());

    assert!(!transport(2465).is_tls_required());
}

#[test]
fn testStartTlsPortRequiresTls() {
    assert!(transport(587).is_tls_required());

    assert!(transport(2587).is_tls_required());
}

/// The headers of an email with `header_tenant` as its `X-SES-TENANT`
/// header, after `addSesHeaders()` of a transport with `tenant`.
fn tenant_headers(tenant: Option<&str>, header_tenant: Option<&str>) -> Vec<String> {
    let mut email = Email::new(None, None);
    if let Some(header_tenant) = header_tenant {
        email
            .get_headers_mut()
            .add_text_header("X-SES-TENANT", header_tenant)
            .unwrap();
    }

    SesSmtpTransport::with_credentials("user", "pass")
        .set_tenant(tenant)
        .add_ses_headers(email.get_headers_mut())
        .unwrap();

    email
        .get_headers()
        .all()
        .map(|(_, header)| String::from_utf8(header.to_string().unwrap()).unwrap())
        .collect()
}

#[test]
fn testTenantHeader() {
    assert_eq!(
        vec!["X-SES-TENANT: my-tenant"],
        tenant_headers(Some("my-tenant"), None)
    );
}

#[test]
fn testNoTenantHeaderWhenNotConfigured() {
    assert_eq!(Vec::<String>::new(), tenant_headers(None, None));
}

#[test]
fn testExistingTenantHeaderIsNotDuplicated() {
    assert_eq!(
        vec!["X-SES-TENANT: header-tenant"],
        tenant_headers(Some("dsn-tenant"), Some("header-tenant"))
    );
}
