//! The run-time constructors of the workflow classes a container builds
//! (feature `dependency-injection`): what
//! `WorkflowServiceRegistrar` registers for a workflow definition
//! (`Arc`, `Transition`, `Definition`, `InMemoryMetadataStore` over an
//! `SplObjectStorage`), the definition validators and the compiler
//! passes.
//!
//! Each object is a PHP value over the Rust object: [`ServiceObject`].
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::Pass;
use symfony_dependency_injection::{Error as DiError, ErrorKind, Result as DiResult};

use super::definition_builder_object::new_definition_builder;
use super::{
    COMPILER_PASS_INTERFACE, WorkflowAttributePass, WorkflowDebugPass, WorkflowGuardListenerPass,
    WorkflowValidatorPass, attribute_reader,
};
use crate::arc::Arc as WorkflowArc;
use crate::attribute::{self, AsWorkflow, Place};
use crate::definition::{Definition, InitialPlaces};
use crate::definition_builder::DefinitionBuilder;
use crate::exception::Error;
use crate::metadata::{InMemoryMetadataStore, MetadataStoreInterface};
use crate::transition::Transition;
use crate::transition_blocker::TransitionBlocker;
use crate::validator::{DefinitionValidatorInterface, StateMachineValidator, WorkflowValidator};

/// `MetadataStoreInterface::class`.
pub const METADATA_STORE_INTERFACE: &str =
    "Symfony\\Component\\Workflow\\Metadata\\MetadataStoreInterface";
/// `DefinitionValidatorInterface::class`.
pub const DEFINITION_VALIDATOR_INTERFACE: &str =
    "Symfony\\Component\\Workflow\\Validator\\DefinitionValidatorInterface";
/// `WorkflowValidator::class`.
pub const WORKFLOW_VALIDATOR: &str = "Symfony\\Component\\Workflow\\Validator\\WorkflowValidator";
/// `StateMachineValidator::class`.
pub const STATE_MACHINE_VALIDATOR: &str =
    "Symfony\\Component\\Workflow\\Validator\\StateMachineValidator";
/// `\SplObjectStorage`.
const SPL_OBJECT_STORAGE: &str = "SplObjectStorage";

/// `AsEventListener::class`.
pub(super) const AS_EVENT_LISTENER: &str =
    symfony_event_dispatcher::attribute::AsEventListener::CLASS;
/// `BuildEventNameTrait::class`.
pub(super) const BUILD_EVENT_NAME_TRAIT: &str =
    "Symfony\\Component\\Workflow\\Attribute\\BuildEventNameTrait";
/// `WorkflowTrait::class`.
pub(super) const WORKFLOW_TRAIT: &str = "Symfony\\Component\\Workflow\\WorkflowTrait";

const METADATA_STORE_INTERFACES: &[&str] = &[METADATA_STORE_INTERFACE];
const DEFINITION_VALIDATOR_INTERFACES: &[&str] = &[DEFINITION_VALIDATOR_INTERFACE];

/// The code of the methods: the object, the name of the method and its
/// arguments.
type Call<T> = fn(&Arc<T>, &str, &[Value]) -> Result<Value, Thrown>;

/// The methods of an object that PHP code can call by name.
pub(crate) struct Methods<T: ?Sized> {
    pub(crate) names: &'static [&'static str],
    /// Calls the method, which is one of `names`.
    pub(crate) call: Call<T>,
}

/// A workflow object as a PHP object of its class.
pub struct ServiceObject<T: ?Sized + Send + Sync + 'static> {
    class: String,
    interfaces: &'static [&'static str],
    inner: Arc<T>,
    methods: Option<Methods<T>>,
}

impl<T: ?Sized + Send + Sync + 'static> fmt::Debug for ServiceObject<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl<T: ?Sized + Send + Sync + 'static> ServiceObject<T> {
    /// The object `inner` of class `class` (which implements
    /// `interfaces`), as a value.
    pub fn value(
        class: impl Into<String>,
        interfaces: &'static [&'static str],
        inner: Arc<T>,
    ) -> Value {
        Value::new_object(Self {
            class: class.into(),
            interfaces,
            inner,
            methods: None,
        })
    }

    /// [`Self::value`] with methods.
    pub(crate) fn with_methods(
        class: impl Into<String>,
        interfaces: &'static [&'static str],
        inner: Arc<T>,
        methods: Methods<T>,
    ) -> Value {
        Value::new_object(Self {
            class: class.into(),
            interfaces,
            inner,
            methods: Some(methods),
        })
    }

    /// The object a value of this kind holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<T>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.inner))
    }
}

