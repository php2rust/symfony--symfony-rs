//! The constructors of the comparison validators of `FrameworkBundle`'s
//! `validator.php` (`validator.less_than`, ..., `validator.range`), each
//! `new $class(null, $clock)`: the `clock` service, when the container
//! has one, is what they read relative dates (`'+48 hours'`) against.
//! The clock is a service object: its `now()` method gives the time.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_clock::SharedClock;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Error as DiError;

use super::services::ConstraintValidatorObject;
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::comparisons::{
    EqualToValidator, GreaterThanOrEqualValidator, GreaterThanValidator, IdenticalToValidator,
    LessThanOrEqualValidator, LessThanValidator, NotEqualToValidator, NotIdenticalToValidator,
};
use crate::constraints::range::RangeValidator;

const NAMESPACE: &str = "Symfony\\Component\\Validator\\Constraints\\";

/// The argument at `position` (or named `name`).
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// `new $class(null, $clock)`: the validator with the clock argument's
/// clock, or without one (`null`).
fn construct<V: ConstraintValidatorInterface + Default + 'static>(
    class: &str,
    arguments: &PhpArray,
    with_clock: fn(SharedClock) -> V,
) -> Value {
    let validator = symfony_clock::object::clock_of(&argument(arguments, 1, "clock"))
        .map_or_else(V::default, with_clock);
    ConstraintValidatorObject::value(format!("{NAMESPACE}{class}"), Arc::new(validator))
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: fn(&PhpArray) -> Result<Value, DiError>,
) {
    let class = format!("{NAMESPACE}{class}");
    let metadata = registry
        .class(&class)
        .map_or_else(|| ClassMetadata::class(&class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of the comparison validators.
pub fn register_classes(registry: &mut ClassRegistry) {
    macro_rules! comparison {
        ($($validator:ident),* $(,)?) => {
            $(
                add(registry, stringify!($validator), |arguments| {
                    Ok(construct(stringify!($validator), arguments, $validator::with_clock))
                });
            )*
        };
    }
    comparison!(
        EqualToValidator,
        NotEqualToValidator,
        IdenticalToValidator,
        NotIdenticalToValidator,
        LessThanValidator,
        LessThanOrEqualValidator,
        GreaterThanValidator,
        GreaterThanOrEqualValidator,
        RangeValidator,
    );
}
