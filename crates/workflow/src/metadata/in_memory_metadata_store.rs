//! Port of Symfony\Component\Workflow\Metadata\InMemoryMetadataStore.php.
//!
//! The transitions' metadata is keyed by transition object
//! (`SplObjectStorage`): here by `Arc` identity.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Metadata/InMemoryMetadataStore.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::metadata::metadata_store_interface::MetadataStoreInterface;
use crate::transition::Transition;

#[derive(Debug, Clone, Default)]
pub struct InMemoryMetadataStore {
    workflow: PhpArray,
    places: PhpArray,
    transitions: Vec<(Arc<Transition>, PhpArray)>,
}

impl InMemoryMetadataStore {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Metadata\\InMemoryMetadataStore";

    /// `new InMemoryMetadataStore($workflowMetadata, $placesMetadata,
    /// $transitionsMetadata)`.
    pub fn new(
        workflow_metadata: PhpArray,
        places_metadata: PhpArray,
        transitions_metadata: Vec<(Arc<Transition>, PhpArray)>,
    ) -> Self {
        Self {
            workflow: workflow_metadata,
            places: places_metadata,
            transitions: transitions_metadata,
        }
    }
}

impl MetadataStoreInterface for InMemoryMetadataStore {
    fn get_workflow_metadata(&self) -> PhpArray {
        self.workflow.clone()
    }

    fn get_place_metadata(&self, place: &str) -> PhpArray {
        match self.places.get(&Key::from(place)) {
            Some(Value::Array(metadata)) => metadata.clone(),
            _ => PhpArray::new(),
        }
    }

    fn get_transition_metadata(&self, transition: &Arc<Transition>) -> PhpArray {
        self.transitions
            .iter()
            .find(|(t, _)| Arc::ptr_eq(t, transition))
            .map_or_else(PhpArray::new, |(_, metadata)| metadata.clone())
    }
}