impl<T: ?Sized + Send + Sync + 'static> PhpObject for ServiceObject<T> {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || self
                .interfaces
                .iter()
                .any(|interface| interface.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        let names = self.methods.as_ref().map_or(&[][..], |m| m.names);
        names.iter().map(|&name| name.to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let methods = self.methods.as_ref()?;
        let name = methods
            .names
            .iter()
            .find(|known| known.eq_ignore_ascii_case(name))?;
        Some((methods.call)(&self.inner, name, arguments))
    }
}

/// `new Arc($place, $weight)`: its public properties are what
/// `Transition` reads.
#[derive(Debug)]
pub struct ArcObject(pub WorkflowArc);

impl PhpObject for ArcObject {
    fn class(&self) -> &str {
        WorkflowArc::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("place", Value::from(self.0.place.as_str()));
        properties.insert("weight", Value::Int(self.0.weight));
        properties
    }
}

/// A `\SplObjectStorage`: its objects and their data, in order.
#[derive(Debug, Default)]
pub struct SplObjectStorageObject {
    entries: Mutex<Vec<(Value, Value)>>,
}

impl SplObjectStorageObject {
    /// The objects and their data.
    pub fn entries(&self) -> Vec<(Value, Value)> {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `offsetSet($object, $info)` (also `attach()`).
    fn offset_set(&self, arguments: &[Value]) -> Result<Value, Thrown> {
        let object = arguments.first().cloned().unwrap_or_default();
        let Value::Object(handle) = &object else {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "SplObjectStorage::offsetSet(): Argument #1 ($object) must be of type object, {} given",
                    object.debug_type()
                ),
                0,
            ));
        };
        let info = arguments.get(1).cloned().unwrap_or_default();
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        match entries.iter_mut().find(|(o, _)| {
            o.as_object().is_some_and(|existing| {
                std::ptr::addr_eq(Arc::as_ptr(existing), Arc::as_ptr(handle))
            })
        }) {
            Some(entry) => entry.1 = info,
            None => entries.push((object, info)),
        }
        Ok(Value::Null)
    }
}

impl PhpObject for SplObjectStorageObject {
    fn class(&self) -> &str {
        SPL_OBJECT_STORAGE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            SPL_OBJECT_STORAGE,
            "Countable",
            "Iterator",
            "Traversable",
            "Serializable",
            "ArrayAccess",
            "SeekableIterator",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["offsetSet".to_owned(), "attach".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("offsetSet") || name.eq_ignore_ascii_case("attach") {
            return Some(self.offset_set(arguments));
        }
        None
    }
}

/// The `Definition` a value holds.
pub fn definition_of(value: &Value) -> Option<Arc<Definition>> {
    ServiceObject::<Definition>::of(value)
}

/// The `Transition` a value holds.
pub fn transition_of(value: &Value) -> Option<Arc<Transition>> {
    ServiceObject::<Transition>::of(value)
}

/// The metadata store a value holds.
pub fn metadata_store_of(value: &Value) -> Option<Arc<dyn MetadataStoreInterface>> {
    ServiceObject::<dyn MetadataStoreInterface>::of(value)
}

/// The definition validator a value holds.
pub fn definition_validator_of(value: &Value) -> Option<Arc<dyn DefinitionValidatorInterface>> {
    ServiceObject::<dyn DefinitionValidatorInterface>::of(value)
}

/// The definition validator `validator` of class `class`, as a value
/// (for a validator class declared outside this crate).
pub fn definition_validator_value(
    class: impl Into<String>,
    validator: Arc<dyn DefinitionValidatorInterface>,
) -> Value {
    ServiceObject::value(class, DEFINITION_VALIDATOR_INTERFACES, validator)
}

/// A container error of a workflow exception.
pub(crate) fn to_container(error: &Error) -> DiError {
    DiError::new(
        ErrorKind::Other(error.class_name().to_owned()),
        error.message().to_owned(),
    )
}

/// The constructor argument at `position` (or named `name`), `null`
/// when it is not given.
pub(crate) fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .or_else(|| arguments.get(&Key::from(format!("${name}").as_str())))
        .cloned()
        .unwrap_or_default()
}

