//! Upstream: symfony/mailer Tests/Exception/UnsupportedSchemeExceptionTest.php
//!
//! No bridge is ported, so the bridge classes never exist (upstream mocks
//! `class_exists()` to say so).

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_mailer::Error;
use php2rs_rustfony_mailer::transport::Dsn;
use rstest::rstest;

fn dsn(scheme: &str) -> Dsn {
    Dsn::new(scheme, "localhost", None, None, None, PhpArray::new())
}

#[rstest]
#[case::ahasend("ahasend", "symfony/aha-send-mailer")]
#[case::azure("azure", "symfony/azure-mailer")]
#[case::brevo("brevo", "symfony/brevo-mailer")]
#[case::gmail("gmail", "symfony/google-mailer")]
#[case::infobip("infobip", "symfony/infobip-mailer")]
#[case::mailersend("mailersend", "symfony/mailer-send-mailer")]
#[case::mailgun("mailgun", "symfony/mailgun-mailer")]
#[case::mailjet("mailjet", "symfony/mailjet-mailer")]
#[case::mailomat("mailomat", "symfony/mailomat-mailer")]
#[case::mailpace("mailpace", "symfony/mail-pace-mailer")]
#[case::mandrill("mandrill", "symfony/mailchimp-mailer")]
#[case::postal("postal", "symfony/postal-mailer")]
#[case::postmark("postmark", "symfony/postmark-mailer")]
#[case::mailtrap("mailtrap", "symfony/mailtrap-mailer")]
#[case::resend("resend", "symfony/resend-mailer")]
#[case::scaleway("scaleway", "symfony/scaleway-mailer")]
#[case::sendgrid("sendgrid", "symfony/sendgrid-mailer")]
#[case::ses("ses", "symfony/amazon-mailer")]
#[case::sweego("sweego", "symfony/sweego-mailer")]
#[case::cloudflare("cloudflare", "symfony/cloudflare-mailer")]
#[case::mailkite("mailkite", "symfony/mail-kite-mailer")]
#[case::pufferpost("pufferpost", "symfony/puffer-post-mailer")]
#[case::turbosmtp("turbosmtp", "symfony/turbo-smtp-mailer")]
#[case::zohocpaas("zohocpaas", "symfony/zoho-cpaas-mailer")]
fn testMessageWhereSchemeIsPartOfSchemeToPackageMap(#[case] scheme: &str, #[case] package: &str) {
    assert_eq!(
        format!(
            "Unable to send emails via \"{scheme}\" as the bridge is not installed. Try running \"composer require {package}\"."
        ),
        Error::unsupported_scheme(&dsn(scheme), None, &[]).message()
    );
}

#[rstest]
#[case::no_name("The \"somethingElse\" scheme is not supported.", None, &[])]
#[case::no_supported("The \"somethingElse\" scheme is not supported.", Some("foo"), &[])]
#[case::supported(
    "The \"somethingElse\" scheme is not supported; supported schemes for mailer \"one\" are: \"one\", \"two\".",
    Some("one"),
    &["one", "two"]
)]
fn testMessageWhereSchemeIsNotPartOfSchemeToPackageMap(
    #[case] expected: &str,
    #[case] name: Option<&str>,
    #[case] supported: &[&str],
) {
    assert_eq!(
        expected,
        Error::unsupported_scheme(&dsn("somethingElse"), name, supported).message()
    );
}
