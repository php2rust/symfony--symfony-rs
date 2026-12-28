//! Port of `DataCollector\DoctrineDataCollector`: the queries that the
//! debug middleware recorded, for the profiler.
//!
//! A query type given as a name is looked up in the DBAL type registry
//! (`Type::getType()`); a name that is not registered leaves the parameter
//! as it is, where PHP throws out of `collect()`. The connection of the
//! registry is used for the platform only when it is a DBAL
//! [`Connection`]. A class has no source file, so the caster of an
//! [`ObjectParameter`] always removes the `file` and `line` attributes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge DataCollector/DoctrineDataCollector.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::{Configuration, Connection};
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_persistence::ManagerRegistry;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::template_getters;
use symfony_var_dumper::caster::caster::Caster;
use symfony_var_dumper::{CasterFn, caster};

use super::object_parameter::{self, ObjectParameter};
use crate::middleware::debug::{DebugDataHolder, parameter_type};

/// `DoctrineDataCollector::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\DataCollector\\DoctrineDataCollector";

/// `DoctrineDataCollector`.
#[derive(Clone)]
pub struct DoctrineDataCollector {
    base: DataCollector,
    registry: Arc<dyn ManagerRegistry>,
    debug_data_holder: Arc<DebugDataHolder>,
    connections: PhpArray,
    managers: PhpArray,
    /// The number of `collect()` calls since the last `reset()`, which the
    /// clones of the collector share.
    collect_state: Option<Arc<AtomicUsize>>,
    collect_index: usize,
}

impl fmt::Debug for DoctrineDataCollector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineDataCollector")
            .field("base", &self.base)
            .field("connections", &self.connections)
            .field("managers", &self.managers)
            .finish_non_exhaustive()
    }
}

/// Names to service ids, as an array.
fn names(names: Vec<(String, String)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, id) in names {
        array.insert(Key::from(name.as_str()), Value::string(id.as_str()));
    }
    array
}

/// `$o->getError()->getMessage()`.
fn error_message(error: &php2rs_compatibility_tools::value::Object) -> Value {
    error
        .call_method("getMessage", &[])
        .and_then(Result::ok)
        .unwrap_or(Value::Null)
}

impl DoctrineDataCollector {
    /// `new DoctrineDataCollector($registry, $debugDataHolder)`.
    #[must_use]
    pub fn new(
        registry: Arc<dyn ManagerRegistry>,
        debug_data_holder: Arc<DebugDataHolder>,
    ) -> Self {
        let connections = names(registry.get_connection_names());
        let managers = names(registry.get_manager_names());
        Self {
            base: DataCollector::new(),
            registry,
            debug_data_holder,
            connections,
            managers,
            collect_state: None,
            collect_index: 0,
        }
    }

    /// The collector made again from its `__serialize()` data.
    #[must_use]
    pub fn from_serialized(
        registry: Arc<dyn ManagerRegistry>,
        debug_data_holder: Arc<DebugDataHolder>,
        data: &PhpArray,
    ) -> Self {
        let mut collector = Self::new(registry, debug_data_holder);
        collector.base.unserialize(data);
        collector
    }

    fn data(&self, key: &str) -> Value {
        match &self.base.data {
            Value::Array(data) => data.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        }
    }

    fn data_array(&self, key: &str) -> PhpArray {
        match self.data(key) {
            Value::Array(array) => array,
            _ => PhpArray::new(),
        }
    }

    fn collect_queries(&mut self) -> PhpArray {
        let mut queries = PhpArray::new();
        for (name, data) in self.debug_data_holder.get_data().iter() {
            let Value::Array(data) = data else {
                continue;
            };
            let name_str = match name {
                Key::Str(name) => name.to_string_lossy().into_owned(),
                Key::Int(name) => name.to_string(),
            };
            queries.insert(
                name.clone(),
                Value::Array(self.sanitize_queries(&name_str, data)),
            );
        }
        queries
    }

    /// `getManagers()`.
    #[must_use]
    pub fn get_managers(&self) -> PhpArray {
        self.data_array("managers")
    }

