//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Tests\Transport\MandrillSmtpTransportTest.php.
//!
//! Upstream: symfony/mailchimp-mailer Tests/Transport/MandrillSmtpTransportTest.php

use symfony_mailchimp_mailer::transport::add_mandrill_headers;

use super::{assert_mandrill_headers, tagged_email};

#[test]
fn testTagAndMetadataHeaders() {
    let mut email = tagged_email();

    // addMandrillHeaders() of a MandrillSmtpTransport('user', 'password')
    add_mandrill_headers(email.get_headers_mut()).expect("headers");

    assert_mandrill_headers(&email);
}
