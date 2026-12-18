//! Port of Symfony\Component\Notifier\Bridge\Smsmode\SmsmodeOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsmode-notifier SmsmodeOptions.php

symfony_notifier::array_options! {
    /// `final class SmsmodeOptions implements MessageOptionsInterface`.
    pub struct SmsmodeOptions = "Symfony\\Component\\Notifier\\Bridge\\Smsmode\\SmsmodeOptions";
    recipient_id: |_options| None;
    /// `refClient($refClient)`.
    ref_client("refClient": &str);
    /// `sentDate($sentDate)`.
    sent_date("sentDate": &str);
}
