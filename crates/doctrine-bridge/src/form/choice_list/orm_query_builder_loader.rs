//! Port of Symfony\Bridge\Doctrine\Form\ChoiceList\ORMQueryBuilderLoader.php:
//! loads entities using a Doctrine ORM `QueryBuilder`.
//!
//! A `QueryBuilder` is bound to its thread (it is not `Send`), while a
//! loader is shared like the choice lists that use it: the loader keeps
//! what makes its builder ([`MakeQueryBuilder`], such as
//! `$repository->createQueryBuilder('e')`) and makes it for each call.
//! The query the builder makes runs through [`EntityQuery`], so that a
//! test can stand in for it, as upstream's tests mock `getQuery()`
//! ([`OrmQueryBuilderLoader::with_get_query`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Form/ChoiceList/ORMQueryBuilderLoader.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::string::strnatcmp;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::TypeProvider;
use php2rust_doctrine_dbal::{ArrayParameterType, Configuration, WrapperParameterType};
use php2rust_doctrine_orm::query::Query;
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_persistence::mapping::ClassMetadata as _;
use symfony_form::exception::Error;

use super::entity_loader_interface::EntityLoaderInterface;
use crate::types::{abstract_uid_type, platform_helper};

/// `$qb->getEntityManager()->getConnection()->getConfiguration()->getTypeProvider()`:
/// doctrine/dbal deprecates the static registry for a provider on the
/// configuration.
fn type_provider(qb: &QueryBuilder) -> Arc<dyn TypeProvider> {
    Arc::clone(qb.get_entity_manager())
        .as_entity_manager()
        .map_or_else(
            || Configuration::new().get_type_provider(),
            |em| em.get_connection().get_configuration().get_type_provider(),
        )
}

/// The part of `Doctrine\ORM\Query` the loader uses.
pub trait EntityQuery {
    /// `setParameter($key, $value, $type)`.
    ///
    /// # Errors
    ///
    /// What the query throws.
    fn set_parameter(
        &self,
        key: &str,
        value: PhpArray,
        r#type: ArrayParameterType,
    ) -> Result<(), Thrown>;

    /// `execute()`.
    ///
    /// # Errors
    ///
    /// What the query throws.
    fn execute(&self) -> Result<Value, Thrown>;

    /// `getResult()`.
    ///
    /// # Errors
    ///
    /// What the query throws.
    fn get_result(&self) -> Result<Value, Thrown>;
}

impl EntityQuery for Query {
    fn set_parameter(
        &self,
        key: &str,
        value: PhpArray,
        r#type: ArrayParameterType,
    ) -> Result<(), Thrown> {
        Self::set_parameter(self, key, value, Some(WrapperParameterType::Array(r#type)));
        Ok(())
    }

    fn execute(&self) -> Result<Value, Thrown> {
        run_now(Self::execute(self, None, None))
    }

    fn get_result(&self) -> Result<Value, Thrown> {
        run_now(Self::get_object_result(self))
    }
}

/// `$queryBuilder->getQuery()`.
pub type GetQuery =
    Arc<dyn Fn(&QueryBuilder) -> Result<Box<dyn EntityQuery>, Thrown> + Send + Sync>;

/// What makes the loader's `QueryBuilder`.
pub type MakeQueryBuilder = Arc<dyn Fn() -> Result<QueryBuilder, Thrown> + Send + Sync>;

/// `ORMQueryBuilderLoader`.
#[derive(Clone)]
pub struct OrmQueryBuilderLoader {
    query_builder: MakeQueryBuilder,
    get_query: GetQuery,
}

impl fmt::Debug for OrmQueryBuilderLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OrmQueryBuilderLoader")
            .finish_non_exhaustive()
    }
}

/// `ORMQueryBuilderLoader::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\Form\\ChoiceList\\ORMQueryBuilderLoader";

fn php(error: Thrown) -> Error {
    Error::php(error)
}

/// A query result (a list of entities) as an array.
fn entities(result: Value) -> PhpArray {
    match result {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

/// `(string) $value`.
fn string_of(value: &Value) -> Result<String, Error> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
        .ok_or_else(|| Error::unexpected_type(value, "string"))
}

/// `\is_string($v) && ctype_digit($v) || (string) $v === (string) (int) $v`.
fn is_integer_like(value: &Value) -> bool {
    if let Value::String(s) = value {
        let bytes = s.as_bytes();
        if !bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit) {
            return true;
        }
    }
    let Some(text) = value.to_php_string() else {
        return false;
    };
    let int = php2rs_compatibility_tools::value::ops::to_int(value);
    text.as_bytes() == int.to_string().as_bytes()
}

/// Whether an integer (or its text) fits in a `PostgreSQL` column of
/// `type`: `$min === (string) $v || 0 >= strnatcmp(ltrim((string) $v,
/// '-0'), $max)`.
fn fits_in_column(value: &Value, r#type: &str) -> bool {
    let (min, max): (&[u8], &[u8]) = match r#type {
        "smallint" => (b"-32768", b"32767"),
        "integer" => (b"-2147483648", b"2147483647"),
        _ => (b"-9223372036854775808", b"9223372036854775807"),
    };
    let Some(text) = value.to_php_string() else {
        return false;
    };
    let text = text.as_bytes();
    let digits = text
        .iter()
        .position(|byte| !matches!(byte, b'-' | b'0'))
        .map_or(&[][..], |start| &text[start..]);
    text == min || strnatcmp(digits, max).is_le()
}

