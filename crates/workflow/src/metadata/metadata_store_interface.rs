//! Port of Symfony\Component\Workflow\Metadata\MetadataStoreInterface.php,
//! with GetMetadataTrait.php as the default `get_metadata()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Metadata/MetadataStoreInterface.php Metadata/GetMetadataTrait.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::transition::Transition;

/// `string|Transition|null $subject` of `getMetadata()`.
#[derive(Debug, Clone, Copy)]
pub enum MetadataSubject<'a> {
    /// `null`: the workflow's metadata.
    Workflow,
    /// A place name.
    Place(&'a str),
    /// A transition (by identity).
    Transition(&'a Arc<Transition>),
}

pub trait MetadataStoreInterface: Send + Sync + fmt::Debug {
    /// `getWorkflowMetadata()`.
    fn get_workflow_metadata(&self) -> PhpArray;

    /// `getPlaceMetadata($place)`.
    fn get_place_metadata(&self, place: &str) -> PhpArray;

    /// `getTransitionMetadata($transition)`.
    fn get_transition_metadata(&self, transition: &Arc<Transition>) -> PhpArray;

    /// `getMetadata($key, $subject)` (`GetMetadataTrait`).
    fn get_metadata(&self, key: &str, subject: MetadataSubject<'_>) -> Value {
        let bag = match subject {
            MetadataSubject::Workflow => self.get_workflow_metadata(),
            MetadataSubject::Place(place) => self.get_place_metadata(place),
            MetadataSubject::Transition(transition) => self.get_transition_metadata(transition),
        };
        bag.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
    }
}
