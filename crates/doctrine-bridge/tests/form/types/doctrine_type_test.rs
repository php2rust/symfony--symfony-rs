//! `DoctrineType` for a manager that is not the ORM's: what its loader
//! gets as the query builder.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_bridge::form::choice_list::EntityLoaderRef;
use php2rs_rustfony_doctrine_bridge::form::types::doctrine_type::{
    DoctrineType, DoctrineTypeLoader,
};
use php2rs_rustfony_doctrine_bridge::form::values::{ObjectManagerObject, ObjectRepositoryObject};
use php2rust_doctrine_orm::mapping::class_metadata::ClassMetadata;
use php2rust_doctrine_persistence::ObjectManager;
use symfony_form::callable::Callable;
use symfony_form::exception::Error;
use symfony_options_resolver::OptionsResolver;

use crate::mocks::{MockEntityLoader, MockRepository, StubObjectManager, StubRegistry};

const CLASS: &str = "stdClass";

/// Records the query builders; `repository` replaces the default one.
#[derive(Default)]
struct Loader {
    repository: Option<Value>,
    query_builders: Arc<Mutex<Vec<Value>>>,
}

impl DoctrineTypeLoader for Loader {
    fn get_loader(
        &self,
        _manager: &Arc<dyn ObjectManager>,
        query_builder: &Value,
        _class: &str,
    ) -> Result<EntityLoaderRef, Error> {
        self.query_builders
            .lock()
            .unwrap()
            .push(query_builder.clone());
        Ok(Arc::new(MockEntityLoader::default()))
    }

    fn get_repository(
        &self,
        manager: &Arc<dyn ObjectManager>,
        class: &str,
    ) -> Result<Value, Error> {
        match &self.repository {
            Some(repository) => Ok(repository.clone()),
            None => Ok(ObjectRepositoryObject::value(
                manager.get_repository(class).map_err(Error::php)?,
            )),
        }
    }
}

/// The document repository of a manager: `createQueryBuilder()` answers
/// the alias.
#[derive(Debug)]
struct DocumentRepository;

impl php2rs_compatibility_tools::value::value::PhpObject for DocumentRepository {
    fn class(&self) -> &'static str {
        "DocumentRepository"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "createQueryBuilder").then(|| Ok(Value::from(PhpArray::list(arguments.to_vec()))))
    }
}

/// The query builder the loader gets for the option `query_builder`.
fn loaded_query_builder(repository: Option<Value>, query_builder: Value) -> Value {
    let manager: Arc<dyn ObjectManager> = Arc::new(StubObjectManager {
        repository: Arc::new(MockRepository::default()),
        metadata: Arc::new(ClassMetadata::new(CLASS, None, None)),
    });
    let query_builders = Arc::new(Mutex::new(Vec::new()));
    let doctrine_type = DoctrineType::new(
        Arc::new(StubRegistry::default()),
        Loader {
            repository,
            query_builders: Arc::clone(&query_builders),
        },
    );
    let resolver = OptionsResolver::new();
    doctrine_type.configure_options(&resolver).unwrap();
    resolver
        .resolve(&php_array![
            "em" => ObjectManagerObject::value(&manager),
            "class" => CLASS,
            "query_builder" => query_builder,
        ])
        .unwrap();
    let query_builders = std::mem::take(&mut *query_builders.lock().unwrap());
    assert_eq!(1, query_builders.len());
    query_builders.into_iter().next().unwrap()
}

#[test]
fn a_query_builder_reaches_the_loader() {
    let query_builder =
        php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new());
    assert_eq!(
        query_builder,
        loaded_query_builder(None, query_builder.clone())
    );
}

#[test]
fn a_callable_gets_the_repository_of_the_manager() {
    let class_name = Callable::new(|arguments| {
        let repository = arguments.first().and_then(Value::as_object).unwrap();
        repository
            .call_method("getClassName", &[])
            .unwrap()
            .map_err(Error::php)
    });
    assert_eq!(
        Value::from("stdClass"),
        loaded_query_builder(None, class_name.to_value())
    );
}

#[test]
fn the_default_query_builder_is_the_repositorys() {
    assert_eq!(
        Value::from(PhpArray::list([Value::from("e")])),
        loaded_query_builder(Some(Value::new_object(DocumentRepository)), Value::Null)
    );
    assert_eq!(Value::Null, loaded_query_builder(None, Value::Null));
}