/// `GuidType::class`.
const GUID_TYPE: &str = "Doctrine\\DBAL\\Types\\GuidType";

/// `preg_match('/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/iD', (string) $v)`.
fn is_guid(value: &Value) -> bool {
    value.to_php_string().is_some_and(|text| {
        let groups: Vec<&[u8]> = text.as_bytes().split(|&c| c == b'-').collect();
        groups.iter().map(|group| group.len()).eq([8, 4, 4, 4, 12])
            && groups.concat().iter().all(u8::is_ascii_hexdigit)
    })
}

/// The identifiers as the DBAL type `name` writes them on `platform`.
fn database_values(
    name: &str,
    types: &dyn TypeProvider,
    platform: &dyn AbstractPlatform,
    mut values: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    let doctrine_type = types
        .get(name)
        .map_err(|e| Error::php(Thrown::new("Doctrine\\DBAL\\Exception", e.to_string(), 0)))?;
    if doctrine_type.class() == GUID_TYPE
        && platform_helper::has_native_guid_type(platform)
            .map_err(|e| php(Thrown::new(e.class(), e.message().clone(), 0)))?
    {
        // This type doesn't check its values, so filter out the ones that databases with a native GUID type reject
        values.retain(is_guid);
    }

    let mut converted = Vec::new();
    for value in values {
        match doctrine_type.convert_to_database_value(&value, platform) {
            Ok(value) => converted.push(value),
            Err(e) => {
                return Err(Error::transformation_failed(format!(
                    "Failed to transform \"{}\" into \"{name}\".",
                    string_of(&value)?
                ))
                .with_previous(Error::php(Thrown::new(
                    "Doctrine\\DBAL\\Types\\ConversionException",
                    e.to_string(),
                    0,
                ))));
            }
        }
    }
    Ok(converted)
}

impl OrmQueryBuilderLoader {
    /// `new ORMQueryBuilderLoader($queryBuilder)`.
    #[must_use]
    pub fn new(query_builder: MakeQueryBuilder) -> Self {
        Self::with_get_query(
            query_builder,
            Arc::new(|qb: &QueryBuilder| Ok(Box::new(qb.get_query()?) as Box<dyn EntityQuery>)),
        )
    }

    /// A loader whose builder makes its queries with `get_query`.
    #[must_use]
    pub fn with_get_query(query_builder: MakeQueryBuilder, get_query: GetQuery) -> Self {
        Self {
            query_builder,
            get_query,
        }
    }

    /// `$this->queryBuilder`: a new builder.
    ///
    /// # Errors
    ///
    /// What making the builder throws.
    pub fn query_builder(&self) -> Result<QueryBuilder, Thrown> {
        (self.query_builder)()
    }

