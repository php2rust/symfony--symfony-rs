//! Port of Symfony\Component\Notifier\Bridge\AllMySms\AllMySmsOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/all-my-sms-notifier AllMySmsOptions.php

symfony_notifier::array_options! {
    /// `final class AllMySmsOptions implements MessageOptionsInterface`.
    pub struct AllMySmsOptions = "Symfony\\Component\\Notifier\\Bridge\\AllMySms\\AllMySmsOptions";
    recipient_id: |_options| None;
    /// `alerting($alerting)`.
    alerting("alerting": i64);
    /// `campaignName($campaignName)`.
    campaign_name("campaignName": &str);
    /// `cliMsgId($cliMsgId)`.
    cli_msg_id("cliMsgId": &str);
    /// `date($date)`.
    date("date": &str);
    /// `simulate($simulate)`.
    simulate("simulate": i64);
    /// `uniqueIdentifier($uniqueIdentifier)`.
    unique_identifier("uniqueIdentifier": &str);
    /// `verbose($verbose)`.
    verbose("verbose": i64);
}
