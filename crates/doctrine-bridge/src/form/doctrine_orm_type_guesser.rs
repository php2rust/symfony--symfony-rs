//! Port of Symfony\Bridge\Doctrine\Form\DoctrineOrmTypeGuesser.php.
//!
//! The guesser reads the ORM's class metadata through [`GuessedMetadata`]
//! (implemented for the ORM's `ClassMetadata`), so that tests can stand in
//! for it as upstream's mock it ([`DoctrineOrmTypeGuesser::with_metadata`]).
//! The proxy class names of `getRealClass()` (`Proxy::MARKER`, `__CG__`)
//! are resolved as upstream does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Form/DoctrineOrmTypeGuesser.php

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};
use php2rust_doctrine_orm::entity_manager_interface::entity_manager_of;
use php2rust_doctrine_orm::mapping::class_metadata::ClassMetadata;
use php2rust_doctrine_persistence::{ManagerRegistry, ObjectManager};
use symfony_form::exception::Error;
use symfony_form::form_type_guesser_interface::FormTypeGuesserInterface;
use symfony_form::guess::{
    HIGH_CONFIDENCE, LOW_CONFIDENCE, MEDIUM_CONFIDENCE, TypeGuess, ValueGuess,
};

use crate::form::types::entity_type;
use crate::types::date_point_type;

const CORE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\";

/// The ORM class metadata the guesser reads.
pub trait GuessedMetadata: Send + Sync {
    /// `hasAssociation($property)`.
    fn has_association(&self, property: &str) -> bool;
    /// `isCollectionValuedAssociation($property)`.
    fn is_collection_valued_association(&self, property: &str) -> bool;
    /// `getAssociationMapping($property)['targetEntity']`.
    fn association_target_entity(&self, property: &str) -> Result<String, Thrown>;
    /// `getTypeOfField($property)`.
    fn get_type_of_field(&self, property: &str) -> Option<String>;
    /// `isset($metadata->fieldMappings[$property])`.
    fn has_field_mapping(&self, property: &str) -> bool;
    /// `isNullable($property)`.
    fn is_nullable(&self, property: &str) -> Result<bool, Thrown>;
    /// `isAssociationWithSingleJoinColumn($property)`.
    fn is_association_with_single_join_column(&self, property: &str) -> bool;
    /// `$mapping['joinColumns'][0]->nullable` of the association.
    fn first_join_column_nullable(&self, property: &str) -> Result<Option<bool>, Thrown>;
    /// `getFieldMapping($property)->length`.
    fn field_length(&self, property: &str) -> Result<Option<i64>, Thrown>;
}

impl GuessedMetadata for ClassMetadata {
    fn has_association(&self, property: &str) -> bool {
        self.read().has_association(property)
    }

    fn is_collection_valued_association(&self, property: &str) -> bool {
        self.read().is_collection_valued_association(property)
    }

    fn association_target_entity(&self, property: &str) -> Result<String, Thrown> {
        Ok(self
            .read()
            .get_association_mapping(property)?
            .target_entity
            .clone())
    }

    fn get_type_of_field(&self, property: &str) -> Option<String> {
        self.read().get_type_of_field(property)
    }

    fn has_field_mapping(&self, property: &str) -> bool {
        self.read().field_mappings.get(property).is_some()
    }

    fn is_nullable(&self, property: &str) -> Result<bool, Thrown> {
        self.read().is_nullable(property)
    }

    fn is_association_with_single_join_column(&self, property: &str) -> bool {
        self.read().is_association_with_single_join_column(property)
    }

    fn first_join_column_nullable(&self, property: &str) -> Result<Option<bool>, Thrown> {
        Ok(self
            .read()
            .get_association_mapping(property)?
            .join_columns
            .first()
            .and_then(|column| column.nullable))
    }

    fn field_length(&self, property: &str) -> Result<Option<i64>, Thrown> {
        Ok(self.read().get_field_mapping(property)?.length)
    }
}

/// A manager's metadata of a class (`$em->getClassMetadata($class)`).
pub type MetadataSource = Arc<
    dyn Fn(&Arc<dyn ObjectManager>, &str) -> Result<Arc<dyn GuessedMetadata>, Thrown> + Send + Sync,
>;

type Cached = Option<(Arc<dyn GuessedMetadata>, String)>;

/// `DoctrineOrmTypeGuesser`.
pub struct DoctrineOrmTypeGuesser {
    registry: Arc<dyn ManagerRegistry>,
    metadata: MetadataSource,
    cache: Mutex<HashMap<String, Cached>>,
}

