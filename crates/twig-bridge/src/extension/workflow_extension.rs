//! Port of Symfony\Bridge\Twig\Extension\WorkflowExtension.php: the
//! `workflow_*()` functions, which ask the workflow of a subject (from
//! the registry) about its transitions, marking and metadata.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/WorkflowExtension.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use symfony_workflow::metadata::MetadataSubject;
use symfony_workflow::php_object::{transition_of, transition_value};
use symfony_workflow::{Error as WorkflowError, Registry, Transition, TransitionBlockerList};
use twig::error::Error;
use twig::extension::Extension;
use twig::extension::attribute::ClassMetadata;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{TwigCallable, named_functions};

use super::attribute_declarations::{Declaration, class_metadata};
use crate::php;

/// `final class WorkflowExtension extends AbstractExtension`.
pub struct WorkflowExtension {
    workflow_registry: Arc<Registry>,
}

impl fmt::Debug for WorkflowExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkflowExtension").finish_non_exhaustive()
    }
}

/// `string|Transition|null $metadataSubject` of `getMetadata()`.
#[derive(Debug, Clone)]
pub enum MetadataSubjectArg {
    /// `null`: the workflow's metadata.
    Workflow,
    /// A place name.
    Place(String),
    /// A transition (by identity).
    Transition(Arc<Transition>),
}

impl WorkflowExtension {
    /// `Symfony\Bridge\Twig\Extension\WorkflowExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\WorkflowExtension";

    /// The Rust functions of the callables
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub fn rust_functions() -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::workflow_extension",
            crate::extension::workflow_extension,
            [
                workflow_can,
                workflow_transitions,
                workflow_transition,
                workflow_has_marked_place,
                workflow_marked_places,
                workflow_metadata,
                workflow_transition_blockers
            ]
        )
    }

    /// What the attributes of the class declare: `new
    /// AttributeExtension(WorkflowExtension::class)`.
    #[must_use]
    pub fn attributes() -> ClassMetadata {
        class_metadata(
            Self::CLASS,
            &functions(),
            &[
                ("canTransition", Declaration::Function("workflow_can")),
                (
                    "getEnabledTransitions",
                    Declaration::Function("workflow_transitions"),
                ),
                (
                    "getEnabledTransition",
                    Declaration::Function("workflow_transition"),
                ),
                (
                    "hasMarkedPlace",
                    Declaration::Function("workflow_has_marked_place"),
                ),
                (
                    "getMarkedPlaces",
                    Declaration::Function("workflow_marked_places"),
                ),
                ("getMetadata", Declaration::Function("workflow_metadata")),
                (
                    "buildTransitionBlockerList",
                    Declaration::Function("workflow_transition_blockers"),
                ),
            ],
        )
    }

    /// `new WorkflowExtension($workflowRegistry)`.
    #[must_use]
    pub const fn new(workflow_registry: Arc<Registry>) -> Self {
        Self { workflow_registry }
    }

    /// `canTransition($subject, $transitionName, $name)`: whether the
    /// transition is enabled.
    ///
    /// # Errors
    ///
    /// What the registry and the workflow throw.
    pub fn can_transition(
        &self,
        subject: &Object,
        transition_name: &str,
        name: Option<&str>,
    ) -> Result<bool, WorkflowError> {
        self.workflow_registry
            .get(subject, name)?
            .can(subject, transition_name)
    }

    /// `getEnabledTransitions($subject, $name)`: all enabled transitions.
    ///
    /// # Errors
    ///
    /// What the registry and the workflow throw.
    pub fn get_enabled_transitions(
        &self,
        subject: &Object,
        name: Option<&str>,
    ) -> Result<Vec<Arc<Transition>>, WorkflowError> {
        self.workflow_registry
            .get(subject, name)?
            .get_enabled_transitions(subject)
    }

    /// `getEnabledTransition($subject, $transition, $name)`.
    ///
    /// # Errors
    ///
    /// What the registry and the workflow throw.
    pub fn get_enabled_transition(
        &self,
        subject: &Object,
        transition: &str,
        name: Option<&str>,
    ) -> Result<Option<Arc<Transition>>, WorkflowError> {
        self.workflow_registry
            .get(subject, name)?
            .get_enabled_transition(subject, transition)
    }

    /// `hasMarkedPlace($subject, $placeName, $name)`: whether the place is
    /// marked.
    ///
    /// # Errors
    ///
    /// What the registry and the workflow throw.
    pub fn has_marked_place(
        &self,
        subject: &Object,
        place_name: &str,
        name: Option<&str>,
    ) -> Result<bool, WorkflowError> {
        Ok(self
            .workflow_registry
            .get(subject, name)?
            .get_marking(subject, &PhpArray::new())?
            .has(place_name))
    }

    /// `getMarkedPlaces($subject, $placesNameOnly, $name)`: the marked
    /// places, their names only (`array_keys()`) or with their token
    /// counts.
    ///
    /// # Errors
    ///
    /// What the registry and the workflow throw.
    pub fn get_marked_places(
        &self,
        subject: &Object,
        places_name_only: bool,
        name: Option<&str>,
    ) -> Result<PhpArray, WorkflowError> {
        let places = self
            .workflow_registry
            .get(subject, name)?
            .get_marking(subject, &PhpArray::new())?
            .get_places();

        if places_name_only {
            return Ok(PhpArray::list(
                places
                    .keys()
                    .map(php2rs_compatibility_tools::value::Key::to_value),
            ));
        }

        Ok(places)
    }

    /// `getMetadata($subject, $key, $metadataSubject, $name)`: the
    /// metadata of the workflow, of a place or of a transition.
    ///
    /// # Errors
    ///
    /// What the registry throws.
    pub fn get_metadata(
        &self,
        subject: &Object,
        key: &str,
        metadata_subject: &MetadataSubjectArg,
        name: Option<&str>,
    ) -> Result<Value, WorkflowError> {
        let metadata_subject = match metadata_subject {
            MetadataSubjectArg::Workflow => MetadataSubject::Workflow,
            MetadataSubjectArg::Place(place) => MetadataSubject::Place(place),
            MetadataSubjectArg::Transition(transition) => MetadataSubject::Transition(transition),
        };
        Ok(self
            .workflow_registry
            .get(subject, name)?
            .get_metadata_store()
            .get_metadata(key, metadata_subject))
    }

    /// `buildTransitionBlockerList($subject, $transitionName, $name)`.
    ///
    /// # Errors
    ///
    /// What the registry and the workflow throw.
    pub fn build_transition_blocker_list(
        &self,
        subject: &Object,
        transition_name: &str,
        name: Option<&str>,
    ) -> Result<TransitionBlockerList, WorkflowError> {
        let workflow = self.workflow_registry.get(subject, name)?;

        workflow.build_transition_blocker_list(subject, transition_name)
    }
}

