//! The transformers container (`$transformers`, a PSR-11 container of
//! `PropertyValueTransformerInterface|ValueObjectTransformerInterface`),
//! and `PhpGeneratorTrait::getValueObjectTransformerId()`.
//!
//! Upstream: symfony/json-streamer PhpGeneratorTrait.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use symfony_type_info::class_table;

use crate::transformer::{PropertyValueTransformerInterface, ValueObjectTransformerInterface};

/// A transformer service.
#[derive(Clone)]
pub enum Transformer {
    /// A `PropertyValueTransformerInterface`.
    Property(Arc<dyn PropertyValueTransformerInterface>),
    /// A `ValueObjectTransformerInterface`.
    ValueObject(Arc<dyn ValueObjectTransformerInterface>),
    /// Any other service (a misconfigured container): its debug type.
    Other(String),
}

impl std::fmt::Debug for Transformer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Property(_) => "Transformer::Property",
            Self::ValueObject(_) => "Transformer::ValueObject",
            Self::Other(_) => "Transformer::Other",
        })
    }
}

/// `ContainerInterface` of the transformers.
pub trait Transformers: Send + Sync {
    /// `has($id)`.
    fn has(&self, id: &str) -> bool;

    /// `get($id)`.
    fn get(&self, id: &str) -> Option<Transformer>;
}

/// The anonymous container of `JsonStreamWriter::create()` and
/// `JsonStreamReader::create()`: transformers by id.
#[derive(Debug, Clone, Default)]
pub struct TransformerMap(Vec<(String, Transformer)>);

impl TransformerMap {
    /// The container of `$transformers`.
    pub const fn new(transformers: Vec<(String, Transformer)>) -> Self {
        Self(transformers)
    }

    /// `$transformers += [$id => $transformer]`: added unless the id is
    /// there.
    pub fn add_default(&mut self, id: &str, transformer: Transformer) {
        if !self.has(id) {
            self.0.push((id.to_owned(), transformer));
        }
    }
}

impl Transformers for TransformerMap {
    fn has(&self, id: &str) -> bool {
        self.0.iter().any(|(i, _)| i == id)
    }

    fn get(&self, id: &str) -> Option<Transformer> {
        self.0.iter().find(|(i, _)| i == id).map(|(_, t)| t.clone())
    }
}

/// `getValueObjectTransformerId()` with its cache: the id of the value
/// object transformer of a class, its parents' or its interfaces'.
#[derive(Debug, Default)]
pub struct ValueObjectTransformerIds(Mutex<HashMap<String, Option<String>>>);

impl ValueObjectTransformerIds {
    /// `getValueObjectTransformerId($className)`.
    pub fn get(&self, transformers: &dyn Transformers, class_name: &str) -> Option<String> {
        if let Some(id) = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(class_name)
        {
            return id.clone();
        }
        let id = Self::find(self, transformers, class_name);
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(class_name.to_owned(), id.clone());
        id
    }

    fn find(&self, transformers: &dyn Transformers, class_name: &str) -> Option<String> {
        if transformers.has(class_name) {
            return Some(class_name.to_owned());
        }
        let entry = class_table::get(class_name)?;
        if let Some(parent) = entry.info.parents.first()
            && let Some(id) = self.get(transformers, parent)
        {
            return Some(id);
        }
        entry
            .info
            .interfaces
            .iter()
            .find_map(|interface| self.get(transformers, interface))
    }
}
