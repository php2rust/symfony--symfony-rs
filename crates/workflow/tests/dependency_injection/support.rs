//! The helpers of the container tests.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

pub const LOGIC_EXCEPTION: &str =
    "Symfony\\Component\\DependencyInjection\\Exception\\LogicException";

pub fn compile(container: &mut ContainerBuilder) {
    container
        .compile(false)
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));
}

/// `expectException($class)`, `expectExceptionMessage($message)`.
#[track_caller]
pub fn assert_compile_fails(mut container: ContainerBuilder, class: &str, message: &str) {
    let error = container.compile(false).unwrap_err();
    assert!(error.message().contains(message), "{}", error.message());
    assert!(error.instance_of(class), "{}", error.class());
}

#[track_caller]
pub fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container.get_definition(id).unwrap()
}

/// `$value[...$path]`.
#[track_caller]
pub fn at(value: impl Into<Value>, path: &[Key]) -> Value {
    path.iter().fold(value.into(), |value, key| {
        value
            .as_array()
            .and_then(|array| array.get(key))
            .unwrap_or_else(|| panic!("no {key:?} of {path:?}"))
            .clone()
    })
}

#[track_caller]
pub fn id_of(value: &Value) -> String {
    Reference::from_value(value).unwrap().id().to_owned()
}

/// `assertTransition(...)`.
#[track_caller]
pub fn assert_transition(
    container: &ContainerBuilder,
    id: &str,
    name: &str,
    from: &[(&str, i64)],
    to: &[(&str, i64)],
    reference: &Value,
) {
    assert_eq!(id, id_of(reference));
    let arguments = definition(container, id).arguments();
    assert_eq!(Value::from(name), at(arguments.clone(), &[Key::Int(0)]));
    for (position, expected) in [(1, from), (2, to)] {
        let arcs = at(arguments.clone(), &[Key::Int(position)]);
        let arcs: Vec<PhpArray> = arcs
            .as_array()
            .unwrap()
            .values()
            .map(|arc| {
                PhpArray::list(
                    Definition::from_value(arc)
                        .unwrap()
                        .arguments()
                        .values()
                        .cloned(),
                )
            })
            .collect();
        let expected: Vec<PhpArray> = expected
            .iter()
            .map(|(place, weight)| php_array![*place, *weight])
            .collect();
        assert_eq!(expected, arcs);
    }
}

#[track_caller]
pub fn transitions(container: &ContainerBuilder, id: &str) -> Vec<Value> {
    definition(container, id)
        .argument(1_i64)
        .unwrap()
        .as_array()
        .unwrap()
        .values()
        .cloned()
        .collect()
}