/// PHP's `TypeError` for argument `position` (from 0) of `method`.
pub(crate) fn type_error(
    method: &str,
    position: i64,
    name: &str,
    expected: &str,
    given: &Value,
) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{method}(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// A PHP string's text (`string` parameters coerce scalars).
pub(crate) fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// An `array` argument.
fn array_argument(
    arguments: &PhpArray,
    (method, position, name): (&str, i64, &str),
    default: Option<PhpArray>,
) -> DiResult<PhpArray> {
    match argument(arguments, position, name) {
        Value::Array(array) => Ok(array),
        Value::Null if default.is_some() => Ok(default.unwrap_or_default()),
        other => Err(type_error(method, position, name, "array", &other)),
    }
}

/// Gives `class` the constructor `constructor`, keeping the metadata the
/// registry already has for it.
pub(crate) fn add(
    registry: &mut ClassRegistry,
    class: &str,
    interfaces: &[&str],
    constructor: impl Fn(&PhpArray) -> DiResult<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(
            || ClassMetadata::class(class).with_interfaces(interfaces),
            |c| (*c).clone(),
        )
        .with_constructor(constructor);
    registry.add_class(metadata);
}

const ARC_CONSTRUCT: &str = "Symfony\\Component\\Workflow\\Arc::__construct";
const DEFINITION_CONSTRUCT: &str = "Symfony\\Component\\Workflow\\Definition::__construct";
const METADATA_STORE_CONSTRUCT: &str =
    "Symfony\\Component\\Workflow\\Metadata\\InMemoryMetadataStore::__construct";

/// `new Arc($place, $weight = 1)`.
fn new_arc(arguments: &PhpArray) -> DiResult<Value> {
    let place = argument(arguments, 0, "place");
    let weight = match argument(arguments, 1, "weight") {
        Value::Null => 1,
        Value::Int(weight) => weight,
        other => return Err(type_error(ARC_CONSTRUCT, 1, "weight", "int", &other)),
    };
    let arc = WorkflowArc::new(text(&place), weight).map_err(|e| to_container(&e))?;
    Ok(Value::new_object(ArcObject(arc)))
}

/// `new Transition($name, $froms, $tos)`.
fn new_transition(arguments: &PhpArray) -> DiResult<Value> {
    let name = argument(arguments, 0, "name");
    let transition = Transition::from_values(
        text(&name),
        &argument(arguments, 1, "froms"),
        &argument(arguments, 2, "tos"),
    )
    .map_err(|e| to_container(&e))?;
    Ok(ServiceObject::value(
        Transition::CLASS,
        &[],
        Arc::new(transition),
    ))
}

/// `new Definition($places, $transitions, $initialPlaces = null,
/// $metadataStore = null)`.
fn new_definition(arguments: &PhpArray) -> DiResult<Value> {
    let places = array_argument(arguments, (DEFINITION_CONSTRUCT, 0, "places"), None)?;
    let transitions = array_argument(arguments, (DEFINITION_CONSTRUCT, 1, "transitions"), None)?
        .values()
        .map(|transition| {
            transition_of(transition).ok_or_else(|| {
                type_error(
                    "Symfony\\Component\\Workflow\\Definition::addTransition",
                    0,
                    "transition",
                    Transition::CLASS,
                    transition,
                )
            })
        })
        .collect::<DiResult<Vec<_>>>()?;
    let initial_places = match argument(arguments, 2, "initialPlaces") {
        Value::Null => InitialPlaces::None,
        Value::Array(places) => InitialPlaces::Many(places.values().map(text).collect()),
        place @ (Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_)) => {
            InitialPlaces::One(text(&place))
        }
        other => {
            return Err(type_error(
                DEFINITION_CONSTRUCT,
                2,
                "initialPlaces",
                "array|string|null",
                &other,
            ));
        }
    };
    let metadata_store = match argument(arguments, 3, "metadataStore") {
        Value::Null => None,
        store => Some(metadata_store_of(&store).ok_or_else(|| {
            type_error(
                DEFINITION_CONSTRUCT,
                3,
                "metadataStore",
                &format!("?{METADATA_STORE_INTERFACE}"),
                &store,
            )
        })?),
    };
    let places: Vec<String> = places.values().map(text).collect();
    let definition = Definition::new(places, transitions, initial_places, metadata_store)
        .map_err(|e| to_container(&e))?;
    Ok(ServiceObject::value(
        Definition::CLASS,
        &[],
        Arc::new(definition),
    ))
}

/// `new TransitionBlocker($message, $code, $parameters = [])`.
fn new_transition_blocker(arguments: &PhpArray) -> DiResult<Value> {
    const CONSTRUCT: &str = "Symfony\\Component\\Workflow\\TransitionBlocker::__construct";
    let parameters = array_argument(
        arguments,
        (CONSTRUCT, 2, "parameters"),
        Some(PhpArray::new()),
    )?;
    Ok(Value::new_object(TransitionBlocker::with_parameters(
        text(&argument(arguments, 0, "message")),
        text(&argument(arguments, 1, "code")),
        &parameters,
    )))
}

