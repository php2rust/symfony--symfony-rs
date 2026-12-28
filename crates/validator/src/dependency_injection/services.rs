//! The validator services of a booted container: a constraint validator
//! service as a PHP object ([`ConstraintValidatorObject`]), and the
//! constructors of the compiler passes for a container's class registry
//! ([`register_classes`]).
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass};

use super::{
    AddAutoMappingConfigurationPass, AddConstraintValidatorsPass, AddValidatorInitializersPass,
    AttributeMetadataPass,
};
use crate::constraint_validator_factory::ConstraintValidatorRef;

const CONSTRAINT_VALIDATOR_INTERFACE: &str =
    "Symfony\\Component\\Validator\\ConstraintValidatorInterface";
const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// A constraint validator (a service of the container) as a PHP object
/// of its class.
pub struct ConstraintValidatorObject {
    class: String,
    validator: ConstraintValidatorRef,
}

impl ConstraintValidatorObject {
    /// The validator `validator` of class `class`, as a value.
    pub fn value(
        class: impl Into<String>,
        validator: ConstraintValidatorRef,
    ) -> php2rs_compatibility_tools::value::Value {
        php2rs_compatibility_tools::value::Value::Object(Arc::new(Self {
            class: class.into(),
            validator,
        }))
    }

    /// The validator a value holds ([`Self::value`]).
    pub fn of(value: &php2rs_compatibility_tools::value::Value) -> Option<ConstraintValidatorRef> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.validator))
    }
}

impl fmt::Debug for ConstraintValidatorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConstraintValidatorObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PhpObject for ConstraintValidatorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case(CONSTRAINT_VALIDATOR_INTERFACE)
    }
}

/// Adds the constructor of the pass `pass` to `registry` (its recorded
/// metadata kept).
fn add_pass<P: CompilerPassInterface + Copy + Sync>(
    registry: &mut ClassRegistry,
    class: &str,
    pass: P,
) {
    let metadata = registry
        .class(class)
        .map_or_else(
            || ClassMetadata::class(class).with_interfaces(&[COMPILER_PASS_INTERFACE]),
            |c| (*c).clone(),
        )
        .with_constructor(move |_| Ok(Pass::new(pass).to_value()));
    registry.add_class(metadata);
}

/// Declares to `registry` the validator classes a container build uses:
/// the compiler passes, whose constructors give the passes, and the
/// validator services ([`super::validator_services`]). The classes keep
/// the metadata the registry already has for them.
pub fn register_classes(registry: &mut ClassRegistry) {
    super::validator_services::register_classes(registry);
    #[cfg(feature = "data-collector")]
    crate::data_collector::services::register_classes(registry);
    if registry.class(COMPILER_PASS_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(COMPILER_PASS_INTERFACE));
    }
    add_pass(
        registry,
        AddConstraintValidatorsPass::CLASS,
        AddConstraintValidatorsPass::new(),
    );
    add_pass(
        registry,
        AddValidatorInitializersPass::CLASS,
        AddValidatorInitializersPass::new(),
    );
    add_pass(
        registry,
        AttributeMetadataPass::CLASS,
        AttributeMetadataPass::new(),
    );
    add_pass(
        registry,
        AddAutoMappingConfigurationPass::CLASS,
        AddAutoMappingConfigurationPass::new(),
    );
}