impl std::fmt::Debug for DoctrineOrmTypeGuesser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DoctrineOrmTypeGuesser")
            .finish_non_exhaustive()
    }
}

/// The ORM's metadata of `class`, or the manager's own error.
fn orm_metadata(
    manager: &Arc<dyn ObjectManager>,
    class: &str,
) -> Result<Arc<dyn GuessedMetadata>, Thrown> {
    match entity_manager_of(Arc::clone(manager)) {
        Some(em) => em
            .get_class_metadata(class)
            .map(|m| m as Arc<dyn GuessedMetadata>),
        None => Err(Thrown::new(
            "Doctrine\\Persistence\\Mapping\\MappingException",
            format!("Class '{class}' is not managed by an ORM entity manager."),
            0,
        )),
    }
}

/// `Doctrine\ORM\Mapping\MappingException` and persistence's.
fn is_mapping_exception(error: &Thrown) -> bool {
    matches!(
        error.class.as_str(),
        "Doctrine\\ORM\\Mapping\\MappingException"
            | "Doctrine\\Persistence\\Mapping\\MappingException"
            | "Doctrine\\Common\\Persistence\\Mapping\\MappingException"
    )
}

fn type_guess(
    r#type: &str,
    options: PhpArray,
    confidence: i64,
) -> Result<Option<Arc<TypeGuess>>, Error> {
    TypeGuess::new(r#type, options, confidence).map(|guess| Some(Arc::new(guess)))
}

fn core(short: &str) -> String {
    format!("{CORE}{short}")
}

fn value_guess(value: Value, confidence: i64) -> Result<Option<Arc<ValueGuess>>, Error> {
    ValueGuess::new(value, confidence).map(|guess| Some(Arc::new(guess)))
}

impl DoctrineOrmTypeGuesser {
    /// `new DoctrineOrmTypeGuesser($registry)`.
    pub fn new(registry: Arc<dyn ManagerRegistry>) -> Self {
        Self::with_metadata(registry, Arc::new(orm_metadata))
    }

    /// A guesser that reads the managers' metadata with `metadata`.
    pub fn with_metadata(registry: Arc<dyn ManagerRegistry>, metadata: MetadataSource) -> Self {
        Self {
            registry,
            metadata,
            cache: Mutex::default(),
        }
    }

    /// `getMetadata($class)`.
    ///
    /// # Errors
    ///
    /// What the registry throws, and errors other than mapping exceptions.
    pub fn get_metadata(&self, class: &str) -> Result<Cached, Error> {
        // normalize class name
        let class = get_real_class(class.trim_start_matches('\\'));
        let mut cache = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(cached) = cache.get(&class) {
            return Ok(cached.clone());
        }

        cache.insert(class.clone(), None);
        for (name, em) in self.registry.get_managers().map_err(Error::php)? {
            match (self.metadata)(&em, &class) {
                Ok(metadata) => {
                    let found = Some((metadata, name));
                    cache.insert(class, found.clone());
                    return Ok(found);
                }
                // not an entity or mapped super class
                Err(e) if is_mapping_exception(&e) => {}
                Err(e) => return Err(Error::php(e)),
            }
        }
        Ok(None)
    }
}

/// `getRealClass($class)`.
fn get_real_class(class: &str) -> String {
    const MARKER: &str = "__CG__";
    let needle = format!("\\{MARKER}\\");
    match class.rfind(&needle) {
        Some(pos) => class[pos + MARKER.len() + 2..].to_owned(),
        None => class.to_owned(),
    }
}

impl FormTypeGuesserInterface for DoctrineOrmTypeGuesser {
    fn guess_type(&self, class: &str, property: &str) -> Result<Option<Arc<TypeGuess>>, Error> {
        let Some((metadata, name)) = self.get_metadata(class)? else {
            return type_guess(&core("TextType"), PhpArray::new(), LOW_CONFIDENCE);
        };

        if metadata.has_association(property) {
            let multiple = metadata.is_collection_valued_association(property);
            let target = metadata
                .association_target_entity(property)
                .map_err(Error::php)?;

            return type_guess(
                entity_type::CLASS,
                php_array!["em" => name, "class" => target, "multiple" => multiple],
                HIGH_CONFIDENCE,
            );
        }

        let date_point = || php_array!["input" => "date_point"];
        let immutable = || php_array!["input" => "datetime_immutable"];
        match metadata.get_type_of_field(property).as_deref() {
            Some("simple_array") => {
                type_guess(&core("CollectionType"), PhpArray::new(), MEDIUM_CONFIDENCE)
            }
            Some("boolean") => type_guess(&core("CheckboxType"), PhpArray::new(), HIGH_CONFIDENCE),
            Some("datetime" | "datetimetz" | "vardatetime") => {
                type_guess(&core("DateTimeType"), PhpArray::new(), HIGH_CONFIDENCE)
            }
            Some("datetime_immutable" | "datetimetz_immutable") => {
                type_guess(&core("DateTimeType"), immutable(), HIGH_CONFIDENCE)
            }
            Some(date_point_type::DATE_POINT) => {
                type_guess(&core("DateTimeType"), date_point(), HIGH_CONFIDENCE)
            }
            Some("dateinterval") => {
                type_guess(&core("DateIntervalType"), PhpArray::new(), HIGH_CONFIDENCE)
            }
            Some("date") => type_guess(&core("DateType"), PhpArray::new(), HIGH_CONFIDENCE),
            Some("date_immutable") => type_guess(&core("DateType"), immutable(), HIGH_CONFIDENCE),
            Some(date_point_type::DAY_POINT) => {
                type_guess(&core("DateType"), date_point(), HIGH_CONFIDENCE)
            }
            Some("time") => type_guess(&core("TimeType"), PhpArray::new(), HIGH_CONFIDENCE),
            Some("time_immutable") => type_guess(&core("TimeType"), immutable(), HIGH_CONFIDENCE),
            Some(date_point_type::TIME_POINT) => {
                type_guess(&core("TimeType"), date_point(), HIGH_CONFIDENCE)
            }
            Some("decimal") => type_guess(
                &core("NumberType"),
                php_array!["input" => "string"],
                MEDIUM_CONFIDENCE,
            ),
            Some("float") => type_guess(&core("NumberType"), PhpArray::new(), MEDIUM_CONFIDENCE),
            Some("integer" | "bigint" | "smallint") => {
                type_guess(&core("IntegerType"), PhpArray::new(), MEDIUM_CONFIDENCE)
            }
            Some("string") => type_guess(&core("TextType"), PhpArray::new(), MEDIUM_CONFIDENCE),
            Some("text") => type_guess(&core("TextareaType"), PhpArray::new(), MEDIUM_CONFIDENCE),
            _ => type_guess(&core("TextType"), PhpArray::new(), LOW_CONFIDENCE),
        }
    }

    fn guess_required(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        let Some((class_metadata, _)) = self.get_metadata(class)? else {
            return Ok(None);
        };

        // Check whether the field exists and is nullable or not
        if class_metadata.has_field_mapping(property) {
            if !class_metadata.is_nullable(property).map_err(Error::php)?
                && class_metadata.get_type_of_field(property).as_deref() != Some("boolean")
            {
                return value_guess(Value::Bool(true), HIGH_CONFIDENCE);
            }

            return value_guess(Value::Bool(false), MEDIUM_CONFIDENCE);
        }

        // Check whether the association exists, is a to-one association and its
        // join column is nullable or not
        if class_metadata.is_association_with_single_join_column(property) {
            return match class_metadata
                .first_join_column_nullable(property)
                .map_err(Error::php)?
            {
                // The "nullable" option defaults to true, in that case the
                // field should not be required.
                None => value_guess(Value::Bool(false), HIGH_CONFIDENCE),
                Some(nullable) => value_guess(Value::Bool(!nullable), HIGH_CONFIDENCE),
            };
        }

        Ok(None)
    }

    fn guess_max_length(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        if let Some((metadata, _)) = self.get_metadata(class)?
            && metadata.has_field_mapping(property)
        {
            if let Some(length) = metadata.field_length(property).map_err(Error::php)? {
                return value_guess(Value::Int(length), HIGH_CONFIDENCE);
            }

            if matches!(
                metadata.get_type_of_field(property).as_deref(),
                Some("decimal" | "float")
            ) {
                return value_guess(Value::Null, MEDIUM_CONFIDENCE);
            }
        }

        Ok(None)
    }

    fn guess_pattern(&self, class: &str, property: &str) -> Result<Option<Arc<ValueGuess>>, Error> {
        if let Some((metadata, _)) = self.get_metadata(class)?
            && metadata.has_field_mapping(property)
            && matches!(
                metadata.get_type_of_field(property).as_deref(),
                Some("decimal" | "float")
            )
        {
            return value_guess(Value::Null, MEDIUM_CONFIDENCE);
        }

        Ok(None)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
