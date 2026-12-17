//! Port of Symfony\Component\Notifier\Bridge\Primotexto\PrimotextoOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/primotexto-notifier PrimotextoOptions.php

symfony_notifier::array_options! {
    /// `final class PrimotextoOptions implements MessageOptionsInterface`.
    pub struct PrimotextoOptions = "Symfony\\Component\\Notifier\\Bridge\\Primotexto\\PrimotextoOptions";
    recipient_id: |_options| None;
    /// `campaignName($campaignName)`.
    campaign_name("campaignName": &str);
    /// `category($category)`.
    category("category": &str);
    /// `campaignDate($timestamp)`.
    campaign_date("date": i64);
}
