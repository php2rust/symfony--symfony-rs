//! Port of ReferenceConfigurator.php, ClosureReferenceConfigurator.php and
//! LazyProxyReferenceConfigurator.php: `service('id')`,
//! `service_closure('id')` and `lazy_proxy('id')`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/ReferenceConfigurator.php Loader/Configurator/ClosureReferenceConfigurator.php Loader/Configurator/LazyProxyReferenceConfigurator.php

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use super::NS;
use crate::argument::{LazyProxyArgument, ServiceClosureArgument};
use crate::container_interface::InvalidBehavior;
use crate::exception::Result;
use crate::object::object_value;
use crate::reference::Reference;

/// The class of a [`ReferenceConfigurator`].
#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Reference,
    /// `ClosureReferenceConfigurator`.
    Closure,
    /// `LazyProxyReferenceConfigurator` with its `$interfaces`.
    LazyProxy(Value),
}

/// `ReferenceConfigurator` and its subclasses
/// `ClosureReferenceConfigurator` and `LazyProxyReferenceConfigurator`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceConfigurator {
    id: String,
    invalid_behavior: InvalidBehavior,
    kind: Kind,
}

/// `ClosureReferenceConfigurator`: a [`ReferenceConfigurator`] that
/// `processValue()` makes a `ServiceClosureArgument`.
pub type ClosureReferenceConfigurator = ReferenceConfigurator;

/// `LazyProxyReferenceConfigurator`: a [`ReferenceConfigurator`] that
/// `processValue()` makes a `LazyProxyArgument`.
pub type LazyProxyReferenceConfigurator = ReferenceConfigurator;

impl ReferenceConfigurator {
    pub const FACTORY: &'static str = "service";

    /// `new ReferenceConfigurator($id)`.
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            invalid_behavior: InvalidBehavior::Exception,
            kind: Kind::Reference,
        }
    }

    /// `new ClosureReferenceConfigurator($id)`.
    pub fn closure(id: &str) -> Self {
        Self {
            kind: Kind::Closure,
            ..Self::new(id)
        }
    }

    /// `new LazyProxyReferenceConfigurator($id, $interfaces)`.
    pub fn lazy_proxy(id: &str, interfaces: Value) -> Self {
        Self {
            kind: Kind::LazyProxy(interfaces),
            ..Self::new(id)
        }
    }

    /// `$value instanceof ClosureReferenceConfigurator`.
    pub fn is_closure(&self) -> bool {
        self.kind == Kind::Closure
    }

    /// `$value instanceof LazyProxyReferenceConfigurator`.
    pub fn is_lazy_proxy(&self) -> bool {
        matches!(self.kind, Kind::LazyProxy(_))
    }

    /// The service id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The invalid reference behavior.
    pub fn invalid_behavior(&self) -> InvalidBehavior {
        self.invalid_behavior
    }

    /// `ignoreOnInvalid()`.
    #[must_use]
    pub fn ignore_on_invalid(mut self) -> Self {
        self.invalid_behavior = InvalidBehavior::Ignore;
        self
    }

    /// `nullOnInvalid()`.
    #[must_use]
    pub fn null_on_invalid(mut self) -> Self {
        self.invalid_behavior = InvalidBehavior::Null;
        self
    }

    /// `ignoreOnUninitialized()`.
    #[must_use]
    pub fn ignore_on_uninitialized(mut self) -> Self {
        self.invalid_behavior = InvalidBehavior::IgnoreUninitialized;
        self
    }

    /// What `processValue()` makes of it: a `Reference`, or a
    /// `ServiceClosureArgument` or `LazyProxyArgument` of one.
    pub(crate) fn to_reference_value(&self) -> Result<Value> {
        let reference = Reference::with_behavior(self.id.clone(), self.invalid_behavior);
        Ok(match &self.kind {
            Kind::Reference => Value::from(reference),
            Kind::Closure => ServiceClosureArgument::new(Value::from(reference)).to_value(),
            Kind::LazyProxy(interfaces) => {
                LazyProxyArgument::new(reference, interfaces)?.to_value()
            }
        })
    }
}

impl PhpObject for ReferenceConfigurator {
    fn class(&self) -> &str {
        match self.kind {
            Kind::Reference => {
                "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ReferenceConfigurator"
            }
            Kind::Closure => {
                "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ClosureReferenceConfigurator"
            }
            Kind::LazyProxy(_) => {
                "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\LazyProxyReferenceConfigurator"
            }
        }
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("id", Value::from(self.id.as_str()));
        properties.insert(
            "invalidBehavior",
            Value::Int(self.invalid_behavior.as_int()),
        );
        if let Kind::LazyProxy(interfaces) = &self.kind {
            properties.insert("interfaces", interfaces.clone());
        }
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.id.as_str()))
    }

    fn instance_of(&self, class: &str) -> bool {
        class == format!("{NS}ReferenceConfigurator")
            || class == format!("{NS}AbstractConfigurator")
    }
}

impl From<ReferenceConfigurator> for Value {
    fn from(reference: ReferenceConfigurator) -> Self {
        object_value(reference)
    }
}
