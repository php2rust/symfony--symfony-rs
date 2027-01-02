//! Port of Symfony\Bridge\Doctrine\Form: Doctrine entities in forms.
//!
//! Upstream: none

pub mod choice_list;
pub mod data_transformer;
pub mod doctrine_orm_extension;
pub mod doctrine_orm_type_guesser;
pub mod event_listener;
pub mod types;
pub mod values;

use std::sync::Once;

use php2rs_compatibility_tools::value::{Object, Thrown, Value};
use php2rust_doctrine_orm::collection_object::ArrayCollectionObject;
use php2rust_doctrine_orm::object::{EntityObject, clone_object};
use php2rust_doctrine_orm::persistent_collection::{self, PersistentCollection};

/// `clone $object` for an entity and for a collection of entities.
fn clone_of(object: &Object) -> Option<Result<Object, Thrown>> {
    let value = Value::Object(Object::clone(object));
    let is_known = object.downcast_ref::<EntityObject>().is_some()
        || PersistentCollection::from_value(&value).is_some()
        || ArrayCollectionObject::from_value(&value).is_some();
    is_known.then(|| clone_object(object))
}

/// Forms clone entities and collections with the ORM: the data of a field
/// that is not by reference is a clone, with the same entities in it.
///
/// They also know the class of the ORM's collections, which a form type can
/// name as its `data_class`.
pub(crate) fn clone_with_orm() {
    static REGISTERED: Once = Once::new();
    REGISTERED.call_once(|| {
        symfony_form::php::register_cloner(clone_of);
        symfony_form::php::declare_class(persistent_collection::CLASS);
    });
}
