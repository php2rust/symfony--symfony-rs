//! Upstream's test fixtures as Rust constraints and objects.
//!
//! Upstream: symfony/validator Tests/Fixtures/ConstraintA.php Tests/Fixtures/ConstraintB.php Tests/Fixtures/ClassConstraint.php Tests/Fixtures/PropertyConstraint.php Tests/Fixtures/FailingConstraint.php Tests/Fixtures/FailingConstraintValidator.php Tests/Fixtures/ConstraintWithRequiredArgument.php Tests/Mapping/Loader/Fixtures/ConstraintWithNamedArguments.php Tests/Mapping/Loader/Fixtures/ConstraintWithoutValueWithNamedArguments.php Tests/Fixtures/DummyCompoundConstraint.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraint::{ConstraintBase, Target, Targets};
use php2rs_rustfony_validator::constraints::arguments::{self, Signature};

/// Adds the fixture constraints to the classes `new $class(...)` builds
/// (attributes name them).
pub fn register_constraints() {
    crate::constraints::sequentially_validator_test::register_constraints();
    arguments::register(
        Signature {
            class: ConstraintA::CLASS,
            parameters: &["property1", "property2", "groups"],
            required: 0,
        },
        |bound| {
            let property1 = bound.take("property1");
            let property2 = bound.take("property2");
            Ok(std::sync::Arc::new(ConstraintA::new(
                property1,
                property2,
                bound.groups()?,
            )))
        },
    );
    arguments::register(
        Signature {
            class: ConstraintB::CLASS,
            parameters: &["options", "groups", "payload"],
            required: 0,
        },
        |bound| {
            // Constraint::__construct() ignores $options.
            bound.take("options");
            let groups = bound.groups()?;
            let payload = bound.take("payload");
            Ok(std::sync::Arc::new(ConstraintB {
                base: ConstraintBase::new(groups, payload),
            }))
        },
    );
    arguments::register(
        Signature {
            class: ConstraintWithRequiredArgument::CLASS,
            parameters: &["requiredArg", "groups", "payload"],
            required: 1,
        },
        |bound| {
            let required_arg = bound.string("requiredArg")?.unwrap_or_default();
            let groups = bound.groups()?;
            let payload = bound.take("payload");
            Ok(std::sync::Arc::new(ConstraintWithRequiredArgument {
                base: ConstraintBase::new(groups, payload),
                required_arg,
            }))
        },
    );
    arguments::register(
        Signature {
            class: ConstraintWithNamedArguments::CLASS,
            parameters: &["choices", "groups"],
            required: 0,
        },
        |bound| {
            let choices = bound
                .take_given("choices")
                .unwrap_or_else(|| Value::Array(PhpArray::new()));
            let groups = bound.groups()?;
            Ok(std::sync::Arc::new(ConstraintWithNamedArguments::new(
                choices, groups,
            )))
        },
    );
    arguments::register(
        Signature {
            class: ConstraintWithoutValueWithNamedArguments::CLASS,
            parameters: &["groups"],
            required: 0,
        },
        |bound| {
            Ok(std::sync::Arc::new(
                ConstraintWithoutValueWithNamedArguments::new(bound.groups()?),
            ))
        },
    );
}

/// `ConstraintWithRequiredArgument`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstraintWithRequiredArgument {
    pub base: ConstraintBase,
    pub required_arg: String,
}

impl ConstraintWithRequiredArgument {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\ConstraintWithRequiredArgument";

    pub fn new(required_arg: &str) -> Self {
        Self {
            base: ConstraintBase::new(None, Value::Null),
            required_arg: required_arg.to_owned(),
        }
    }

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("requiredArg", Value::string(self.required_arg.as_str()));
        properties
    }
}

php2rs_rustfony_validator::constraint!(ConstraintWithRequiredArgument {});

/// `Tests\Mapping\Loader\Fixtures\ConstraintWithNamedArguments`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstraintWithNamedArguments {
    pub base: ConstraintBase,
    pub choices: Value,
}

impl ConstraintWithNamedArguments {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Tests\\Mapping\\Loader\\Fixtures\\ConstraintWithNamedArguments";

