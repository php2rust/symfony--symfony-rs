//! Tests of the `MailerSend` transports.
//!
//! Upstream: none

mod mailer_send_api_transport_test;
mod mailer_send_smtp_transport_test;
mod mailer_send_transport_factory_test;

use symfony_mailer::header::TagHeader;
use symfony_mime::Email;

const TOO_MANY_TAGS: &str = "Too many \"Symfony\\Component\\Mailer\\Header\\TagHeader\" instances present in the email headers. MailerSend does not accept more than 5 tags on an email.";

/// An email with only these tags.
fn tagged_email(tags: &[&str]) -> Email {
    let mut email = Email::new(None, None);
    for tag in tags {
        email
            .get_headers_mut()
            .add(TagHeader::create(*tag).expect("tag"))
            .expect("header");
    }
    email
}
