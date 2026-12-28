//! Port of the Attribute namespace of symfony/workflow.
//!
//! - The `#[As*Listener]` attributes, each an `AsEventListener` whose
//!   event name is built from a workflow and a transition or place
//!   (BuildEventNameTrait.php). The seven classes are one Rust type with
//!   a [`Kind`].
//! - `#[AsWorkflow]`, `#[Place]` and `#[Transition]`: a workflow defined
//!   by a class. Their constructors put the description in the metadata
//!   (BuildMetadataTrait.php); PHP's named arguments are the fields of an
//!   `Arguments` struct.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Attribute/AsAnnounceListener.php Attribute/AsCompletedListener.php Attribute/AsEnterListener.php Attribute/AsEnteredListener.php Attribute/AsGuardListener.php Attribute/AsLeaveListener.php Attribute/AsTransitionListener.php Attribute/BuildEventNameTrait.php Attribute/AsWorkflow.php Attribute/BuildMetadataTrait.php Attribute/Place.php Attribute/Transition.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::exception::{Error, Result};
use crate::workflow_type::WorkflowType;

/// Which `#[As*Listener]` attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Announce,
    Completed,
    Enter,
    Entered,
    Guard,
    Leave,
    Transition,
}

impl Kind {
    pub const ALL: [Self; 7] = [
        Self::Announce,
        Self::Completed,
        Self::Enter,
        Self::Entered,
        Self::Guard,
        Self::Leave,
        Self::Transition,
    ];

    /// The attribute's PHP class.
    pub fn class(self) -> &'static str {
        match self {
            Self::Announce => "Symfony\\Component\\Workflow\\Attribute\\AsAnnounceListener",
            Self::Completed => "Symfony\\Component\\Workflow\\Attribute\\AsCompletedListener",
            Self::Enter => "Symfony\\Component\\Workflow\\Attribute\\AsEnterListener",
            Self::Entered => "Symfony\\Component\\Workflow\\Attribute\\AsEnteredListener",
            Self::Guard => "Symfony\\Component\\Workflow\\Attribute\\AsGuardListener",
            Self::Leave => "Symfony\\Component\\Workflow\\Attribute\\AsLeaveListener",
            Self::Transition => "Symfony\\Component\\Workflow\\Attribute\\AsTransitionListener",
        }
    }

    /// The keyword of the event name.
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Announce => "announce",
            Self::Completed => "completed",
            Self::Enter => "enter",
            Self::Entered => "entered",
            Self::Guard => "guard",
            Self::Leave => "leave",
            Self::Transition => "transition",
        }
    }
}

/// An `#[As*Listener]` attribute. Only the event depends on the arguments
/// `$workflow` and `$transition` (or `$place`): the others are the
/// properties of `AsEventListener`, set with the struct update syntax.
#[derive(Debug, Clone, PartialEq)]
pub struct AsListener {
    pub kind: Kind,
    /// `AsEventListener::$event`.
    pub event: String,
    /// The method to run when the listened event is triggered.
    pub method: Option<String>,
    /// The priority of this listener; `None` lets `before` and `after`
    /// decide it, else they only reorder within that priority.
    pub priority: Option<i64>,
    /// The service id of the event dispatcher to listen to.
    pub dispatcher: Option<String>,
    /// Listeners this one runs before, as service ids, classes or
    /// `service::method`: a string, an array or null.
    pub before: Value,
    /// Listeners this one runs after, in the same forms.
    pub after: Value,
}

impl AsListener {
    /// `new As*Listener($workflow, $transitionOrPlace)`. Without a
    /// workflow, a transition or place takes the workflow of the class
    /// when it uses the `AsWorkflow` attribute.
    #[must_use]
    pub fn new(kind: Kind, workflow: Option<&str>, node: Option<&str>) -> Self {
        Self {
            kind,
            event: build_event_name(kind, workflow, node),
            method: None,
            priority: None,
            dispatcher: None,
            before: Value::Null,
            after: Value::Null,
        }
    }
}

