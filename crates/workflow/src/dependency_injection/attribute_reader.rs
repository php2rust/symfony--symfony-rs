//! Port of Symfony\Component\Workflow\DependencyInjection\AttributeReader.php:
//! reads the definition of a workflow from the attributes of a class.
//!
//! The class and its enums are read from the class registry: their
//! constants (an enum's cases) and the attributes of these. An attribute
//! class that extends `Place` or `Transition` is instantiated by the
//! constructor its registry entry has, which gives
//! [`place_value`] or [`transition_value`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow DependencyInjection/AttributeReader.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value, php_array};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, ConstantMetadata,
};
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Result};

use super::services::{ArcObject, ServiceObject, argument, text, to_container};
use crate::arc::Arc as WorkflowArc;
use crate::attribute::{AsWorkflow, AsWorkflowArguments, Place, Transition};
use crate::workflow_type::WorkflowType;

/// `final class AttributeReader` (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct AttributeReader;

/// A `#[Place]` instance as a PHP object of `class`: `Place` or a class
/// that extends it.
pub fn place_value(class: &str, place: Place) -> Value {
    ServiceObject::value(class, &[Place::CLASS], Arc::new(place))
}

/// A `#[Transition]` instance as a PHP object of `class`: `Transition` or
/// a class that extends it.
pub fn transition_value(class: &str, transition: Transition) -> Value {
    ServiceObject::value(class, &[Transition::CLASS], Arc::new(transition))
}

/// An `#[AsWorkflow]` instance as a PHP object of `class`: `AsWorkflow` or
/// a class that extends it.
pub fn as_workflow_value(class: &str, attribute: AsWorkflow) -> Value {
    ServiceObject::value(class, &[AsWorkflow::CLASS], Arc::new(attribute))
}

/// The `#[AsWorkflow]` instance a value holds.
pub fn as_workflow_of(value: &Value) -> Option<Arc<AsWorkflow>> {
    ServiceObject::<AsWorkflow>::of(value)
}

/// A `?string` argument.
fn string(arguments: &PhpArray, position: i64, name: &str) -> Option<String> {
    match argument(arguments, position, name) {
        Value::Null => None,
        value => Some(text(&value)),
    }
}

/// An `array` argument, empty when it is not given.
fn array(arguments: &PhpArray, position: i64, name: &str) -> PhpArray {
    match argument(arguments, position, name) {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

/// `new AsWorkflow(...$arguments)`.
pub(super) fn new_as_workflow(arguments: &PhpArray) -> Result<Value> {
    let supports = match argument(arguments, 2, "supports") {
        Value::Null => Value::Array(PhpArray::new()),
        supports => supports,
    };
    let attribute = AsWorkflow::new(AsWorkflowArguments {
        name: string(arguments, 0, "name"),
        type_: WorkflowType::of(&argument(arguments, 1, "type")).unwrap_or_default(),
        supports,
        support_strategy: string(arguments, 3, "supportStrategy"),
        initial_marking: argument(arguments, 4, "initialMarking"),
        marking_property: string(arguments, 5, "markingProperty"),
        marking_store: string(arguments, 6, "markingStore"),
        description: string(arguments, 7, "description"),
        metadata: array(arguments, 8, "metadata"),
        audit_trail: argument(arguments, 9, "auditTrail").is_truthy(),
        events_to_dispatch: argument(arguments, 10, "eventsToDispatch")
            .as_array()
            .cloned(),
        definition_validators: array(arguments, 11, "definitionValidators"),
        places: string(arguments, 12, "places"),
    })
    .map_err(|e| to_container(&e))?;
    Ok(as_workflow_value(AsWorkflow::CLASS, attribute))
}

/// `new Place(...$arguments)`.
pub(super) fn new_place(arguments: &PhpArray) -> Result<Value> {
    let place = Place::new(
        string(arguments, 0, "description").as_deref(),
        array(arguments, 1, "metadata"),
        argument(arguments, 2, "initial").is_truthy(),
    )
    .map_err(|e| to_container(&e))?;
    Ok(place_value(Place::CLASS, place))
}

/// `new Transition(...$arguments)`.
pub(super) fn new_transition(arguments: &PhpArray) -> Result<Value> {
    let transition = Transition::new(
        argument(arguments, 0, "from"),
        argument(arguments, 1, "to"),
        string(arguments, 2, "description").as_deref(),
        string(arguments, 3, "guard").as_deref(),
        array(arguments, 4, "metadata"),
    )
    .map_err(|e| to_container(&e))?;
    Ok(transition_value(Transition::CLASS, transition))
}

/// `$constant->getAttributes($class, \ReflectionAttribute::IS_INSTANCEOF)`.
fn attributes<'a>(
    classes: &'a ClassRegistry,
    constant: &'a ConstantMetadata,
    class: &'static str,
) -> impl Iterator<Item = &'a AttributeMetadata> {
    constant
        .attributes
        .iter()
        .filter(move |attribute| classes.is_a(&attribute.class, class))
}

