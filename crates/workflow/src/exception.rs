//! Port of the Exception namespace of symfony/workflow: one [`Error`] type
//! whose [`Class`] names the PHP exception class.
//!
//! A `TransitionException` (`NotEnabledTransitionException`,
//! `UndefinedTransitionException`) carries its subject, transition name,
//! workflow and context, and the first one its blocker list.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/InvalidDefinitionException.php Exception/LogicException.php Exception/NotEnabledTransitionException.php Exception/RuntimeException.php Exception/TransitionException.php Exception/UndefinedTransitionException.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown};
use symfony_event_dispatcher_contracts::Throwable;

use crate::transition_blocker_list::TransitionBlockerList;
use crate::workflow_interface::WorkflowInterface;

/// The PHP class of an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `Symfony\Component\Workflow\Exception\InvalidArgumentException`.
    InvalidArgument,
    /// `Symfony\Component\Workflow\Exception\LogicException`.
    Logic,
    /// `Symfony\Component\Workflow\Exception\InvalidDefinitionException`.
    InvalidDefinition,
    /// `Symfony\Component\Workflow\Exception\RuntimeException`.
    Runtime,
    /// `Symfony\Component\Workflow\Exception\NotEnabledTransitionException`.
    NotEnabledTransition,
    /// `Symfony\Component\Workflow\Exception\UndefinedTransitionException`.
    UndefinedTransition,
    /// PHP's own `\InvalidArgumentException` (`Arc`, `Marking`).
    SplInvalidArgument,
    /// PHP's `\TypeError` (`Transition` with an arc of another type).
    TypeError,
    /// A PHP throwable that the subject's code threw (see
    /// [`Error::thrown`]).
    Thrown,
    /// What an event listener threw (see [`Error::listener`]).
    Listener,
}

