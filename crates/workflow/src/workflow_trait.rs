//! Port of Symfony\Component\Workflow\WorkflowTrait.php: exposes the
//! methods of a workflow in the class defining it with the `AsWorkflow`
//! attribute.
//!
//! A type that implements [`WorkflowTrait`] holds an [`InjectedWorkflow`]
//! (the trait's `private readonly WorkflowInterface $workflow`), and gets
//! every method of [`WorkflowInterface`], each given to the injected
//! workflow. PHP's class says `implements WorkflowInterface` when it wants
//! to be a workflow itself; a Rust one always is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow WorkflowTrait.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown};

use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::marking::Marking;
use crate::marking_store::MarkingStoreInterface;
use crate::metadata::MetadataStoreInterface;
use crate::transition::Transition;
use crate::transition_blocker_list::TransitionBlockerList;
use crate::workflow_interface::WorkflowInterface;

/// `private readonly WorkflowInterface $workflow`: written once.
#[derive(Clone, Default)]
pub struct InjectedWorkflow(OnceLock<Arc<dyn WorkflowInterface>>);

impl std::fmt::Debug for InjectedWorkflow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("InjectedWorkflow")
            .field(&self.0.get().map(|workflow| workflow.get_name()))
            .finish()
    }
}

impl InjectedWorkflow {
    /// No workflow yet.
    #[must_use]
    pub const fn new() -> Self {
        Self(OnceLock::new())
    }
}

/// `trait WorkflowTrait`. The workflow is injected by the container; the
/// type is free to declare any constructor, methods and listeners.
pub trait WorkflowTrait: Send + Sync + 'static {
    /// The PHP class of the type.
    fn workflow_class(&self) -> &str;

    /// The `$workflow` property.
    fn injected_workflow(&self) -> &InjectedWorkflow;

    /// `#[Required] setWorkflow($workflow)`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` when a workflow is already set.
    fn set_workflow(&self, workflow: Arc<dyn WorkflowInterface>) -> Result<()> {
        self.injected_workflow().0.set(workflow).map_err(|_| {
            Error::thrown(Thrown::new(
                "Error",
                format!(
                    "Cannot modify readonly property {}::$workflow",
                    self.workflow_class()
                ),
                0,
            ))
        })
    }
}

/// `$this->workflow`.
#[expect(
    clippy::panic,
    reason = "PHP's \\Error for a property read before it is written: a programming error, which `getName()` and the other getters cannot give back"
)]
fn workflow<T: WorkflowTrait + ?Sized>(this: &T) -> &Arc<dyn WorkflowInterface> {
    this.injected_workflow().0.get().unwrap_or_else(|| {
        panic!(
            "Typed property {}::$workflow must not be accessed before initialization",
            this.workflow_class()
        )
    })
}

impl<T: WorkflowTrait> WorkflowInterface for T {
    fn class(&self) -> &str {
        self.workflow_class()
    }

    fn get_marking(&self, subject: &Object, context: &PhpArray) -> Result<Marking> {
        workflow(self).get_marking(subject, context)
    }

    fn can(&self, subject: &Object, transition_name: &str) -> Result<bool> {
        workflow(self).can(subject, transition_name)
    }

    fn build_transition_blocker_list(
        &self,
        subject: &Object,
        transition_name: &str,
    ) -> Result<TransitionBlockerList> {
        workflow(self).build_transition_blocker_list(subject, transition_name)
    }

    fn apply(&self, subject: &Object, transition_name: &str, context: PhpArray) -> Result<Marking> {
        workflow(self).apply(subject, transition_name, context)
    }

    fn get_enabled_transitions(&self, subject: &Object) -> Result<Vec<Arc<Transition>>> {
        workflow(self).get_enabled_transitions(subject)
    }

    fn get_enabled_transition(
        &self,
        subject: &Object,
        name: &str,
    ) -> Result<Option<Arc<Transition>>> {
        workflow(self).get_enabled_transition(subject, name)
    }

    fn get_name(&self) -> &str {
        workflow(self).get_name()
    }

    fn get_definition(&self) -> &Arc<Definition> {
        workflow(self).get_definition()
    }

    fn get_marking_store(&self) -> &Arc<dyn MarkingStoreInterface> {
        workflow(self).get_marking_store()
    }

    fn get_metadata_store(&self) -> &Arc<dyn MetadataStoreInterface> {
        workflow(self).get_metadata_store()
    }
}