/// `$attribute->newInstance()`, an instance of `parent`.
pub(super) fn new_instance<T: Send + Sync + 'static>(
    classes: &ClassRegistry,
    attribute: &AttributeMetadata,
    parent: &str,
    constructor: fn(&PhpArray) -> Result<Value>,
) -> Result<Arc<T>> {
    let name = attribute.class.trim_start_matches('\\');
    let value = if name.eq_ignore_ascii_case(parent) {
        constructor(&attribute.arguments)?
    } else {
        let declared = classes.class(name).and_then(|c| c.constructor.clone());
        match declared {
            Some(constructor) => constructor.call(&attribute.arguments)?,
            None => Value::Null,
        }
    };
    ServiceObject::<T>::of(&value).ok_or_else(|| {
        Error::new(
            ErrorKind::Other("Error".to_owned()),
            format!("The attribute class \"{name}\" has no constructor that gives a \"{parent}\"."),
        )
    })
}

/// The one `#[Place]` attribute of a constant or an enum case.
fn place_attribute(
    classes: &ClassRegistry,
    constant: &ConstantMetadata,
) -> Result<Option<Arc<Place>>> {
    let mut attributes = attributes(classes, constant, Place::CLASS);
    let Some(attribute) = attributes.next() else {
        return Ok(None);
    };
    if attributes.next().is_some() {
        return Err(Error::logic(format!(
            "\"{}::{}\" cannot have several \"#[{}]\" attributes, including the ones extending it.",
            constant.class,
            constant.name,
            Place::CLASS
        )));
    }
    new_instance(classes, attribute, Place::CLASS, new_place).map(Some)
}

/// The case of a backed enum a value is, with its backing value.
fn backed_case(value: &Value) -> Option<(&EnumCase, &Value)> {
    let case = value.as_object()?.downcast_ref::<EnumCase>()?;
    Some((case, case.value()?))
}

/// The cases of a backed enum, as the constants of its registry entry.
fn cases(classes: &ClassRegistry, class: &str) -> Vec<ConstantMetadata> {
    classes
        .class(class)
        .filter(|c| c.kind == ClassKind::Enum)
        .map_or_else(Vec::new, |c| classes.reflection_constants(&c))
        .into_iter()
        .filter(|constant| {
            backed_case(&constant.value)
                .is_some_and(|(case, _)| case.name() == constant.name && case.class() == class)
        })
        .collect()
}

/// `$enum::tryFrom($place)`.
fn try_from(classes: &ClassRegistry, class: &str, place: &str) -> Option<ConstantMetadata> {
    cases(classes, class)
        .into_iter()
        .find(|case| backed_case(&case.value).is_some_and(|(_, value)| text(value) == place))
}

