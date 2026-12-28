//! Port of Symfony\Bridge\Doctrine\Form\Type\EntityType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Form/Type/EntityType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rust_doctrine_orm::query::Parameter;
use php2rust_doctrine_persistence::{ManagerRegistry, ObjectManager};
use symfony_form::callable::Callable;
use symfony_form::exception::Error;
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::{OptionClosure, OptionsResolver};

use super::doctrine_type::{
    DoctrineType, DoctrineTypeLoader, call_query_builder, closure_error, resolver_error,
};
use crate::form::choice_list::{EntityLoaderRef, OrmQueryBuilderLoader};
use crate::form::values::{QUERY_BUILDER, QueryBuilderObject};

/// `EntityType::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\Form\\Type\\EntityType";

/// The ORM methods of `EntityType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct EntityTypeLoader;

fn type_error(query_builder: &Value) -> Error {
    Error::php(Thrown::new(
        "TypeError",
        format!(
            "Expected an instance of \"{QUERY_BUILDER}\", but got \"{}\".",
            query_builder.debug_type()
        ),
        0,
    ))
}

/// `$parameter` as `parameterToArray()` gives it.
fn parameter_to_array(parameter: &Parameter) -> Value {
    Value::from(PhpArray::list([
        Value::from(parameter.get_name()),
        Value::from(format!("{:?}", parameter.get_type())),
        parameter.get_value().clone(),
    ]))
}

impl DoctrineTypeLoader for EntityTypeLoader {
    fn get_loader(
        &self,
        _manager: &Arc<dyn ObjectManager>,
        query_builder: &Value,
        _class: &str,
    ) -> Result<EntityLoaderRef, Error> {
        let make =
            QueryBuilderObject::make_of(query_builder).ok_or_else(|| type_error(query_builder))?;
        Ok(Arc::new(OrmQueryBuilderLoader::new(make)))
    }

    /// We consider two query builders with an equal SQL string and
    /// equal parameters to be equal.
    fn get_query_builder_parts_for_caching_hash(
        &self,
        query_builder: &Value,
    ) -> Result<Option<Value>, Error> {
        let make =
            QueryBuilderObject::make_of(query_builder).ok_or_else(|| type_error(query_builder))?;
        let query_builder = make().map_err(Error::php)?;
        let sql = match query_builder
            .get_query()
            .map_err(Error::php)?
            .get_sql()
            .map_err(Error::php)?
        {
            php2rust_doctrine_orm::query::exec::SqlStatements::One(sql) => Value::from(sql),
            php2rust_doctrine_orm::query::exec::SqlStatements::Many(list) => {
                Value::from(PhpArray::list(list.into_iter().map(Value::from)))
            }
        };
        let parameters = query_builder
            .get_parameters()
            .iter()
            .map(parameter_to_array);
        Ok(Some(Value::from(PhpArray::list([
            sql,
            Value::from(PhpArray::list(parameters)),
        ]))))
    }
}

/// `EntityType`.
#[derive(Debug, Clone)]
pub struct EntityType(DoctrineType<EntityTypeLoader>);

impl EntityType {
    /// `new EntityType($registry)`.
    pub fn new(registry: Arc<dyn ManagerRegistry>) -> Self {
        Self(DoctrineType::new(registry, EntityTypeLoader))
    }

    /// The `DoctrineType` part.
    #[must_use]
    pub fn doctrine_type(&self) -> &DoctrineType<EntityTypeLoader> {
        &self.0
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.0.reset();
    }
}

impl FormTypeInterface for EntityType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn get_parent(&self) -> Option<String> {
        self.0.get_parent()
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.0.build_form(builder, options)
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        self.0.configure_options(resolver)?;

        // Invoke the query builder closure so that we can cache choice lists
        // for equal query builders
        let query_builder_normalizer = OptionClosure::new(|options, query_builder| {
            let Some(callable) = Callable::from_value(&query_builder) else {
                return Ok(query_builder);
            };
            let query_builder = call_query_builder(&EntityTypeLoader, options, &callable)?;
            if !query_builder.is_null() && QueryBuilderObject::make_of(&query_builder).is_none() {
                return Err(closure_error(&Error::unexpected_type(
                    &query_builder,
                    QUERY_BUILDER,
                )));
            }
            Ok(query_builder)
        });

        (|| {
            resolver.set_normalizer("query_builder", query_builder_normalizer)?;
            resolver.set_allowed_types("query_builder", ["null", "callable", QUERY_BUILDER])?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "entity".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
