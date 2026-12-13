//! Port of Symfony\Bridge\Doctrine\Form\ChoiceList\DoctrineChoiceLoader.php:
//! loads choices using a Doctrine object manager.
//!
//! The value callable is known to read ids with an [`IdReader`] when it is
//! a closure bound to one (`$idReader->getIdValue(...)`, which
//! `symfony_form::callable::Callable::bound` makes), as upstream finds with
//! `ReflectionFunction::getClosureThis()`. Upstream also accepts
//! `[$idReader, 'getIdValue']` arrays and closures that use a variable
//! `$idReader`; form callables here are closures only.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Form/ChoiceList/DoctrineChoiceLoader.php
//!
//! [`IdReader`]: super::id_reader::IdReader

#![expect(
    clippy::disallowed_types,
    reason = "the object manager is a shared object (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use php2rust_doctrine_persistence::ObjectManager;
use symfony_form::callable::Callable;
use symfony_form::choice_list::ChoiceListRef;
use symfony_form::choice_list::loader::abstract_choice_loader::{
    AbstractChoiceLoader, LoadedChoices,
};
use symfony_form::choice_list::loader::choice_loader_interface::ChoiceLoaderInterface;
use symfony_form::exception::{Class, Error};

use super::entity_loader_interface::EntityLoaderRef;
use super::id_reader::{IdReaderRef, id_reader_of};

/// `DoctrineChoiceLoader::class`.
pub const DOCTRINE_CHOICE_LOADER: &str =
    "Symfony\\Bridge\\Doctrine\\Form\\ChoiceList\\DoctrineChoiceLoader";

const NOT_OPTIMIZABLE: &str = "Not defining the IdReader explicitly as a value callback when the query can be optimized is not supported.";

/// `class DoctrineChoiceLoader extends AbstractChoiceLoader`.
pub struct DoctrineChoiceLoader {
    manager: Arc<dyn ObjectManager>,
    class: String,
    id_reader: Option<IdReaderRef>,
    object_loader: Option<EntityLoaderRef>,
    choices: LoadedChoices,
}

impl std::fmt::Debug for DoctrineChoiceLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DoctrineChoiceLoader")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl DoctrineChoiceLoader {
    /// `new DoctrineChoiceLoader($manager, $class, $idReader, $objectLoader)`.
    ///
    /// Optionally, an implementation of `EntityLoaderInterface` can be
    /// passed which optimizes the object loading for one of the Doctrine
    /// mapper implementations.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for an id reader of composite ids,
    /// and what reading the class's metadata throws.
    pub fn new(
        manager: Arc<dyn ObjectManager>,
        class: &str,
        id_reader: Option<IdReaderRef>,
        object_loader: Option<EntityLoaderRef>,
    ) -> Result<Self, Error> {
        if id_reader.as_ref().is_some_and(|reader| !reader.is_single_id()) {
            return Err(Error::php(php_value::Thrown::new(
                "InvalidArgumentException",
                format!(
                    "The \"$idReader\" argument of \"{DOCTRINE_CHOICE_LOADER}::__construct\" must be null when the query cannot be optimized because of composite id fields."
                ),
                0,
            )));
        }

        let class = manager
            .get_class_metadata(class)
            .map_err(Error::php)?
            .get_name();

        Ok(Self {
            manager,
            class,
            id_reader,
            object_loader,
            choices: LoadedChoices::default(),
        })
    }
}

/// The id reader a value callable reads ids with: the object a closure is
/// bound to.
fn id_reader_of_callable(value: Option<&Callable>) -> Option<IdReaderRef> {
    id_reader_of(&value?.closure_this()?)
}

impl AbstractChoiceLoader for DoctrineChoiceLoader {
    fn load_choices(&self) -> Result<PhpArray, Error> {
        if let Some(loader) = &self.object_loader {
            return loader.get_entities();
        }
        let objects = self
            .manager
            .get_repository(&self.class)
            .and_then(|repository| repository.find_all())
            .map_err(Error::php)?;
        Ok(PhpArray::list(objects.into_iter().map(Value::Object)))
    }

    fn loaded_choices(&self) -> &LoadedChoices {
        &self.choices
    }

    fn do_load_values_for_choices(&self, choices: &PhpArray) -> Result<PhpArray, Error> {
        // Optimize performance for single-field identifiers. We already
        // know that the IDs are used as values
        // Attention: This optimization does not check choices for existence
        if self.id_reader.is_some() {
            return Err(Error::new(Class::Logic, NOT_OPTIMIZABLE));
        }

        // parent::doLoadValuesForChoices($choices)
        self.abstract_load_choice_list(None)?
            .get_values_for_choices(choices)
    }

    fn do_load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        if self.id_reader.is_some() && value.is_none() {
            return Err(Error::new(Class::Logic, NOT_OPTIMIZABLE));
        }

        let id_reader = id_reader_of_callable(value);

        // Optimize performance in case we have an object loader and
        // a single-field identifier
        if let (Some(id_reader), Some(object_loader), Some(value)) =
            (id_reader, &self.object_loader, value)
        {
            let mut objects_by_id = PhpArray::new();

            // Maintain order and indices from the given $values
            for (_, object) in object_loader
                .get_entities_by_ids(&id_reader.get_id_field(), values)?
                .iter()
            {
                let id = value.call(std::slice::from_ref(object))?;
                let key = Key::from_value(&id).unwrap_or_else(|| Key::from(""));
                objects_by_id.insert(key, object.clone());
            }

            let mut objects = PhpArray::new();
            for (i, id) in values.iter() {
                if let Some(object) = Key::from_value(id).and_then(|key| objects_by_id.get(&key)) {
                    objects.insert(i.clone(), object.clone());
                }
            }

            return Ok(objects);
        }

        // parent::doLoadChoicesForValues($values, $value)
        self.abstract_load_choice_list(value)?
            .get_choices_for_values(values)
    }
}

impl ChoiceLoaderInterface for DoctrineChoiceLoader {
    fn load_choice_list(&self, value: Option<&Callable>) -> Result<ChoiceListRef, Error> {
        self.abstract_load_choice_list(value)
    }

    fn load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.abstract_load_choices_for_values(values, value)
    }

    fn load_values_for_choices(
        &self,
        choices: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.abstract_load_values_for_choices(choices, value)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
