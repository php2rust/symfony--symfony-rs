//! Port of ReferenceConfigurator.php and ClosureReferenceConfigurator.php:
//! `service('id')` and `service_closure('id')`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/ReferenceConfigurator.php Loader/Configurator/ClosureReferenceConfigurator.php

use php_value::value::PhpObject;
use php_value::{PhpArray, PhpString, Value};

use super::NS;
use crate::argument::ServiceClosureArgument;
use crate::container_interface::InvalidBehavior;
use crate::object::object_value;
use crate::reference::Reference;

/// `ReferenceConfigurator` (and, with `closure`, its subclass
/// `ClosureReferenceConfigurator`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceConfigurator {
    id: String,
    invalid_behavior: InvalidBehavior,
    closure: bool,
}

/// `ClosureReferenceConfigurator`: a [`ReferenceConfigurator`] that
/// `processValue()` makes a `ServiceClosureArgument`.
pub type ClosureReferenceConfigurator = ReferenceConfigurator;

impl ReferenceConfigurator {
    pub const FACTORY: &'static str = "service";

    /// `new ReferenceConfigurator($id)`.
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            invalid_behavior: InvalidBehavior::Exception,
            closure: false,
        }
    }

    /// `new ClosureReferenceConfigurator($id)`.
    pub fn closure(id: &str) -> Self {
        Self {
            closure: true,
            ..Self::new(id)
        }
    }

    /// `$value instanceof ClosureReferenceConfigurator`.
    pub fn is_closure(&self) -> bool {
        self.closure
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
    /// `ServiceClosureArgument` of one.
    pub(crate) fn to_reference_value(&self) -> Value {
        let reference = Value::from(Reference::with_behavior(
            self.id.clone(),
            self.invalid_behavior,
        ));
        if self.closure {
            ServiceClosureArgument::new(reference).to_value()
        } else {
            reference
        }
    }
}

impl PhpObject for ReferenceConfigurator {
    fn class(&self) -> &str {
        if self.closure {
            "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ClosureReferenceConfigurator"
        } else {
            "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ReferenceConfigurator"
        }
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("id", Value::from(self.id.as_str()));
        properties.insert(
            "invalidBehavior",
            Value::Int(self.invalid_behavior.as_int()),
        );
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
