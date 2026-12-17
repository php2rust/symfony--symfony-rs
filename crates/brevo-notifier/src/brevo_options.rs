//! Port of Symfony\Component\Notifier\Bridge\Brevo\BrevoOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/brevo-notifier BrevoOptions.php

symfony_notifier::array_options! {
    /// `final class BrevoOptions implements MessageOptionsInterface`.
    pub struct BrevoOptions = "Symfony\\Component\\Notifier\\Bridge\\Brevo\\BrevoOptions";
    recipient_id: |_options| None;
    /// `webUrl($url)`.
    web_url("webUrl": &str);
    /// `type($type)` (upstream's default argument is `'transactional'`).
    r#type("type": &str);
    /// `tag($tag)`.
    tag("tag": &str);
}
