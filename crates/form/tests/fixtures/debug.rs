//! Port of Tests/Fixtures/Debug/A/AmbiguousType.php and
//! Tests/Fixtures/Debug/B/AmbiguousType.php: two types of the same short
//! name.
//!
//! Upstream: symfony/form Tests/Fixtures/Debug/A/AmbiguousType.php Tests/Fixtures/Debug/B/AmbiguousType.php

use std::any::Any;

use php2rs_rustfony_form::form_registry::register_type;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;

/// `Debug\A\AmbiguousType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct AmbiguousTypeA;

impl AmbiguousTypeA {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Tests\\Fixtures\\Debug\\A\\AmbiguousType";
}

impl FormTypeInterface for AmbiguousTypeA {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `Debug\B\AmbiguousType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct AmbiguousTypeB;

impl AmbiguousTypeB {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Tests\\Fixtures\\Debug\\B\\AmbiguousType";
}

impl FormTypeInterface for AmbiguousTypeB {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Declares both classes, as the autoloader finds them.
pub fn register() {
    register_type(AmbiguousTypeA::CLASS, || {
        std::sync::Arc::new(AmbiguousTypeA)
    });
    register_type(AmbiguousTypeB::CLASS, || {
        std::sync::Arc::new(AmbiguousTypeB)
    });
}