/// `buildEventName($keyword, $argument, $workflow, $node)`.
fn build_event_name(kind: Kind, workflow: Option<&str>, node: Option<&str>) -> String {
    let keyword = kind.keyword();
    let workflow = match (workflow, node) {
        (None, None) => return format!("workflow.{keyword}"),
        // The name of the workflow is resolved when the container is compiled, from the AsWorkflow attribute of the class of the listener
        (None, Some(_)) => AsWorkflow::NAME_PLACEHOLDER,
        (Some(workflow), _) => workflow,
    };
    match node {
        None => format!("workflow.{workflow}.{keyword}"),
        Some(node) => format!("workflow.{workflow}.{keyword}.{node}"),
    }
}

/// `buildMetadata($metadata, $description)`: stores the description under
/// the `description` key of the metadata, where the dumpers read it.
fn build_metadata(
    class: &str,
    metadata: PhpArray,
    description: Option<String>,
) -> Result<PhpArray> {
    let Some(description) = description else {
        return Ok(metadata);
    };
    if metadata.contains_key(&Key::from("description")) {
        return Err(Error::logic(format!(
            "The \"description\" argument of \"#[{class}]\" cannot be used together with a \"description\" key in its \"metadata\" argument."
        )));
    }
    // `[...$metadata, 'description' => $description]` renumbers the
    // integer keys.
    let mut position = 0;
    let mut built = PhpArray::new();
    for (key, value) in metadata.iter() {
        match key {
            Key::Int(_) => {
                built.insert(Key::Int(position), value.clone());
                position += 1;
            }
            Key::Str(_) => built.insert(key.clone(), value.clone()),
        }
    }
    built.insert("description", Value::from(description));
    Ok(built)
}

/// `#[AsWorkflow]`: defines a workflow or a state machine from a class.
///
/// The transitions are defined with the [`Transition`] attribute on the
/// constants of the class. The places are inferred from the transitions,
/// and the [`Place`] attribute defines places without transitions or the
/// metadata of places. The class is a regular service; when it uses the
/// [`crate::workflow_trait::WorkflowTrait`], it exposes the methods of the
/// workflow.
#[derive(Debug, Clone, PartialEq)]
pub struct AsWorkflow {
    pub name: Option<String>,
    pub type_: WorkflowType,
    pub supports: Value,
    pub support_strategy: Option<String>,
    pub initial_marking: Value,
    pub marking_property: Option<String>,
    pub marking_store: Option<String>,
    /// The metadata of the workflow, including its description.
    pub metadata: PhpArray,
    pub audit_trail: bool,
    pub events_to_dispatch: Option<PhpArray>,
    pub definition_validators: PhpArray,
    pub places: Option<String>,
}

/// The arguments of [`AsWorkflow::new`].
#[derive(Debug, Clone, PartialEq)]
pub struct AsWorkflowArguments {
    /// The name of the workflow; defaults to the `snake_cased` short name
    /// of the class, without its `Workflow` or `StateMachine` suffix.
    pub name: Option<String>,
    /// Whether the subject can be in a single place (state machine) or in
    /// many places at the same time (workflow).
    pub type_: WorkflowType,
    /// The classes or interfaces of the subjects supported by the
    /// workflow (a string or a list).
    pub supports: Value,
    /// The id of a `WorkflowSupportStrategyInterface` service; cannot be
    /// used with `supports`.
    pub support_strategy: Option<String>,
    /// The initial place(s) of the subjects: a backed enum case, a string,
    /// a list of them, or null.
    pub initial_marking: Value,
    /// The property or method of the subjects storing their marking, read
    /// by a `MethodMarkingStore`; defaults to `marking`.
    pub marking_property: Option<String>,
    /// The id of a `MarkingStoreInterface` service; cannot be used with
    /// `marking_property`.
    pub marking_store: Option<String>,
    /// The description of the workflow, stored under the `description` key
    /// of its metadata.
    pub description: Option<String>,
    /// The metadata of the workflow.
    pub metadata: PhpArray,
    /// Whether to log the transitions.
    pub audit_trail: bool,
    /// The events to dispatch, or the events not to dispatch when prefixed
    /// with `!`; all the events by default.
    pub events_to_dispatch: Option<PhpArray>,
    /// The validators of the definition, in addition to the one of the
    /// type.
    pub definition_validators: PhpArray,
    /// The string-backed enum that lists the places of the workflow: each
    /// case is a place, and each place must be a case.
    pub places: Option<String>,
}