/// The name of a workflow from the name of the class defining it:
/// `App\Workflow\PullRequestStateMachine` gives `pull_request`.
fn derive_name(class: &str) -> String {
    let name = class.rsplit('\\').next().unwrap_or(class);
    let name = ["Workflow", "StateMachine"]
        .iter()
        .find_map(|suffix| name.strip_suffix(suffix).filter(|name| !name.is_empty()))
        .unwrap_or(name);
    let characters: Vec<char> = name.chars().collect();
    let mut derived = String::new();
    for (i, c) in characters.iter().enumerate() {
        if c.is_ascii_uppercase()
            && let Some(previous) = i.checked_sub(1).and_then(|i| characters.get(i))
        {
            let ends_acronym = previous.is_ascii_uppercase()
                && characters.get(i + 1).is_some_and(char::is_ascii_lowercase);
            if ends_acronym || previous.is_ascii_lowercase() || previous.is_ascii_digit() {
                derived.push('_');
            }
        }
        derived.push(c.to_ascii_lowercase());
    }
    derived
}

/// `$places[$name] ??= $place`, in the order of the names.
type Places = Vec<(String, Option<Arc<Place>>)>;

fn add_place(places: &mut Places, name: &str, place: Option<&Arc<Place>>) {
    match places.iter_mut().find(|(n, _)| n == name) {
        Some((_, existing)) => {
            if existing.is_none() {
                *existing = place.cloned();
            }
        }
        None => places.push((name.to_owned(), place.cloned())),
    }
}

/// One reading: the class, and the string-backed enums used by its
/// definition, whose cases may carry a `#[Place]` attribute.
struct Reading<'a> {
    classes: &'a ClassRegistry,
    class: &'a str,
    enums: Vec<String>,
}

impl Reading<'_> {
    /// `getPlaceName($place, $class, $enums)`: `None` for a value that is
    /// neither a string nor a backed enum case.
    fn place_name(&mut self, place: &Value) -> Result<Option<String>> {
        if let Value::String(_) = place {
            return Ok(Some(text(place)));
        }
        let Some((case, value)) = backed_case(place) else {
            return Ok(None);
        };
        if !matches!(value, Value::String(_)) {
            return Err(Error::logic(format!(
                "Only string-backed enums can be used as places of the workflow defined by \"{}\", \"{}\" is not.",
                self.class,
                case.class()
            )));
        }
        if !self.enums.iter().any(|class| class == case.class()) {
            self.enums.push(case.class().to_owned());
        }
        Ok(Some(text(value)))
    }

    /// `createArcs($places, $transition, $class, $enums)`.
    fn create_arcs(&mut self, places: &Value, transition: &str) -> Result<Vec<PhpArray>> {
        let places = match places {
            Value::Array(places) => places.values().cloned().collect(),
            place => vec![place.clone()],
        };
        places
            .iter()
            .map(|place| {
                if let Some(ArcObject(arc)) = place
                    .as_object()
                    .and_then(|object| object.downcast_ref::<ArcObject>())
                {
                    return Ok(php_array!["place" => arc.place.as_str(), "weight" => arc.weight]);
                }
                match self.place_name(place)? {
                    Some(name) => Ok(php_array!["place" => name]),
                    None => Err(Error::logic(format!(
                        "The places of the \"{transition}\" transition of the workflow defined by \"{}\" must be \"{}\" instances, enum cases or strings, \"{}\" given.",
                        self.class,
                        WorkflowArc::CLASS,
                        place.debug_type()
                    ))),
                }
            })
            .collect()
    }

    /// The transitions a constant defines.
    fn transitions(
        &mut self,
        constant: &ConstantMetadata,
        type_: WorkflowType,
    ) -> Result<Vec<PhpArray>> {
        let classes = self.classes;
        attributes(classes, constant, Transition::CLASS)
            .map(|attribute| {
                if !matches!(constant.value, Value::String(_)) {
                    return Err(Error::logic(format!(
                        "The value of \"{}::{}\" must be a string to be used as the name of a transition, \"{}\" given.",
                        constant.class,
                        constant.name,
                        constant.value.debug_type()
                    )));
                }
                let name = text(&constant.value);
                let transition: Arc<Transition> =
                    new_instance(classes, attribute, Transition::CLASS, new_transition)?;
                let from = self.create_arcs(&transition.from, &name)?;
                let to = self.create_arcs(&transition.to, &name)?;
                if type_ == WorkflowType::StateMachine && (from.len() > 1 || to.len() > 1) {
                    return Err(Error::logic(format!(
                        "The \"{name}\" transition of the state machine defined by \"{}\" must have exactly one input and one output place; repeat the \"#[{}]\" attribute to define several transitions with the same name.",
                        self.class,
                        Transition::CLASS
                    )));
                }
                let mut config = php_array![
                    "name" => name,
                    "from" => PhpArray::list(from.into_iter().map(Value::Array)),
                    "to" => PhpArray::list(to.into_iter().map(Value::Array)),
                    "metadata" => transition.metadata.clone(),
                ];
                if let Some(guard) = &transition.guard {
                    config.insert("guard", Value::from(guard.as_str()));
                }
                Ok(config)
            })
            .collect()
    }
}