/// `Symfony\Bridge\Twig\Extension\WorkflowExtension::`.
const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\WorkflowExtension::";

/// `getFunctions()`.
fn functions() -> Vec<TwigCallable> {
    let function = |name: &str, method: &str, rust: &str, parameters: Vec<Parameter>| {
        TwigCallable::function(name, Some(&format!("{METHOD}{method}"))).rust(
            &format!("::symfony_twig_bridge::extension::workflow_extension::{rust}"),
            parameters,
        )
    };
    let subject = || Parameter::required("subject");
    let name = || Parameter::optional_null("name");
    vec![
        function(
            "workflow_can",
            "canTransition",
            "workflow_can",
            vec![subject(), Parameter::required("transitionName"), name()],
        ),
        function(
            "workflow_transitions",
            "getEnabledTransitions",
            "workflow_transitions",
            vec![subject(), name()],
        ),
        function(
            "workflow_transition",
            "getEnabledTransition",
            "workflow_transition",
            vec![subject(), Parameter::required("transition"), name()],
        ),
        function(
            "workflow_has_marked_place",
            "hasMarkedPlace",
            "workflow_has_marked_place",
            vec![subject(), Parameter::required("placeName"), name()],
        ),
        function(
            "workflow_marked_places",
            "getMarkedPlaces",
            "workflow_marked_places",
            vec![
                subject(),
                Parameter::with_default("placesNameOnly", twig::Attr::Bool(true)),
                name(),
            ],
        ),
        function(
            "workflow_metadata",
            "getMetadata",
            "workflow_metadata",
            vec![
                subject(),
                Parameter::required("key"),
                Parameter::optional_null("metadataSubject"),
                name(),
            ],
        ),
        function(
            "workflow_transition_blockers",
            "buildTransitionBlockerList",
            "workflow_transition_blockers",
            vec![subject(), Parameter::required("transitionName"), name()],
        ),
    ]
}

impl Extension for WorkflowExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        Self::rust_functions()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// A workflow error as Twig's error (the exception the method threw).
fn workflow_error(error: &WorkflowError) -> Error {
    Error::exception(error.class_name(), error.message().as_bytes())
}

/// The arguments of a call, as the method's parameters take them.
struct Arguments<'a> {
    method: String,
    arguments: &'a [Value],
}

impl Arguments<'_> {
    fn value(&self, position: usize) -> &Value {
        self.arguments.get(position - 1).unwrap_or(&Value::Null)
    }

    /// `object $subject`.
    fn object(&self, position: usize, name: &str) -> Result<Object, Error> {
        match self.value(position) {
            Value::Object(object) => Ok(Object::clone(object)),
            other => Err(php::type_error(
                &self.method,
                position,
                name,
                "object",
                other,
            )),
        }
    }

    /// `string $name`.
    fn string(&self, position: usize, name: &str) -> Result<String, Error> {
        Ok(
            php::string(self.value(position), &self.method, position, name)?
                .to_string_lossy()
                .into_owned(),
        )
    }

    /// `?string $name = null`.
    fn optional_string(&self, position: usize, name: &str) -> Result<Option<String>, Error> {
        match self.value(position) {
            Value::Null => Ok(None),
            _ => self.string(position, name).map(Some),
        }
    }
}

