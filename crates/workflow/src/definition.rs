//! Port of Symfony\Component\Workflow\Definition.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Definition.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::exception::{Error, Result};
use crate::metadata::{InMemoryMetadataStore, MetadataStoreInterface};
use crate::transition::Transition;

/// `string|array|null $initialPlaces`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum InitialPlaces {
    #[default]
    None,
    One(String),
    Many(Vec<String>),
}

impl InitialPlaces {
    /// `!$places` is false: neither `null`, `''`, `'0'` nor `[]`.
    fn places(&self) -> Option<Vec<String>> {
        match self {
            Self::None => None,
            Self::One(place) if place.is_empty() || place == "0" => None,
            Self::One(place) => Some(vec![place.clone()]),
            Self::Many(places) if places.is_empty() => None,
            Self::Many(places) => Some(places.clone()),
        }
    }
}

impl From<&str> for InitialPlaces {
    fn from(place: &str) -> Self {
        Self::One(place.to_owned())
    }
}

impl From<Vec<String>> for InitialPlaces {
    fn from(places: Vec<String>) -> Self {
        Self::Many(places)
    }
}

impl From<Vec<&str>> for InitialPlaces {
    fn from(places: Vec<&str>) -> Self {
        Self::Many(places.into_iter().map(str::to_owned).collect())
    }
}

#[derive(Debug, Clone)]
pub struct Definition {
    places: Vec<String>,
    transitions: Vec<Arc<Transition>>,
    initial_places: Vec<String>,
    metadata_store: Arc<dyn MetadataStoreInterface>,
}

impl Definition {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Definition";

    /// `new Definition($places, $transitions, $initialPlaces,
    /// $metadataStore)`.
    pub fn new<P: AsRef<str>>(
        places: impl IntoIterator<Item = P>,
        transitions: impl IntoIterator<Item = Arc<Transition>>,
        initial_places: impl Into<InitialPlaces>,
        metadata_store: Option<Arc<dyn MetadataStoreInterface>>,
    ) -> Result<Self> {
        let mut definition = Self {
            places: Vec::new(),
            transitions: Vec::new(),
            initial_places: Vec::new(),
            metadata_store: metadata_store
                .unwrap_or_else(|| Arc::new(InMemoryMetadataStore::default())),
        };
        for place in places {
            definition.add_place(place.as_ref());
        }
        for transition in transitions {
            definition.add_transition(transition);
        }
        definition.set_initial_places(&initial_places.into())?;
        Ok(definition)
    }

    /// `getInitialPlaces()`.
    pub fn get_initial_places(&self) -> &[String] {
        &self.initial_places
    }

    /// `getPlaces()`: the place names, in order.
    pub fn places(&self) -> &[String] {
        &self.places
    }

    /// `getPlaces()` as the PHP array (`name => name`).
    pub fn get_places(&self) -> PhpArray {
        let mut array = PhpArray::new();
        for place in &self.places {
            array.insert(Key::from(place.as_str()), Value::string(place.as_str()));
        }
        array
    }

    /// `isset($definition->getPlaces()[$place])`.
    pub fn has_place(&self, place: &str) -> bool {
        // PHP keys "1" and 1 alike; place names are compared as keys.
        let key = Key::from(place);
        self.places.iter().any(|p| Key::from(p.as_str()) == key)
    }

    /// `getTransitions()`.
    pub fn get_transitions(&self) -> &[Arc<Transition>] {
        &self.transitions
    }

    /// `getMetadataStore()`.
    pub fn get_metadata_store(&self) -> &Arc<dyn MetadataStoreInterface> {
        &self.metadata_store
    }

    fn set_initial_places(&mut self, places: &InitialPlaces) -> Result<()> {
        let Some(places) = places.places() else {
            return Ok(());
        };
        for place in &places {
            if !self.has_place(place) {
                return Err(Error::logic(format!(
                    "Place \"{place}\" cannot be the initial place as it does not exist."
                )));
            }
        }
        self.initial_places = places;
        Ok(())
    }

    fn add_place(&mut self, place: &str) {
        if self.places.is_empty() {
            self.initial_places = vec![place.to_owned()];
        }
        if !self.has_place(place) {
            self.places.push(place.to_owned());
        }
    }

    fn add_transition(&mut self, transition: Arc<Transition>) {
        for arc in transition.froms().iter().chain(transition.tos()) {
            if !self.has_place(&arc.place) {
                self.add_place(&arc.place);
            }
        }
        self.transitions.push(transition);
    }
}