    pub fn new(choices: Value, groups: Option<Vec<String>>) -> Self {
        Self {
            base: ConstraintBase::new(groups, Value::Null),
            choices,
        }
    }

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("choices", self.choices.clone());
        properties
    }
}

php2rs_rustfony_validator::constraint!(ConstraintWithNamedArguments {
    fn get_targets(&self) -> Targets {
        Targets::One(Target::Class)
    }
});

/// `Tests\Mapping\Loader\Fixtures\ConstraintWithoutValueWithNamedArguments`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstraintWithoutValueWithNamedArguments {
    pub base: ConstraintBase,
}

impl ConstraintWithoutValueWithNamedArguments {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Tests\\Mapping\\Loader\\Fixtures\\ConstraintWithoutValueWithNamedArguments";

    pub fn new(groups: Option<Vec<String>>) -> Self {
        Self {
            base: ConstraintBase::new(groups, Value::Null),
        }
    }

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

php2rs_rustfony_validator::constraint!(ConstraintWithoutValueWithNamedArguments {
    fn get_targets(&self) -> Targets {
        Targets::One(Target::Class)
    }
});

/// `ConstraintA`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstraintA {
    pub base: ConstraintBase,
    pub property1: Value,
    pub property2: Value,
}

impl ConstraintA {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Tests\\Fixtures\\ConstraintA";

    pub fn new(property1: Value, property2: Value, groups: Option<Vec<String>>) -> Self {
        Self {
            base: ConstraintBase::new(groups, Value::Null),
            property1,
            property2,
        }
    }

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("property1", self.property1.clone());
        properties.insert("property2", self.property2.clone());
        properties
    }
}

php2rs_rustfony_validator::constraint!(ConstraintA {
    fn get_targets(&self) -> Targets {
        Targets::List(vec![Target::Property, Target::Class])
    }
});

/// `ClassConstraint`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClassConstraint {
    pub base: ConstraintBase,
}

impl ClassConstraint {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\ClassConstraint";

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

php2rs_rustfony_validator::constraint!(ClassConstraint {
    fn get_targets(&self) -> Targets {
        Targets::One(Target::Class)
    }
});

/// `ConstraintB`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConstraintB {
    pub base: ConstraintBase,
}

impl ConstraintB {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Tests\\Fixtures\\ConstraintB";

    /// `new ConstraintB(null, $groups)`.
    pub fn new(groups: Option<Vec<String>>) -> Self {
        Self {
            base: ConstraintBase::new(groups, Value::Null),
        }
    }

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

php2rs_rustfony_validator::constraint!(ConstraintB {
    fn get_targets(&self) -> Targets {
        Targets::List(vec![Target::Property, Target::Class])
    }
});

/// `PropertyConstraint`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PropertyConstraint {
    pub base: ConstraintBase,
}

impl PropertyConstraint {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\PropertyConstraint";

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

php2rs_rustfony_validator::constraint!(PropertyConstraint {
    fn get_targets(&self) -> Targets {
        Targets::One(Target::Property)
    }
});

/// A `Composite` whose option `nested` holds the constraints, with the
/// targets given (`ClassCompositeConstraint` of `ClassMetadataTest`,
/// `PropertyCompositeConstraint` of `MemberMetadataTest`).
#[derive(Debug, Clone)]
pub struct NestedComposite {
    pub base: ConstraintBase,
    pub nested: Vec<ConstraintRef>,
    pub class: &'static str,
    pub targets: Target,
}

impl PartialEq for NestedComposite {
    fn eq(&self, other: &Self) -> bool {
        self.base == other.base
            && self.class == other.class
            && php2rs_rustfony_validator::constraint::constraints_eq(&self.nested, &other.nested)
    }
}

impl NestedComposite {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Composite";

    /// `new ClassCompositeConstraint($nested)`.
    pub fn class_composite(nested: Vec<ConstraintRef>) -> Self {
        Self {
            base: ConstraintBase::new(None, Value::Null),
            nested,
            class: "Symfony\\Component\\Validator\\Tests\\Mapping\\ClassCompositeConstraint",
            targets: Target::Class,
        }
    }