impl Class {
    /// The PHP class name. For [`Class::Thrown`] and [`Class::Listener`]
    /// use [`Error::class_name`].
    pub fn name(self) -> &'static str {
        match self {
            Self::InvalidArgument => {
                "Symfony\\Component\\Workflow\\Exception\\InvalidArgumentException"
            }
            Self::Logic => "Symfony\\Component\\Workflow\\Exception\\LogicException",
            Self::InvalidDefinition => {
                "Symfony\\Component\\Workflow\\Exception\\InvalidDefinitionException"
            }
            Self::Runtime => "Symfony\\Component\\Workflow\\Exception\\RuntimeException",
            Self::NotEnabledTransition => {
                "Symfony\\Component\\Workflow\\Exception\\NotEnabledTransitionException"
            }
            Self::UndefinedTransition => {
                "Symfony\\Component\\Workflow\\Exception\\UndefinedTransitionException"
            }
            Self::SplInvalidArgument => "InvalidArgumentException",
            Self::TypeError => "TypeError",
            Self::Thrown | Self::Listener => "Throwable",
        }
    }

    /// The class, its parents and its interfaces.
    pub(crate) fn ancestry(self) -> &'static [&'static str] {
        const INTERFACE: &str = "Symfony\\Component\\Workflow\\Exception\\ExceptionInterface";
        const LOGIC: &str = "Symfony\\Component\\Workflow\\Exception\\LogicException";
        const TRANSITION: &str = "Symfony\\Component\\Workflow\\Exception\\TransitionException";
        match self {
            Self::InvalidArgument => &[
                INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Logic => &[INTERFACE, "LogicException", "Exception", "Throwable"],
            Self::InvalidDefinition => {
                &[INTERFACE, LOGIC, "LogicException", "Exception", "Throwable"]
            }
            Self::Runtime => &[INTERFACE, "RuntimeException", "Exception", "Throwable"],
            Self::NotEnabledTransition | Self::UndefinedTransition => &[
                INTERFACE,
                TRANSITION,
                LOGIC,
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::SplInvalidArgument => &["LogicException", "Exception", "Throwable"],
            Self::TypeError => &["Error", "Throwable"],
            Self::Thrown | Self::Listener => &["Throwable"],
        }
    }
}

/// What a `TransitionException` holds besides its message.
#[derive(Clone)]
pub struct TransitionData {
    pub subject: Object,
    pub transition_name: String,
    pub workflow: Arc<dyn WorkflowInterface>,
    pub context: PhpArray,
    /// `NotEnabledTransitionException::getTransitionBlockerList()`.
    pub blockers: Option<TransitionBlockerList>,
}

/// A symfony/workflow exception, or a PHP throwable passed through.
pub struct Error {
    class: Class,
    message: String,
    transition: Option<Box<TransitionData>>,
    thrown: Option<Box<Thrown>>,
    listener: Option<Throwable>,
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            transition: None,
            thrown: None,
            listener: None,
        }
    }

    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(Class::Logic, message)
    }

    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(Class::InvalidArgument, message)
    }

    pub fn invalid_definition(message: impl Into<String>) -> Self {
        Self::new(Class::InvalidDefinition, message)
    }

    /// PHP's `\InvalidArgumentException`.
    pub fn spl_invalid_argument(message: impl Into<String>) -> Self {
        Self::new(Class::SplInvalidArgument, message)
    }

    /// `new UndefinedTransitionException($subject, $transitionName,
    /// $workflow, $context)`.
    pub fn undefined_transition(
        subject: &Object,
        transition_name: &str,
        workflow: Arc<dyn WorkflowInterface>,
        context: PhpArray,
    ) -> Self {
        let message = format!(
            "Transition \"{transition_name}\" is not defined for workflow \"{}\".",
            workflow.get_name()
        );
        Self::transition(
            Class::UndefinedTransition,
            message,
            TransitionData {
                subject: subject.clone(),
                transition_name: transition_name.to_owned(),
                workflow,
                context,
                blockers: None,
            },
        )
    }

    /// `new NotEnabledTransitionException($subject, $transitionName,
    /// $workflow, $transitionBlockerList, $context)`.
    pub fn not_enabled_transition(
        subject: &Object,
        transition_name: &str,
        workflow: Arc<dyn WorkflowInterface>,
        blockers: TransitionBlockerList,
        context: PhpArray,
    ) -> Self {
        let message = format!(
            "Cannot apply transition \"{transition_name}\" on workflow \"{}\".",
            workflow.get_name()
        );
        Self::transition(
            Class::NotEnabledTransition,
            message,
            TransitionData {
                subject: subject.clone(),
                transition_name: transition_name.to_owned(),
                workflow,
                context,
                blockers: Some(blockers),
            },
        )
    }

    fn transition(class: Class, message: String, data: TransitionData) -> Self {
        let mut error = Self::new(class, message);
        error.transition = Some(Box::new(data));
        error
    }

    /// A PHP throwable from the subject's methods or properties.
    pub fn thrown(thrown: Thrown) -> Self {
        let mut error = Self::new(Class::Thrown, thrown.message.to_string_lossy());
        error.thrown = Some(Box::new(thrown));
        error
    }

    /// What a listener threw. A workflow error thrown by a nested call
    /// comes back unchanged.
    pub fn listener(throwable: Throwable) -> Self {
        match throwable.downcast::<Self>() {
            Ok(error) => *error,
            Err(throwable) => {
                let mut error = Self::new(Class::Listener, throwable.to_string());
                error.listener = Some(throwable);
                error
            }
        }
    }

    pub fn class(&self) -> Class {
        self.class
    }

    /// The PHP class name, a thrown one's included.
    pub fn class_name(&self) -> &str {
        match &self.thrown {
            Some(thrown) => &thrown.class,
            None => self.class.name(),
        }
    }

    /// `$e instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if let Some(thrown) = &self.thrown {
            return thrown.class == class || class == "Throwable";
        }
        self.class.name() == class || self.class.ancestry().contains(&class)
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// The exception as PHP code gets it: what a listener or the subject
    /// threw stays the same.
    #[must_use]
    pub fn into_thrown(self) -> Thrown {
        if let Some(thrown) = self.thrown {
            return *thrown;
        }
        let message = match self.listener {
            Some(throwable) => match throwable.downcast::<Thrown>() {
                Ok(thrown) => return *thrown,
                Err(throwable) => throwable.to_string(),
            },
            None => self.message,
        };
        let class = match self.class {
            Class::Listener => "Exception",
            class => class.name(),
        };
        let thrown = Thrown::new(class, message, 0);
        #[cfg(feature = "dependency-injection")]
        if let Some(data) = self.transition {
            let message = thrown.message.to_string_lossy().into_owned();
            let object = crate::dependency_injection::exception_object::transition_exception(
                self.class, message, *data,
            );
            return thrown.with_object(object);
        }
        thrown
    }

    /// The PHP throwable, for [`Class::Thrown`].
    pub fn thrown_value(&self) -> Option<&Thrown> {
        self.thrown.as_deref()
    }

    /// The listener's throwable, for [`Class::Listener`].
    pub fn listener_value(&self) -> Option<&Throwable> {
        self.listener.as_ref()
    }

    /// The `TransitionException` data.
    pub fn transition_data(&self) -> Option<&TransitionData> {
        self.transition.as_deref()
    }

    /// `TransitionException::getSubject()`.
    pub fn get_subject(&self) -> Option<&Object> {
        self.transition.as_ref().map(|t| &t.subject)
    }

    /// `TransitionException::getTransitionName()`.
    pub fn get_transition_name(&self) -> Option<&str> {
        self.transition.as_ref().map(|t| t.transition_name.as_str())
    }

    /// `TransitionException::getWorkflow()`.
    pub fn get_workflow(&self) -> Option<&Arc<dyn WorkflowInterface>> {
        self.transition.as_ref().map(|t| &t.workflow)
    }

    /// `TransitionException::getContext()`.
    pub fn get_context(&self) -> Option<&PhpArray> {
        self.transition.as_ref().map(|t| &t.context)
    }

    /// `NotEnabledTransitionException::getTransitionBlockerList()`.
    pub fn get_transition_blocker_list(&self) -> Option<&TransitionBlockerList> {
        self.transition.as_ref().and_then(|t| t.blockers.as_ref())
    }
}

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::thrown(thrown)
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("class", &self.class_name())
            .field("message", &self.message)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class_name(), self.message)
    }
}

impl std::error::Error for Error {}
