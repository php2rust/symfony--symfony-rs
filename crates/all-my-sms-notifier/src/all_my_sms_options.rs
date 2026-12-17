//! Port of Symfony\Component\Notifier\Bridge\AllMySms\AllMySmsOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/all-my-sms-notifier AllMySmsOptions.php

use php_value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `final class AllMySmsOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct AllMySmsOptions {
    options: PhpArray,
}

impl AllMySmsOptions {
    /// `new AllMySmsOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self { options }
    }

    fn set(mut self, key: &str, value: Value) -> Self {
        self.options.insert(key, value);
        self
    }

    /// `alerting($alerting)`.
    #[must_use]
    pub fn alerting(self, alerting: i64) -> Self {
        self.set("alerting", Value::from(alerting))
    }

    /// `campaignName($campaignName)`.
    #[must_use]
    pub fn campaign_name(self, campaign_name: &str) -> Self {
        self.set("campaignName", Value::from(campaign_name))
    }

    /// `cliMsgId($cliMsgId)`.
    #[must_use]
    pub fn cli_msg_id(self, cli_msg_id: &str) -> Self {
        self.set("cliMsgId", Value::from(cli_msg_id))
    }

    /// `date($date)`.
    #[must_use]
    pub fn date(self, date: &str) -> Self {
        self.set("date", Value::from(date))
    }

    /// `simulate($simulate)`.
    #[must_use]
    pub fn simulate(self, simulate: i64) -> Self {
        self.set("simulate", Value::from(simulate))
    }

    /// `uniqueIdentifier($uniqueIdentifier)`.
    #[must_use]
    pub fn unique_identifier(self, unique_identifier: &str) -> Self {
        self.set("uniqueIdentifier", Value::from(unique_identifier))
    }

    /// `verbose($verbose)`.
    #[must_use]
    pub fn verbose(self, verbose: i64) -> Self {
        self.set("verbose", Value::from(verbose))
    }
}

impl MessageOptionsInterface for AllMySmsOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }
}