    /// `new PropertyCompositeConstraint($nested)`.
    pub fn property_composite(nested: Vec<ConstraintRef>) -> Self {
        Self {
            base: ConstraintBase::new(None, Value::Null),
            nested,
            class: "Symfony\\Component\\Validator\\Tests\\Mapping\\PropertyCompositeConstraint",
            targets: Target::Property,
        }
    }

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

impl php2rs_compatibility_tools::value::PhpObject for NestedComposite {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        self.php_properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        php2rs_rustfony_validator::constraint::is_constraint_class(class)
            || class.trim_start_matches('\\') == Self::CLASS
    }
}

impl php2rs_rustfony_validator::Constraint for NestedComposite {
    fn base(&self) -> &ConstraintBase {
        &self.base
    }

    fn get_targets(&self) -> Targets {
        Targets::One(self.targets)
    }

    fn nested_constraints(&self) -> Vec<ConstraintRef> {
        self.nested.clone()
    }

    fn is_composite(&self) -> bool {
        true
    }

    fn constraint_eq(&self, other: &dyn php2rs_rustfony_validator::Constraint) -> bool {
        other
            .downcast_ref::<Self>()
            .is_some_and(|other| self == other)
    }

    fn clone_constraint(&self) -> ConstraintRef {
        std::sync::Arc::new(self.clone())
    }
}

/// `FailingConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct FailingConstraint {
    pub base: ConstraintBase,
    pub message: String,
}

impl Default for FailingConstraint {
    fn default() -> Self {
        Self {
            base: ConstraintBase::new(None, Value::Null),
            message: "Failed".to_owned(),
        }
    }
}

impl FailingConstraint {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\FailingConstraint";

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::string(self.message.as_str()));
        properties
    }
}

php2rs_rustfony_validator::constraint!(FailingConstraint {
    fn get_targets(&self) -> Targets {
        Targets::List(vec![Target::Property, Target::Class])
    }
});

/// `FailingConstraintValidator`.
pub struct FailingConstraintValidator;

impl php2rs_rustfony_validator::constraint_validator::ConstraintValidatorInterface
    for FailingConstraintValidator
{
    fn validate(
        &self,
        _value: &Value,
        constraint: &dyn php2rs_rustfony_validator::constraint::Constraint,
        context: &mut php2rs_rustfony_validator::context::execution_context::ExecutionContext,
    ) -> Result<(), php2rs_rustfony_validator::Error> {
        let message = constraint
            .downcast_ref::<FailingConstraint>()
            .map_or_else(String::new, |c| c.message.clone());
        context.add_violation(message.as_str(), PhpArray::new())
    }
}

/// `new DummyCompoundConstraint()` (Tests/Fixtures/DummyCompoundConstraint.php).
pub fn dummy_compound_constraint() -> Result<
    php2rs_rustfony_validator::constraints::compound::Compound,
    php2rs_rustfony_validator::exception::Error,
> {
    use php2rs_rustfony_validator::constraints::Common;
    use php2rs_rustfony_validator::constraints::compound::Compound;
    use php2rs_rustfony_validator::constraints::length::{Length, LengthOptions};
    use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
    use php2rs_rustfony_validator::constraints::regex::{Regex, RegexOptions};

    let regex = |pattern: &str| {
        Regex::new(RegexOptions {
            pattern: Some(pattern.to_owned()),
            ..RegexOptions::default()
        })
    };
    let constraints: Vec<ConstraintRef> = vec![
        std::sync::Arc::new(NotBlank::new(NotBlankOptions::default())),
        std::sync::Arc::new(Length::new(LengthOptions {
            max: Some(3),
            ..LengthOptions::default()
        })?),
        std::sync::Arc::new(regex("/[a-z]+/")?),
        std::sync::Arc::new(regex("/[0-9]+/")?),
    ];
    Compound::new(
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\DummyCompoundConstraint",
        constraints,
        Common::default(),
    )
}
