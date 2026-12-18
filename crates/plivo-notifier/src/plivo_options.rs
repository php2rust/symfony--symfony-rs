//! Port of Symfony\Component\Notifier\Bridge\Plivo\PlivoOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/plivo-notifier PlivoOptions.php

symfony_notifier::array_options! {
    /// `final class PlivoOptions implements MessageOptionsInterface`.
    pub struct PlivoOptions = "Symfony\\Component\\Notifier\\Bridge\\Plivo\\PlivoOptions";
    recipient_id: |_options| None;
    /// `log($log)`.
    log("log": bool);
    /// `mediaUrls($mediaUrls)`.
    media_urls("media_urls": &str);
    /// `method($method)`.
    method("method": &str);
    /// `powerpackUuid($powerpackUuid)`.
    powerpack_uuid("powerpack_uuid": &str);
    /// `trackable($trackable)`.
    trackable("trackable": bool);
    /// `type($type)`.
    r#type("type": &str);
    /// `url($url)`.
    url("url": &str);
}
