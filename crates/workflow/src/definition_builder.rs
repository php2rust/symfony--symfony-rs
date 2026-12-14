//! Port of Symfony\Component\Workflow\DefinitionBuilder.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow DefinitionBuilder.php

use std::sync::Arc;

use crate::definition::{Definition, InitialPlaces};
use crate::exception::Result;
use crate::metadata::MetadataStoreInterface;
use crate::transition::Transition;

#[derive(Debug, Clone, Default)]
pub struct DefinitionBuilder {
    places: Vec<String>,
    transitions: Vec<Arc<Transition>>,
    initial_places: InitialPlaces,
    metadata_store: Option<Arc<dyn MetadataStoreInterface>>,
}

impl DefinitionBuilder {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\DefinitionBuilder";

    /// `new DefinitionBuilder($places, $transitions)`.
    pub fn new<P: AsRef<str>>(
        places: impl IntoIterator<Item = P>,
        transitions: impl IntoIterator<Item = Arc<Transition>>,
    ) -> Self {
        let mut builder = Self::default();
        builder.add_places(places);
        builder.add_transitions(transitions);
        builder
    }

    /// `build()`.
    pub fn build(&self) -> Result<Definition> {
        Definition::new(
            &self.places,
            self.transitions.iter().cloned(),
            self.initial_places.clone(),
            self.metadata_store.clone(),
        )
    }

    /// `clear()`.
    pub fn clear(&mut self) -> &mut Self {
        *self = Self::default();
        self
    }

    /// `setInitialPlaces($initialPlaces)`.
    pub fn set_initial_places(&mut self, initial_places: impl Into<InitialPlaces>) -> &mut Self {
        self.initial_places = initial_places.into();
        self
    }

    /// `addPlace($place)`.
    pub fn add_place(&mut self, place: &str) -> &mut Self {
        if self.places.is_empty() {
            self.initial_places = InitialPlaces::One(place.to_owned());
        }
        if !self.places.iter().any(|p| p == place) {
            self.places.push(place.to_owned());
        }
        self
    }

    /// `addPlaces($places)`.
    pub fn add_places<P: AsRef<str>>(&mut self, places: impl IntoIterator<Item = P>) -> &mut Self {
        for place in places {
            self.add_place(place.as_ref());
        }
        self
    }

    /// `addTransitions($transitions)`.
    pub fn add_transitions(
        &mut self,
        transitions: impl IntoIterator<Item = Arc<Transition>>,
    ) -> &mut Self {
        self.transitions.extend(transitions);
        self
    }

    /// `addTransition($transition)`.
    pub fn add_transition(&mut self, transition: Arc<Transition>) -> &mut Self {
        self.transitions.push(transition);
        self
    }

    /// `setMetadataStore($metadataStore)`.
    pub fn set_metadata_store(&mut self, store: Arc<dyn MetadataStoreInterface>) -> &mut Self {
        self.metadata_store = Some(store);
        self
    }
}
