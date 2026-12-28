//! Port of Symfony\Component\Validator\Constraints\DisableAutoMapping.php
//! and EnableAutoMapping.php: markers for the automatic mapping of
//! constraints from property types (`PropertyInfoLoader`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/DisableAutoMapping.php Constraints/EnableAutoMapping.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::constraint::{ConstraintBase, Target, Targets};
use crate::constraints::ClassName;

macro_rules! marker {
    ($(#[$doc:meta])* $name:ident, $class:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Default)]
        pub struct $name {
            pub base: ConstraintBase,
        }

        impl $name {
            pub const CLASS: &'static str =
                concat!("Symfony\\Component\\Validator\\Constraints\\", $class);

            /// `new $name(payload: $payload)`.
            pub fn new(payload: Value) -> Self {
                Self {
                    base: ConstraintBase::new(None, payload),
                }
            }

            /// `(array) $constraint`.
            pub fn php_properties(&self) -> PhpArray {
                let mut properties = PhpArray::new();
                self.base.properties(&mut properties);
                properties
            }
        }

        impl ClassName for $name {
            const NAME: &'static str = Self::CLASS;
        }

        crate::constraint!($name {
            fn get_targets(&self) -> Targets {
                Targets::List(vec![Target::Property, Target::Class])
            }
        });
    };
}

marker!(
    /// `DisableAutoMapping`.
    DisableAutoMapping,
    "DisableAutoMapping"
);
marker!(
    /// `EnableAutoMapping`.
    EnableAutoMapping,
    "EnableAutoMapping"
);
