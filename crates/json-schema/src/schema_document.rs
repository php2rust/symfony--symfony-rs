//! Port of Symfony\Component\JsonSchema\SchemaDocument.php: collects the
//! definitions of the schemas generated for one document, for example an
//! `OpenAPI` document.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema SchemaDocument.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_type_info::Type;

use crate::exception::{Error, Result};
use crate::{Configuration, DefinitionParent, Dialect, Schema};

/// Describes a type in the document that is given
/// (`\Closure(Type, Configuration, ?DefinitionParent): array`).
pub(crate) type Describer = Arc<
    dyn Fn(
            &Type,
            &Configuration,
            Option<&Arc<DefinitionParent>>,
            &SchemaDocument,
        ) -> Result<PhpArray>
        + Send
        + Sync,
>;

/// A definition: the object type and the shape fingerprint its name was
/// reserved for, and its schema.
struct Reservation {
    name: String,
    ty: Type,
    fingerprint: String,
    definition: PhpArray,
}

#[derive(Default)]
struct State {
    dialect: Option<Dialect>,
    reservations: Vec<Reservation>,
    /// Definition name to position in `reservations`.
    positions: HashMap<String, usize>,
    describer: Option<Describer>,
}

/// The type and the fingerprint a definition name is reserved for.
pub(crate) type Reserved = (Type, String);

/// `SchemaDocument`.
///
/// Pass the same instance to every `generate()` call that contributes to
/// the document: a definition is built once per document, and its name
/// describes the same shape in every schema of the document.
#[derive(Default)]
pub struct SchemaDocument {
    state: Mutex<State>,
    identity: Arc<Identity>,
}

/// What stands for the document in a definition policy that keeps a state
/// for each document (PHP's `\WeakMap`): it lives as long as the document.
#[derive(Debug, Default)]
pub struct Identity(
    /// Not zero-sized, so that each identity has an address of its own.
    #[expect(dead_code, reason = "gives the allocation a size")]
    u8,
);

impl fmt::Debug for SchemaDocument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SchemaDocument")
            .field("definitions", &self.get_definition_classes())
            .finish_non_exhaustive()
    }
}

/// `$type->getClassName()` of an `ObjectType`, or of the `ObjectType` that
/// a `GenericType` wraps.
pub fn class_name(ty: &Type) -> &str {
    let object = match ty {
        Type::Generic(generic) => generic.get_wrapped_type(),
        ty => ty,
    };
    object.get_class_name().unwrap_or_default()
}