/// Calls `f` with the environment's extension and the arguments of
/// `method`.
fn with_extension(
    call: &Call<'_>,
    arguments: &[Value],
    method: &str,
    f: impl FnOnce(&WorkflowExtension, &Arguments<'_>) -> R,
) -> R {
    let extension =
        crate::service::extension_of::<WorkflowExtension>(call.env, WorkflowExtension::CLASS)?;
    let extension = &*extension;
    f(
        extension,
        &Arguments {
            method: format!("{METHOD}{method}"),
            arguments,
        },
    )
}

/// The `workflow_can(subject, transitionName, name)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn workflow_can(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(call, &arguments, "canTransition", |extension, a| {
        let subject = a.object(1, "subject")?;
        let transition_name = a.string(2, "transitionName")?;
        let name = a.optional_string(3, "name")?;
        extension
            .can_transition(&subject, &transition_name, name.as_deref())
            .map(Value::Bool)
            .map_err(|e| workflow_error(&e))
    })
}

/// The `workflow_transitions(subject, name)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn workflow_transitions(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(call, &arguments, "getEnabledTransitions", |extension, a| {
        let subject = a.object(1, "subject")?;
        let name = a.optional_string(2, "name")?;
        let transitions = extension
            .get_enabled_transitions(&subject, name.as_deref())
            .map_err(|e| workflow_error(&e))?;
        Ok(Value::Array(PhpArray::list(
            transitions.iter().map(transition_value),
        )))
    })
}

/// The `workflow_transition(subject, transition, name)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn workflow_transition(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(call, &arguments, "getEnabledTransition", |extension, a| {
        let subject = a.object(1, "subject")?;
        let transition = a.string(2, "transition")?;
        let name = a.optional_string(3, "name")?;
        let transition = extension
            .get_enabled_transition(&subject, &transition, name.as_deref())
            .map_err(|e| workflow_error(&e))?;
        Ok(transition.as_ref().map_or(Value::Null, transition_value))
    })
}

/// The `workflow_has_marked_place(subject, placeName, name)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn workflow_has_marked_place(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(call, &arguments, "hasMarkedPlace", |extension, a| {
        let subject = a.object(1, "subject")?;
        let place_name = a.string(2, "placeName")?;
        let name = a.optional_string(3, "name")?;
        extension
            .has_marked_place(&subject, &place_name, name.as_deref())
            .map(Value::Bool)
            .map_err(|e| workflow_error(&e))
    })
}

/// The `workflow_marked_places(subject, placesNameOnly, name)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn workflow_marked_places(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(call, &arguments, "getMarkedPlaces", |extension, a| {
        let subject = a.object(1, "subject")?;
        let places_name_only = match arguments.get(1) {
            None => true,
            Some(value) => php::bool(value, &a.method, 2, "placesNameOnly")?,
        };
        let name = a.optional_string(3, "name")?;
        extension
            .get_marked_places(&subject, places_name_only, name.as_deref())
            .map(Value::Array)
            .map_err(|e| workflow_error(&e))
    })
}

/// The `workflow_metadata(subject, key, metadataSubject, name)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn workflow_metadata(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(call, &arguments, "getMetadata", |extension, a| {
        let subject = a.object(1, "subject")?;
        let key = a.string(2, "key")?;
        let metadata_subject = match a.value(3) {
            Value::Null => MetadataSubjectArg::Workflow,
            value @ Value::Object(_) => match transition_of(value) {
                Some(transition) => MetadataSubjectArg::Transition(transition),
                None => {
                    return Err(php::type_error(
                        &a.method,
                        3,
                        "metadataSubject",
                        "Symfony\\Component\\Workflow\\Transition|string|null",
                        value,
                    ));
                }
            },
            _ => MetadataSubjectArg::Place(a.string(3, "metadataSubject")?),
        };
        let name = a.optional_string(4, "name")?;
        extension
            .get_metadata(&subject, &key, &metadata_subject, name.as_deref())
            .map_err(|e| workflow_error(&e))
    })
}

/// The `workflow_transition_blockers(subject, transitionName, name)`
/// function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn workflow_transition_blockers(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(
        call,
        &arguments,
        "buildTransitionBlockerList",
        |extension, a| {
            let subject = a.object(1, "subject")?;
            let transition_name = a.string(2, "transitionName")?;
            let name = a.optional_string(3, "name")?;
            extension
                .build_transition_blocker_list(&subject, &transition_name, name.as_deref())
                .map(Value::new_object)
                .map_err(|e| workflow_error(&e))
        },
    )
}
