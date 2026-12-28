//! Port of Symfony\Component\Notifier\Bridge\RingCentral\RingCentralOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ring-central-notifier RingCentralOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::transport::http_support::{array, nullable};

/// `final class RingCentralOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct RingCentralOptions {
    options: PhpArray,
}

impl RingCentralOptions {
    /// `RingCentralOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\RingCentral\\RingCentralOptions";

    /// `new RingCentralOptions($options)`.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        Self { options }
    }

    /// `country($id, $isoCode, $name, $uri, $callingCode)`.
    #[must_use]
    pub fn country(
        mut self,
        id: &str,
        iso_code: Option<&str>,
        name: Option<&str>,
        uri: Option<&str>,
        calling_code: Option<&str>,
    ) -> Self {
        self.options.insert(
            "country",
            Value::Array(array([
                ("id", Value::from(id)),
                ("isoCode", nullable(iso_code)),
                ("name", nullable(name)),
                ("uri", nullable(uri)),
                ("callingCode", nullable(calling_code)),
            ])),
        );
        self
    }
}

impl MessageOptionsInterface for RingCentralOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
