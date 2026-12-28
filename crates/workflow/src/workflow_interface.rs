//! Port of Symfony\Component\Workflow\WorkflowInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow WorkflowInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray};

use crate::definition::Definition;
use crate::exception::Result;
use crate::marking::Marking;
use crate::marking_store::MarkingStoreInterface;
use crate::metadata::MetadataStoreInterface;
use crate::transition::Transition;
use crate::transition_blocker_list::TransitionBlockerList;

/// A workflow. The subject is any PHP object; a context is a PHP array.
pub trait WorkflowInterface: Any + Send + Sync {
    /// The PHP class (`Workflow`, `StateMachine`, `TraceableWorkflow`...).
    fn class(&self) -> &str;

    /// `getMarking($subject, $context)`.
    fn get_marking(&self, subject: &Object, context: &PhpArray) -> Result<Marking>;

    /// `can($subject, $transitionName)`.
    fn can(&self, subject: &Object, transition_name: &str) -> Result<bool>;

    /// `buildTransitionBlockerList($subject, $transitionName)`.
    fn build_transition_blocker_list(
        &self,
        subject: &Object,
        transition_name: &str,
    ) -> Result<TransitionBlockerList>;

    /// `apply($subject, $transitionName, $context)`.
    fn apply(&self, subject: &Object, transition_name: &str, context: PhpArray) -> Result<Marking>;

    /// `getEnabledTransitions($subject)`.
    fn get_enabled_transitions(&self, subject: &Object) -> Result<Vec<Arc<Transition>>>;

    /// `getEnabledTransition($subject, $name)`.
    fn get_enabled_transition(
        &self,
        subject: &Object,
        name: &str,
    ) -> Result<Option<Arc<Transition>>>;

    /// `getName()`.
    fn get_name(&self) -> &str;

    /// `getDefinition()`.
    fn get_definition(&self) -> &Arc<Definition>;

    /// `getMarkingStore()`.
    fn get_marking_store(&self) -> &Arc<dyn MarkingStoreInterface>;

    /// `getMetadataStore()`.
    fn get_metadata_store(&self) -> &Arc<dyn MetadataStoreInterface>;
}

impl dyn WorkflowInterface {
    pub fn downcast_ref<T: WorkflowInterface>(&self) -> Option<&T> {
        (self as &dyn Any).downcast_ref()
    }
}

/// `$a === $b` for workflows.
pub fn same_workflow(a: &Arc<dyn WorkflowInterface>, b: &Arc<dyn WorkflowInterface>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}