    /// `getConnections()`.
    #[must_use]
    pub fn get_connections(&self) -> PhpArray {
        self.data_array("connections")
    }

    /// `getQueryCount()`.
    #[must_use]
    pub fn get_query_count(&self) -> i64 {
        self.data_array("queries")
            .iter()
            .map(|(_, queries)| match queries {
                Value::Array(queries) => i64::try_from(queries.len()).unwrap_or(i64::MAX),
                _ => 1,
            })
            .sum()
    }

    /// `getQueries()`.
    #[must_use]
    pub fn get_queries(&self) -> PhpArray {
        self.data_array("queries")
    }

    /// `getTime()`: the sum of the `executionMS` of the queries.
    #[must_use]
    pub fn get_time(&self) -> f64 {
        let mut time = 0.0;
        for (_, queries) in self.data_array("queries").iter() {
            let Value::Array(queries) = queries else {
                continue;
            };
            for (_, query) in queries.iter() {
                if let Value::Array(query) = query
                    && let Some(execution) = query.get(&Key::from("executionMS"))
                {
                    time += php2rs_compatibility_tools::value::ops::to_float(execution);
                }
            }
        }
        time
    }

    /// `getCasters()`: the casters of `DataCollector`, and the one of
    /// [`ObjectParameter`].
    #[must_use]
    pub fn get_casters() -> Vec<(String, CasterFn)> {
        let mut casters = DataCollector::get_casters();
        casters.push((
            object_parameter::CLASS.to_owned(),
            caster(|value, _a, stub, _is_nested, _filter| {
                let Value::Object(object) = value else {
                    return Ok(PhpArray::new());
                };
                let Some(o) = object.downcast_ref::<ObjectParameter>() else {
                    return Ok(PhpArray::new());
                };
                stub.class = Value::string(o.get_class());
                stub.value = Value::Object(o.get_object().clone());
                stub.attr.remove(&Key::from("file"));
                stub.attr.remove(&Key::from("line"));

                let virtual_key = |name: &str| {
                    Key::from_bytes(&[Caster::PREFIX_VIRTUAL.as_bytes(), name.as_bytes()].concat())
                };
                let mut a = PhpArray::new();
                if let Some(error) = o.get_error() {
                    a.insert(virtual_key("⚠"), error_message(error));
                } else if o.is_stringable() {
                    let string = o.get_object().to_php_string().unwrap_or_default();
                    a.insert(virtual_key("__toString()"), Value::String(string));
                } else {
                    a.insert(
                        virtual_key("⚠"),
                        Value::string(
                            format!(
                                "Object of class \"{}\" could not be converted to string.",
                                o.get_class()
                            )
                            .as_str(),
                        ),
                    );
                }
                Ok(a)
            }),
        ));
        casters
    }

    fn sanitize_queries(&mut self, connection_name: &str, queries: &PhpArray) -> PhpArray {
        queries
            .iter()
            .map(|(i, query)| {
                let query = match query {
                    Value::Array(query) => {
                        Value::Array(self.sanitize_query(connection_name, query.clone()))
                    }
                    other => other.clone(),
                };
                (i.clone(), query)
            })
            .collect()
    }

