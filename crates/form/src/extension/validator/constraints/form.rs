//! Port of Symfony\Component\Form\Extension\Validator\Constraints\Form.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/Constraints/Form.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_validator::constraint::{ConstraintBase, Target, Targets};
use symfony_validator::constraints::{ClassName, Common};

/// `Form`: the constraint of a form (its `FormValidator` validates the
/// data of a submitted form, its children and its extra fields).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Form {
    pub base: ConstraintBase,
}

impl Form {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\Validator\\Constraints\\Form";

    /// `Form::NOT_SYNCHRONIZED_ERROR`.
    pub const NOT_SYNCHRONIZED_ERROR: &'static str = "1dafa156-89e1-4736-b832-419c2e501fca";
    /// `Form::NO_SUCH_FIELD_ERROR`.
    pub const NO_SUCH_FIELD_ERROR: &'static str = "6e5212ed-a197-4339-99aa-5654798a4854";

    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::NOT_SYNCHRONIZED_ERROR, "NOT_SYNCHRONIZED_ERROR"),
        (Self::NO_SUCH_FIELD_ERROR, "NO_SUCH_FIELD_ERROR"),
    ];

    /// `new Form(groups: ..., payload: ...)`.
    pub fn new(common: Common) -> Self {
        Self {
            base: ConstraintBase::new(common.groups, common.payload),
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

impl ClassName for Form {
    const NAME: &'static str = Self::CLASS;
}

symfony_validator::constraint!(Form {
    fn get_targets(&self) -> Targets {
        Targets::One(Target::Class)
    }

    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});