/// The places of the arcs of a transition's configuration.
fn arc_places(transition: &PhpArray) -> Vec<String> {
    ["from", "to"]
        .iter()
        .filter_map(|direction| transition.get(&Key::from(*direction))?.as_array())
        .flat_map(PhpArray::values)
        .filter_map(|arc| arc.as_array()?.get(&Key::from("place")).map(text))
        .collect()
}

impl AttributeReader {
    /// `new AttributeReader()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `read($attribute, $class, $container)`: the configuration of the
    /// workflow, keyed by its name, in the format of the
    /// `workflow.workflows` configuration, which validates it.
    ///
    /// With a container, the enums used by the definition are tracked as
    /// resources of the container.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a definition the attributes cannot make.
    #[expect(
        clippy::too_many_lines,
        clippy::unused_self,
        reason = "upstream's method, one statement per argument of the attribute"
    )]
    pub fn read(
        self,
        attribute: &AsWorkflow,
        class: &ClassMetadata,
        classes: &ClassRegistry,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<PhpArray> {
        let class_name = class.name.as_str();

        let name = attribute
            .name
            .clone()
            .unwrap_or_else(|| derive_name(class_name));
        if name.is_empty() {
            return Err(Error::logic(format!(
                "The name of the workflow defined by \"{class_name}\" cannot be empty."
            )));
        }

        let mut reading = Reading {
            classes,
            class: class_name,
            enums: Vec::new(),
        };
        // The names of the places, with the #[Place] attribute of their constant (`None` when there is none)
        let mut places: Places = Vec::new();

        if let Some(places_enum) = &attribute.places {
            if !classes.is_a(places_enum, "BackedEnum") && cases(classes, places_enum).is_empty() {
                return Err(Error::logic(format!(
                    "The \"places\" argument of \"#[{}]\" on \"{class_name}\" must be the name of a string-backed enum, \"{places_enum}\" given.",
                    AsWorkflow::CLASS
                )));
            }
            for case in cases(classes, places_enum) {
                if let Some(place) = reading.place_name(&case.value)? {
                    add_place(&mut places, &place, None);
                }
            }
        }

        let mut transitions: Vec<PhpArray> = Vec::new();
        let mut place_constants: Vec<(String, String, Arc<Place>)> = Vec::new();
        for constant in classes.reflection_constants(class) {
            transitions.extend(reading.transitions(&constant, attribute.type_)?);

            if let Some(place) = place_attribute(classes, &constant)? {
                let constant_name = format!("{}::{}", constant.class, constant.name);
                let Some(place_name) = reading.place_name(&constant.value)? else {
                    return Err(Error::logic(format!(
                        "The value of \"{constant_name}\" must be a string or a string-backed enum case to be used as the name of a place, \"{}\" given.",
                        constant.value.debug_type()
                    )));
                };
                if let Some((_, first, _)) = place_constants.iter().find(|(n, ..)| *n == place_name)
                {
                    return Err(Error::logic(format!(
                        "The place \"{place_name}\" of the workflow defined by \"{class_name}\" is defined by both \"{first}\" and \"{constant_name}\"."
                    )));
                }
                place_constants.push((place_name, constant_name, place));
            }
        }

        // Infer the places from the transitions, then add the places that no transition uses
        for place in transitions.iter().flat_map(arc_places) {
            add_place(&mut places, &place, None);
        }
        for (place_name, _, place) in &place_constants {
            add_place(&mut places, place_name, Some(place));
        }

        let enums = reading.enums;
        let mut places_config = Vec::new();
        let mut initial_places = Vec::new();
        for (place_name, constant_attribute) in &places {
            if let Some(places_enum) = &attribute.places
                && try_from(classes, places_enum, place_name).is_none()
            {
                return Err(Error::logic(format!(
                    "The place \"{place_name}\" of the workflow defined by \"{class_name}\" is not a case of \"{places_enum}\"."
                )));
            }
            let case = enums
                .iter()
                .find_map(|class| try_from(classes, class, place_name));
            let case_attribute = match &case {
                Some(case) => place_attribute(classes, case)?,
                None => None,
            };
            let metadata = [constant_attribute.as_ref(), case_attribute.as_ref()]
                .into_iter()
                .flatten()
                .map(|place| &place.metadata)
                .find(|metadata| !metadata.is_empty())
                .cloned()
                .unwrap_or_default();
            places_config.push(Value::Array(
                php_array!["name" => place_name.as_str(), "metadata" => metadata],
            ));
            if [constant_attribute.as_ref(), case_attribute.as_ref()]
                .into_iter()
                .flatten()
                .any(|place| place.initial)
            {
                initial_places.push(Value::from(place_name.as_str()));
            }
        }

        if let Some(container) = container {
            for class in &enums {
                // Changing the cases of the enums or their #[Place] attributes must invalidate the container
                container.get_reflection_class(Some(class), true)?;
            }
        }

        let config = configuration(attribute, places_config, initial_places, transitions);
        let mut workflows = PhpArray::new();
        workflows.insert(name.as_str(), Value::Array(config));
        Ok(workflows)
    }
}