/// `new InMemoryMetadataStore($workflowMetadata = [], $placesMetadata =
/// [], $transitionsMetadata = null)`.
fn new_metadata_store(arguments: &PhpArray) -> DiResult<Value> {
    let workflow = array_argument(
        arguments,
        (METADATA_STORE_CONSTRUCT, 0, "workflowMetadata"),
        Some(PhpArray::new()),
    )?;
    let places = array_argument(
        arguments,
        (METADATA_STORE_CONSTRUCT, 1, "placesMetadata"),
        Some(PhpArray::new()),
    )?;
    let transitions = match argument(arguments, 2, "transitionsMetadata") {
        Value::Null => Vec::new(),
        storage => {
            let entries = storage
                .as_object()
                .and_then(|o| o.downcast_ref::<SplObjectStorageObject>())
                .map(SplObjectStorageObject::entries)
                .ok_or_else(|| {
                    type_error(
                        METADATA_STORE_CONSTRUCT,
                        2,
                        "transitionsMetadata",
                        "?SplObjectStorage",
                        &storage,
                    )
                })?;
            // Only transitions are looked up; other objects never match.
            entries
                .iter()
                .filter_map(|(object, info)| {
                    let metadata = match info {
                        Value::Array(metadata) => metadata.clone(),
                        _ => PhpArray::new(),
                    };
                    transition_of(object).map(|t| (t, metadata))
                })
                .collect()
        }
    };
    let store: Arc<dyn MetadataStoreInterface> =
        Arc::new(InMemoryMetadataStore::new(workflow, places, transitions));
    Ok(ServiceObject::value(
        InMemoryMetadataStore::CLASS,
        METADATA_STORE_INTERFACES,
        store,
    ))
}

/// Declares to `registry` the workflow classes a container build uses:
/// the compiler passes (whose constructors give the passes), the classes
/// of a workflow definition and the definition validators. The classes
/// keep the metadata the registry already has for them.
pub fn register_classes(registry: &mut ClassRegistry) {
    #[cfg(feature = "data-collector")]
    crate::data_collector::services::register_classes(registry);
    super::workflow_services::register_classes(registry);
    for interface in [
        COMPILER_PASS_INTERFACE,
        METADATA_STORE_INTERFACE,
        DEFINITION_VALIDATOR_INTERFACE,
    ] {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
    // the classes that say if a component is installed
    let mut installed = vec!["Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage"];
    if cfg!(feature = "security") {
        installed.push("Symfony\\Component\\Security\\Core\\AuthenticationEvents");
    }
    for class in installed {
        if registry.class(class).is_none() {
            registry.add_class(ClassMetadata::class(class));
        }
    }
    let passes = &[COMPILER_PASS_INTERFACE];
    add(registry, WorkflowAttributePass::CLASS, passes, |_| {
        Ok(Pass::new(WorkflowAttributePass::new()).to_value())
    });
    add(registry, WorkflowGuardListenerPass::CLASS, passes, |_| {
        Ok(Pass::new(WorkflowGuardListenerPass::new()).to_value())
    });
    add(registry, WorkflowValidatorPass::CLASS, passes, |_| {
        Ok(Pass::new(WorkflowValidatorPass::new()).to_value())
    });
    add(registry, WorkflowDebugPass::CLASS, passes, |_| {
        Ok(Pass::new(WorkflowDebugPass::new()).to_value())
    });

    add(
        registry,
        AsWorkflow::CLASS,
        &[],
        attribute_reader::new_as_workflow,
    );
    add(registry, Place::CLASS, &[], attribute_reader::new_place);
    add(
        registry,
        attribute::Transition::CLASS,
        &[],
        attribute_reader::new_transition,
    );

    add(registry, WorkflowArc::CLASS, &[], new_arc);
    add(registry, Transition::CLASS, &[], new_transition);
    add(registry, Definition::CLASS, &[], new_definition);
    add(
        registry,
        DefinitionBuilder::CLASS,
        &[],
        new_definition_builder,
    );
    add(
        registry,
        TransitionBlocker::CLASS,
        &[],
        new_transition_blocker,
    );
    add(
        registry,
        InMemoryMetadataStore::CLASS,
        METADATA_STORE_INTERFACES,
        new_metadata_store,
    );
    if registry
        .class(SPL_OBJECT_STORAGE)
        .and_then(|c| c.constructor.clone())
        .is_none()
    {
        add(registry, SPL_OBJECT_STORAGE, &[], |_| {
            Ok(Value::new_object(SplObjectStorageObject::default()))
        });
    }

    add(
        registry,
        WORKFLOW_VALIDATOR,
        DEFINITION_VALIDATOR_INTERFACES,
        |arguments| {
            let single_place = argument(arguments, 0, "singlePlace").is_truthy();
            Ok(definition_validator_value(
                WORKFLOW_VALIDATOR,
                Arc::new(WorkflowValidator::new(single_place)),
            ))
        },
    );
    add(
        registry,
        STATE_MACHINE_VALIDATOR,
        DEFINITION_VALIDATOR_INTERFACES,
        |_| {
            Ok(definition_validator_value(
                STATE_MACHINE_VALIDATOR,
                Arc::new(StateMachineValidator),
            ))
        },
    );
}