impl Default for AsWorkflowArguments {
    fn default() -> Self {
        Self {
            name: None,
            type_: WorkflowType::StateMachine,
            supports: Value::Array(PhpArray::new()),
            support_strategy: None,
            initial_marking: Value::Null,
            marking_property: None,
            marking_store: None,
            description: None,
            metadata: PhpArray::new(),
            audit_trail: false,
            events_to_dispatch: None,
            definition_validators: PhpArray::new(),
            places: None,
        }
    }
}

impl AsWorkflow {
    /// `AsWorkflow::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Attribute\\AsWorkflow";

    /// `AsWorkflow::NAME_PLACEHOLDER` (`@internal`): stands for the name
    /// of the workflow in the events listened to by the listeners of a
    /// class using this attribute, until it is resolved when the container
    /// is compiled.
    pub const NAME_PLACEHOLDER: &'static str = "@self";

    /// `new AsWorkflow(...)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for arguments that cannot be used together.
    pub fn new(arguments: AsWorkflowArguments) -> Result<Self> {
        if arguments.supports.is_truthy() && arguments.support_strategy.is_some() {
            return Err(Error::logic(format!(
                "The \"supports\" and \"supportStrategy\" arguments of \"#[{}]\" cannot be used together.",
                Self::CLASS
            )));
        }
        if arguments.marking_property.is_some() && arguments.marking_store.is_some() {
            return Err(Error::logic(format!(
                "The \"markingProperty\" and \"markingStore\" arguments of \"#[{}]\" cannot be used together.",
                Self::CLASS
            )));
        }
        Ok(Self {
            name: arguments.name,
            type_: arguments.type_,
            supports: arguments.supports,
            support_strategy: arguments.support_strategy,
            initial_marking: arguments.initial_marking,
            marking_property: arguments.marking_property,
            marking_store: arguments.marking_store,
            metadata: build_metadata(Self::CLASS, arguments.metadata, arguments.description)?,
            audit_trail: arguments.audit_trail,
            events_to_dispatch: arguments.events_to_dispatch,
            definition_validators: arguments.definition_validators,
            places: arguments.places,
        })
    }
}

/// `#[Place]`: a place of a workflow defined with [`AsWorkflow`].
///
/// It is used on the constants of the class, whose values are the names of
/// the places, to define places without transitions or to attach a
/// description or metadata to places, and on the cases of the
/// string-backed enums used as places.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Place {
    /// The metadata of the place, including its description.
    pub metadata: PhpArray,
    /// Whether the place is part of the initial marking of the workflows
    /// that use it, unless they define their initial marking.
    pub initial: bool,
}

impl Place {
    /// `Place::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Attribute\\Place";

    /// `new Place($description, $metadata, $initial)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a description given twice.
    pub fn new(description: Option<&str>, metadata: PhpArray, initial: bool) -> Result<Self> {
        Ok(Self {
            metadata: build_metadata(Self::CLASS, metadata, description.map(str::to_owned))?,
            initial,
        })
    }
}

/// `#[Transition]`: a transition of a workflow defined with
/// [`AsWorkflow`], on a constant whose value is its name. A constant with
/// several of them defines several transitions with the same name.
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    /// The input place(s): a backed enum case, an `Arc` (to set a weight),
    /// a string, or a list of them.
    pub from: Value,
    /// The output place(s), in the same forms.
    pub to: Value,
    /// An expression that must be true to enable the transition.
    pub guard: Option<String>,
    /// The metadata of the transition, including its description.
    pub metadata: PhpArray,
}

impl Transition {
    /// `Transition::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Attribute\\Transition";

    /// `new Transition($from, $to, $description, $guard, $metadata)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a description given twice.
    pub fn new(
        from: impl Into<Value>,
        to: impl Into<Value>,
        description: Option<&str>,
        guard: Option<&str>,
        metadata: PhpArray,
    ) -> Result<Self> {
        Ok(Self {
            from: from.into(),
            to: to.into(),
            guard: guard.map(str::to_owned),
            metadata: build_metadata(Self::CLASS, metadata, description.map(str::to_owned))?,
        })
    }
}