/// The configuration of one workflow.
fn configuration(
    attribute: &AsWorkflow,
    places: Vec<Value>,
    initial_places: Vec<Value>,
    transitions: Vec<PhpArray>,
) -> PhpArray {
    let initial_marking = match &attribute.initial_marking {
        Value::Null => Value::Array(PhpArray::list(initial_places)),
        marking => marking.clone(),
    };
    let mut config = php_array![
        "type" => attribute.type_.value(),
        "supports" => attribute.supports.clone(),
        "initial_marking" => initial_marking,
        "metadata" => attribute.metadata.clone(),
        "audit_trail" => php_array!["enabled" => attribute.audit_trail],
        "definition_validators" => attribute.definition_validators.clone(),
        "places" => PhpArray::list(places),
        "transitions" => PhpArray::list(transitions.into_iter().map(Value::Array)),
    ];
    if let Some(strategy) = &attribute.support_strategy {
        config.insert("support_strategy", Value::from(strategy.as_str()));
    }
    if let Some(property) = &attribute.marking_property {
        config.insert(
            "marking_store",
            Value::Array(php_array!["property" => property.as_str()]),
        );
    } else if let Some(service) = &attribute.marking_store {
        config.insert(
            "marking_store",
            Value::Array(php_array!["service" => service.as_str()]),
        );
    }
    if let Some(events) = &attribute.events_to_dispatch {
        config.insert("events_to_dispatch", Value::Array(events.clone()));
    }
    config
}