impl SchemaDocument {
    /// `new SchemaDocument()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The identity of the document.
    pub const fn identity(&self) -> &Arc<Identity> {
        &self.identity
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getDefinitions()`: name to schema.
    pub fn get_definitions(&self) -> PhpArray {
        let state = self.state();
        state
            .dialect
            .as_ref()
            .map_or_else(PhpArray::new, |dialect| {
                let definitions = state
                    .reservations
                    .iter()
                    .map(|r| {
                        (
                            Key::from(r.name.as_str()),
                            Value::from(r.definition.clone()),
                        )
                    })
                    .collect();
                Schema::new(PhpArray::new(), definitions, dialect.clone()).get_definitions()
            })
    }

    /// `getDefinitionClasses()`: the class each definition describes, for
    /// consumers that refer to definitions by class rather than by name.
    ///
    /// Classes are not unique: arguments or configurations can produce
    /// several definitions for one class.
    pub fn get_definition_classes(&self) -> Vec<(String, String)> {
        self.state()
            .reservations
            .iter()
            .map(|r| (r.name.clone(), class_name(&r.ty).to_owned()))
            .collect()
    }

    /// `getDefinitionTypes()`: the complete object type each definition
    /// describes, including its generic arguments.
    ///
    /// Types are not unique: configurations can produce several
    /// definitions for one type. The first reserved type is returned when
    /// equivalent types share a definition.
    pub fn get_definition_types(&self) -> Vec<(String, Type)> {
        self.state()
            .reservations
            .iter()
            .map(|r| (r.name.clone(), r.ty.clone()))
            .collect()
    }

    /// `describe($type, $config, $parent)`: generates the schema of a type
    /// in this document, for extensions that describe a value with other
    /// types. `parent` is the property through which the type is reached.
    ///
    /// # Errors
    ///
    /// `LogicException` when no schema is generated in this document, and
    /// what the generation throws.
    pub fn describe(
        &self,
        ty: &Type,
        config: &Configuration,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<PhpArray> {
        let describer = self.state().describer.clone().ok_or_else(|| {
            Error::Logic(
                "Types can only be described while a schema is generated in this document."
                    .to_owned(),
            )
        })?;

        self.transactional(|| describer(ty, config, parent, self))
    }

    /// `setDescriber($describer)`: gives the previous describer.
    pub(crate) fn set_describer(&self, describer: Option<Describer>) -> Option<Describer> {
        std::mem::replace(&mut self.state().describer, describer)
    }

    /// `transactional($build)`: runs a build in this document and puts the
    /// document back as it was when the build throws.
    ///
    /// Otherwise, the definitions reserved by the build would stay empty,
    /// and an empty definition accepts any value.
    pub(crate) fn transactional(
        &self,
        build: impl FnOnce() -> Result<PhpArray>,
    ) -> Result<PhpArray> {
        let (dialect, count) = {
            let state = self.state();
            (state.dialect.clone(), state.reservations.len())
        };

        build().inspect_err(|_| {
            let mut state = self.state();
            state.dialect = dialect;
            // a build defines only the names that it reserved itself, so
            // the earlier definitions are as they were
            for reservation in state.reservations.split_off(count) {
                state.positions.remove(&reservation.name);
            }
        })
    }

    /// `reserve($name, $type, $fingerprint, $dialect)`: reserves a
    /// definition name before its definition is built, which is what stops
    /// self-referencing classes from recursing forever. `None` when the
    /// name was free, otherwise the type and the fingerprint it is
    /// reserved for.
    pub(crate) fn reserve(
        &self,
        name: &str,
        ty: &Type,
        fingerprint: &str,
        dialect: &Dialect,
    ) -> Result<Option<Reserved>> {
        let mut state = self.state();
        let ref_path = &state
            .dialect
            .get_or_insert_with(|| dialect.clone())
            .ref_path;

        if *ref_path != dialect.ref_path {
            return Err(Error::Logic(format!(
                "The definitions of this document are referenced as \"{ref_path}\", they cannot also be referenced as \"{}\".",
                dialect.ref_path
            )));
        }

        if let Some(reservation) = state.find(name) {
            return Ok(Some((
                reservation.ty.clone(),
                reservation.fingerprint.clone(),
            )));
        }

        let position = state.reservations.len();
        state.positions.insert(name.to_owned(), position);
        state.reservations.push(Reservation {
            name: name.to_owned(),
            ty: ty.clone(),
            fingerprint: fingerprint.to_owned(),
            definition: PhpArray::new(),
        });

        Ok(None)
    }

    /// `define($name, $definition)`.
    pub(crate) fn define(&self, name: &str, definition: PhpArray) {
        let mut state = self.state();
        if let Some(position) = state.positions.get(name).copied()
            && let Some(reservation) = state.reservations.get_mut(position)
        {
            reservation.definition = definition;
        }
    }

    /// `createSchema($root, $dialect)`: creates the schema of a root, with
    /// the definitions it references directly or not.
    pub(crate) fn create_schema(&self, root: PhpArray, dialect: &Dialect) -> Schema {
        let state = self.state();
        let mut used = vec![false; state.reservations.len()];
        // Arrays that wait for the walk (array_walk_recursive()).
        let mut pending = vec![&root];

        while let Some(schema) = pending.pop() {
            for (keyword, value) in schema {
                match value {
                    Value::Array(value) => pending.push(value),
                    Value::String(value) if *keyword == Key::from("$ref") => {
                        let position = value
                            .as_bytes()
                            .strip_prefix(dialect.ref_path.as_bytes())
                            .and_then(|name| std::str::from_utf8(name).ok())
                            .and_then(|name| state.positions.get(name).copied());
                        if let Some(position) = position
                            && !std::mem::replace(&mut used[position], true)
                        {
                            pending.push(&state.reservations[position].definition);
                        }
                    }
                    _ => {}
                }
            }
        }

        let definitions = state
            .reservations
            .iter()
            .zip(used)
            .filter(|(_, used)| *used)
            .map(|(r, _)| {
                (
                    Key::from(r.name.as_str()),
                    Value::from(r.definition.clone()),
                )
            })
            .collect();
        drop(state);
        Schema::new(root, definitions, dialect.clone())
    }
}

impl State {
    fn find(&self, name: &str) -> Option<&Reservation> {
        self.reservations.get(*self.positions.get(name)?)
    }
}
