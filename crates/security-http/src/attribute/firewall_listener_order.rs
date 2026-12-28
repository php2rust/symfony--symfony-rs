//! Port of Symfony\Component\Security\Http\Attribute\FirewallListenerOrder.php:
//! declares the firewall listeners a listener runs before or after.
//!
//! The priority of `getPriority()` is kept: these constraints only reorder
//! the listeners that share it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Attribute/FirewallListenerOrder.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

/// `FirewallListenerOrder::class`.
pub const FIREWALL_LISTENER_ORDER: &str =
    "Symfony\\Component\\Security\\Http\\Attribute\\FirewallListenerOrder";

/// `#[FirewallListenerOrder($before, $after)]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FirewallListenerOrder {
    /// The listeners this one runs before, as service ids or classes.
    pub before: Vec<String>,
    /// The listeners this one runs after, as service ids or classes.
    pub after: Vec<String>,
}

impl FirewallListenerOrder {
    /// `new FirewallListenerOrder(before: $before)`.
    pub fn before<S: Into<String>>(listeners: impl IntoIterator<Item = S>) -> Self {
        Self {
            before: listeners.into_iter().map(Into::into).collect(),
            after: Vec::new(),
        }
    }

    /// `new FirewallListenerOrder(after: $after)`.
    pub fn after<S: Into<String>>(listeners: impl IntoIterator<Item = S>) -> Self {
        Self {
            before: Vec::new(),
            after: listeners.into_iter().map(Into::into).collect(),
        }
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// The `FirewallListenerOrder` an attribute object is, if it is one.
    pub fn of(value: &Value) -> Option<&Self> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
    }
}

fn list(listeners: &[String]) -> Value {
    if listeners.is_empty() {
        return Value::Null;
    }
    Value::Array(PhpArray::list(
        listeners
            .iter()
            .map(|listener| Value::from(listener.as_str())),
    ))
}

impl PhpObject for FirewallListenerOrder {
    fn class(&self) -> &str {
        FIREWALL_LISTENER_ORDER
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("before", list(&self.before));
        properties.insert("after", list(&self.after));
        properties
    }
}
