//! Port of Symfony\Component\Notifier\Bridge\GoIp\GoIpOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/go-ip-notifier GoIpOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `final class GoIpOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct GoIpOptions {
    options: PhpArray,
}

impl GoIpOptions {
    /// `GoIpOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\GoIp\\GoIpOptions";

    /// `setSimSlot($simSlot)`.
    #[must_use]
    pub fn set_sim_slot(mut self, sim_slot: i64) -> Self {
        self.options.insert("simSlot", Value::from(sim_slot));
        self
    }

    /// `getSimSlot()`.
    #[must_use]
    pub fn get_sim_slot(&self) -> Option<i64> {
        match self.options.get(&Key::from("simSlot")) {
            Some(Value::Int(sim_slot)) => Some(*sim_slot),
            _ => None,
        }
    }
}

impl MessageOptionsInterface for GoIpOptions {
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