    fn root_entity(qb: &QueryBuilder) -> Result<String, Error> {
        qb.get_root_entities()
            .map_err(php)?
            .into_iter()
            .next()
            .ok_or_else(|| Error::new(symfony_form::exception::Class::Logic, "No root entity"))
    }
}

impl EntityLoaderInterface for OrmQueryBuilderLoader {
    fn get_entities(&self) -> Result<PhpArray, Error> {
        let query_builder = self.query_builder().map_err(php)?;
        let query = (self.get_query)(&query_builder).map_err(php)?;
        Ok(entities(query.execute().map_err(php)?))
    }

    fn get_entities_by_ids(&self, identifier: &str, values: &PhpArray) -> Result<PhpArray, Error> {
        let mut qb = self.query_builder().map_err(php)?;
        if qb.get_max_results().is_some() || 0 < qb.get_first_result() {
            // an offset or a limit would apply on results including the where clause with submitted id values
            // that could make invalid choices valid
            let mut choices = Vec::new();
            let metadata = qb
                .get_entity_manager()
                .get_class_metadata(&Self::root_entity(&qb)?)
                .map_err(php)?;
            let wanted: Vec<&Value> = values.values().collect();
            for entity in self.get_entities()?.values() {
                let Value::Object(object) = entity else {
                    continue;
                };
                let id = metadata.get_identifier_values(object).map_err(php)?;
                let id = string_of(id.values().next().unwrap_or(&Value::Bool(false)))?;
                if wanted
                    .iter()
                    .any(|v| matches!(v, Value::String(s) if s.as_bytes() == id.as_bytes()))
                {
                    choices.push(entity.clone());
                }
            }
            return Ok(PhpArray::list(choices));
        }

        let alias = qb
            .get_root_aliases()
            .map_err(php)?
            .into_iter()
            .next()
            .unwrap_or_default();
        let parameter =
            format!("ORMQueryBuilderLoader_getEntitiesByIds_{identifier}").replace('.', "_");
        let r#where = qb
            .expr()
            .r#in(&format!("{alias}.{identifier}"), format!(":{parameter}"))
            .map_err(php)?;

        // Guess type
        let entity = Self::root_entity(&qb)?;
        let metadata = qb
            .get_entity_manager()
            .get_class_metadata(&entity)
            .map_err(php)?;
        let types = type_provider(&qb);
        let r#type = metadata.get_type_of_field(identifier).map_err(php)?;
        let mut values: Vec<Value> = values.values().cloned().collect();
        let parameter_type = match r#type.as_deref() {
            Some(name @ ("integer" | "bigint" | "smallint")) => {
                // Filter out non-integer values (e.g. ""). If we don't, some
                // databases such as PostgreSQL fail.
                values.retain(is_integer_like);
                let platform = qb.get_entity_manager().get_database_platform();
                if !values.is_empty() && platform_helper::is_postgresql(platform) {
                    // PostgreSQL also fails on integers that don't fit in the column
                    values.retain(|value| fits_in_column(value, name));
                }
                ArrayParameterType::Integer
            }
            Some(name)
                if matches!(name, "ulid" | "uuid" | "guid")
                    || (types.has(name)
                        && types.get(name).is_ok_and(|r#type| {
                            abstract_uid_type::is_subclass(r#type.class())
                        })) =>
            {
                // Like above, but we just filter out empty strings.
                let mut kept = Vec::new();
                for value in values {
                    if !string_of(&value)?.is_empty() {
                        kept.push(value);
                    }
                }
                values = kept;

                // Convert values into right type
                if types.has(name) {
                    let platform = qb.get_entity_manager().get_database_platform();
                    values = database_values(name, &*types, platform, values)?;
                }
                ArrayParameterType::String
            }
            _ => ArrayParameterType::String,
        };
        if values.is_empty() {
            return Ok(PhpArray::new());
        }

        qb.and_where(vec![Value::from(r#where)]).map_err(php)?;
        let query = (self.get_query)(&qb).map_err(php)?;
        query
            .set_parameter(&parameter, PhpArray::list(values), parameter_type)
            .map_err(php)?;
        Ok(entities(query.get_result().map_err(php)?))
    }
}