    fn sanitize_query(&mut self, connection_name: &str, mut query: PhpArray) -> PhpArray {
        query.insert("explainable", Value::Bool(true));
        query.insert("runnable", Value::Bool(true));
        let params = match query.get(&Key::from("params")) {
            None | Some(Value::Null) => PhpArray::new(),
            Some(Value::Array(params)) => params.clone(),
            Some(param) => PhpArray::list([param.clone()]),
        };
        let mut types = match query.get(&Key::from("types")) {
            Some(Value::Array(types)) => types.clone(),
            _ => PhpArray::new(),
        };
        let connection = self.registry.get_connection(Some(connection_name)).ok();
        let connection = connection.as_ref().and_then(|connection| {
            connection.downcast_ref::<Connection>().or_else(|| {
                connection
                    .downcast_ref::<Arc<Connection>>()
                    .map(AsRef::as_ref)
            })
        });

        // doctrine/dbal deprecates the static registry for a provider on the configuration
        let type_provider = connection.map_or_else(
            || Configuration::new().get_type_provider(),
            |connection| connection.get_configuration().get_type_provider(),
        );

        let mut sanitized = PhpArray::new();
        for (j, param) in params.iter() {
            let mut param = param.clone();
            if let Some(Value::String(name)) = types.get(j)
                && let Ok(r#type) = type_provider.get(&name.to_string_lossy())
            {
                types.insert(j.clone(), parameter_type(r#type.get_binding_type()));
                if let Some(platform) = connection.and_then(platform)
                    && let Ok(converted) = r#type.convert_to_database_value(&param, platform)
                {
                    param = converted;
                }
            }

            let (value, explainable, runnable) = sanitize_param(&param);
            sanitized.insert(j.clone(), value);
            if !explainable {
                query.insert("explainable", Value::Bool(false));
            }
            if !runnable {
                query.insert("runnable", Value::Bool(false));
            }
        }
        query.insert("types", Value::Array(types));

        let params = self
            .base
            .clone_var_with(&Value::Array(sanitized), Self::get_casters());
        query.insert("params", params.to_value());
        query
    }
}

/// `$connection->getDatabasePlatform()`.
fn platform(connection: &Connection) -> Option<&dyn AbstractPlatform> {
    run_now(async {
        Ok(connection
            .get_database_platform()
            .await
            .ok()
            .map(|platform| platform as &dyn AbstractPlatform))
    })
    .ok()
    .flatten()
}

/// `sanitizeParam($var, null)`: the sanitized value, whether the original
/// value was kept (the query can be explained with it), and whether the
/// query can be run with it.
fn sanitize_param(var: &Value) -> (Value, bool, bool) {
    match var {
        Value::Object(object) => {
            let o = ObjectParameter::new(object.clone(), None);
            let runnable = o.is_stringable();
            (Value::new_object(o), false, runnable)
        }
        Value::Array(array) => {
            let mut a = PhpArray::new();
            let (mut explainable, mut runnable) = (true, true);
            for (k, v) in array.iter() {
                let (value, e, r) = sanitize_param(v);
                explainable = explainable && e;
                runnable = runnable && r;
                a.insert(k.clone(), value);
            }
            (Value::Array(a), explainable, runnable)
        }
        Value::Resource(resource) => (
            Value::string(
                format!(
                    "/* Resource({}) */",
                    php2rs_compatibility_tools::value::stream::get_resource_type(resource)
                )
                .as_str(),
            ),
            false,
            false,
        ),
        _ => (var.clone(), true, true),
    }
}

impl DataCollectorInterface for DoctrineDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        let state = self.collect_state.get_or_insert_default();
        self.collect_index = state.fetch_add(1, Ordering::SeqCst) + 1;
        let mut data = PhpArray::new();
        data.insert("queries", Value::Array(self.collect_queries()));
        data.insert("connections", Value::Array(self.connections.clone()));
        data.insert("managers", Value::Array(self.managers.clone()));
        self.base.data = Value::Array(data);
    }

    fn get_name(&self) -> String {
        "db".to_owned()
    }

    fn reset(&mut self) {
        if let Some(state) = self.collect_state.take() {
            state.store(0, Ordering::SeqCst);
        }
        self.base.reset();
        self.debug_data_holder.reset();
    }
}

impl LateDataCollectorInterface for DoctrineDataCollector {
    fn late_collect(&mut self) {
        let is_latest = self
            .collect_state
            .as_ref()
            .is_some_and(|state| state.load(Ordering::SeqCst) == self.collect_index);
        if is_latest {
            let queries = Value::Array(self.collect_queries());
            if let Value::Array(data) = &mut self.base.data {
                data.insert("queries", queries);
            }
        }
    }
}

impl ProfiledCollector for DoctrineDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    template_getters! { self, _arguments;
        "getManagers" => Value::Array(self.get_managers()),
        "getConnections" => Value::Array(self.get_connections()),
        "getQueryCount" => Value::Int(self.get_query_count()),
        "getQueries" => Value::Array(self.get_queries()),
        "getTime" => Value::Float(self.get_time()),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
