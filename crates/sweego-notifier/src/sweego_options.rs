//! Port of Symfony\Component\Notifier\Bridge\Sweego\SweegoOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sweego-notifier SweegoOptions.php

symfony_notifier::array_options! {
    /// `class SweegoOptions implements MessageOptionsInterface`.
    pub struct SweegoOptions = "Symfony\\Component\\Notifier\\Bridge\\Sweego\\SweegoOptions";
    recipient_id: |_options| None;
    /// `bat($bat)`.
    bat("bat": bool);
    /// `campaignId($campaignId)`.
    campaign_id("campaign_id": &str);
    /// `shortenUrls($shortenUrls)`.
    shorten_urls("shorten_urls": bool);
    /// `shortenWithProtocol($shortenWithProtocol)`.
    shorten_with_protocol("shorten_with_protocol": bool);
    /// `region($region)`.
    region("region": &str);
}

impl SweegoOptions {
    /// `REGION`.
    pub const REGION: &'static str = "region";
    /// `BAT`.
    pub const BAT: &'static str = "bat";
    /// `CAMPAIGN_TYPE`.
    pub const CAMPAIGN_TYPE: &'static str = "campaign_type";
    /// `CAMPAIGN_ID`.
    pub const CAMPAIGN_ID: &'static str = "campaign_id";
    /// `SHORTEN_URLS`.
    pub const SHORTEN_URLS: &'static str = "shorten_urls";
    /// `SHORTEN_WITH_PROTOCOL`.
    pub const SHORTEN_WITH_PROTOCOL: &'static str = "shorten_with_protocol";
}
