//! Port of Symfony\Bridge\Doctrine\Tests\DataCollector\DoctrineDataCollectorTest.
//!
//! The clock is mocked at 1500000000 (`ClockMock::withClockMock()`), so
//! `usleep()` moves it on. `unserialize(serialize($c))` is the collector
//! made again from its `__serialize()` data. The registry stub gives no
//! connection: its platform is only read for a type given by name, which
//! these queries do not have.
//!
//! Upstream: symfony/doctrine-bridge Tests/DataCollector/DoctrineDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::MockClock;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_bridge::data_collector::DoctrineDataCollector;
use php2rs_rustfony_doctrine_bridge::middleware::debug::{DebugDataHolder, Query, parameter_type};
use php2rust_doctrine_dbal::types::{IntegerType, TypeArgument, TypeRegistry};
use php2rust_doctrine_dbal::{Configuration, DriverManager, ParameterType};
use php2rust_doctrine_persistence::{
    Connection, ConnectionRegistry, ManagerRegistry, ObjectManager, ObjectRepository,
};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::DataCollectorInterface;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::{
    Find, ProfileRef, ProfiledCollector, Profiler, ProfilerStorageInterface,
};
use symfony_var_dumper::Data;

/// `createStub(ManagerRegistry::class)` with the connection and manager
/// names of the test, and a connection when the test has one.
#[derive(Default)]
struct StubRegistry {
    connection: Option<Connection>,
}

impl ConnectionRegistry for StubRegistry {
    fn get_default_connection_name(&self) -> String {
        "default".to_owned()
    }

    fn get_connection(&self, _name: Option<&str>) -> Result<Connection, Thrown> {
        self.connection
            .clone()
            .ok_or_else(|| Thrown::new("LogicException", "no connection", 0))
    }

    fn get_connections(&self) -> Result<Vec<(String, Connection)>, Thrown> {
        Ok(Vec::new())
    }

    fn get_connection_names(&self) -> Vec<(String, String)> {
        vec![(
            "default".to_owned(),
            "doctrine.dbal.default_connection".to_owned(),
        )]
    }
}

impl ManagerRegistry for StubRegistry {
    fn get_default_manager_name(&self) -> String {
        "default".to_owned()
    }

    fn get_manager(&self, _name: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        Err(Thrown::new("LogicException", "no manager", 0))
    }

    fn get_managers(&self) -> Result<Vec<(String, Arc<dyn ObjectManager>)>, Thrown> {
        Ok(Vec::new())
    }

    fn reset_manager(&self, name: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        self.get_manager(name)
    }

    fn get_manager_names(&self) -> Vec<(String, String)> {
        vec![(
            "default".to_owned(),
            "doctrine.orm.default_entity_manager".to_owned(),
        )]
    }

    fn get_repository(
        &self,
        _persistent_object: &str,
        _persistent_manager_name: Option<&str>,
    ) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        Err(Thrown::new("LogicException", "no repository", 0))
    }

    fn get_manager_for_class(
        &self,
        _class: &str,
    ) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        Ok(None)
    }
}

/// A query of the test: its SQL, parameters and `executionMS`.
struct QueryData {
    sql: &'static str,
    params: Value,
    execution_ms: f64,
}

fn query(sql: &'static str, params: Value, execution_ms: f64) -> QueryData {
    QueryData {
        sql,
        params,
        execution_ms,
    }
}

/// `setUp()`: the mocked clock, for the whole test.
fn set_up() -> MockClock {
    php2rs_compatibility_tools::value::clock::mock_at(1_500_000_000.0)
}

/// `createCollector($queries)`, then `collect()` and
/// `unserialize(serialize($c))`.
fn collected(queries: &[QueryData]) -> DoctrineDataCollector {
    let mut c = create_collector(queries).0;
    c.collect(&Request::default(), &Response::default(), None);
    round_trip(&c)
}

fn round_trip(c: &DoctrineDataCollector) -> DoctrineDataCollector {
    DoctrineDataCollector::from_serialized(
        Arc::new(StubRegistry::default()),
        Arc::new(DebugDataHolder::new()),
        &c.serialize(),
    )
}

/// `createCollector($queries)`.
fn create_collector(queries: &[QueryData]) -> (DoctrineDataCollector, Arc<DebugDataHolder>) {
    let debug_data_holder = Arc::new(DebugDataHolder::new());
    let collector = DoctrineDataCollector::new(
        Arc::new(StubRegistry::default()),
        Arc::clone(&debug_data_holder),
    );
    for query_data in queries {
        let mut query = Query::new(query_data.sql);
        if let Value::Array(params) = &query_data.params {
            for (key, value) in params.iter() {
                let key = match key {
                    Key::Int(key) => Key::Int(key + 1),
                    Key::Str(_) => key.clone(),
                };
                // `$queryData['type']` is never set: each type is STRING.
                query.set_value(&key, value.clone(), parameter_type(ParameterType::String));
            }
        }

        query.start();

        debug_data_holder.add_query("default", &query);

        #[expect(
            clippy::cast_possible_truncation,
            reason = "usleep() takes the microseconds as an int"
        )]
        php2rs_compatibility_tools::value::clock::usleep(
            (query_data.execution_ms * 1_000_000.0) as i64,
        );
        query.stop();
    }

    (collector, debug_data_holder)
}

fn names(name: &str, id: &str) -> PhpArray {
    let mut array = PhpArray::new();
    array.insert(name, Value::from(id));
    array
}

/// `$c->getQueries()['default'][$i]`.
fn collected_query(c: &DoctrineDataCollector, i: i64) -> PhpArray {
    let Some(Value::Array(queries)) = c.get_queries().get(&Key::from("default")).cloned() else {
        panic!("no queries of the default connection");
    };
    match queries.get(&Key::Int(i)) {
        Some(Value::Array(query)) => query.clone(),
        _ => panic!("no query {i}"),
    }
}

fn query_field(query: &PhpArray, name: &str) -> Value {
    query.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

/// `$query['params']` as the `Data` of the clone.
fn params(query: &PhpArray) -> Data {
    Data::from_value(&query_field(query, "params"))
        .cloned()
        .expect("params is a Data")
}

/// `assertEquals($expected, $actual)` for a float (PHPUnit's delta of
/// 1e-10), or `assertEqualsWithDelta()`.
fn equals_with_delta(expected: f64, actual: f64, delta: f64) -> bool {
    (expected - actual).abs() <= delta
}

fn no_params() -> Value {
    Value::Array(PhpArray::new())
}

fn table_query(table: &'static str, execution_ms: f64) -> QueryData {
    let sql = match table {
        "table1" => "SELECT * FROM table1",
        "table2" => "SELECT * FROM table2",
        _ => "SELECT * FROM table3",
    };
    query(sql, no_params(), execution_ms)
}

#[rstest]
fn testCollectConnections() {
    let _clock = set_up();
    let c = collected(&[]);
    assert_eq!(
        names("default", "doctrine.dbal.default_connection"),
        c.get_connections()
    );
}

#[rstest]
fn testCollectManagers() {
    let _clock = set_up();
    let c = collected(&[]);
    assert_eq!(
        names("default", "doctrine.orm.default_entity_manager"),
        c.get_managers()
    );
}

#[rstest]
#[case::no_query(vec![], 0)]
#[case::one_query(vec![table_query("table1", 0.0)], 1)]
fn testCollectQueryCount(#[case] queries: Vec<QueryData>, #[case] expected: i64) {
    let _clock = set_up();
    assert_eq!(expected, collected(&queries).get_query_count());
}

#[rstest]
#[case::no_query(vec![], 0.0)]
#[case::one_query(vec![table_query("table1", 1.0)], 1.0)]
#[case::two_queries(vec![table_query("table1", 1.0), table_query("table2", 2.0)], 3.0)]
fn testCollectTime(#[case] queries: Vec<QueryData>, #[case] expected: f64) {
    let _clock = set_up();
    let time = collected(&queries).get_time();
    assert!(equals_with_delta(expected, time, 1e-10), "{time}");
}

#[rstest]
#[case::one_query(vec![table_query("table1", 0.23)], 0.23)]
#[case::two_queries(vec![table_query("table1", 1.02), table_query("table2", 0.75)], 1.77)]
#[case::three_queries(
    vec![table_query("table1", 0.15), table_query("table2", 0.32), table_query("table3", 0.07)],
    0.54
)]
fn testCollectTimeWithFloatExecutionMS(#[case] queries: Vec<QueryData>, #[case] expected: f64) {
    let _clock = set_up();
    let time = collected(&queries).get_time();
    assert!(equals_with_delta(expected, time, 0.01), "{time}");
}

#[rstest]
fn testCollectQueryWithNoTypes() {
    let _clock = set_up();
    let c = collected(&[query(
        "SET sql_mode=(SELECT REPLACE(@@sql_mode, 'ONLY_FULL_GROUP_BY', ''))",
        no_params(),
        1.0,
    )]);
    assert_eq!(
        Value::Array(PhpArray::new()),
        query_field(&collected_query(&c, 0), "types")
    );
}

#[rstest]
fn testReset() {
    let _clock = set_up();
    let (mut c, _holder) = create_collector(&[table_query("table1", 1.0)]);
    c.collect(&Request::default(), &Response::default(), None);

    DataCollectorInterface::reset(&mut c);
    c.collect(&Request::default(), &Response::default(), None);
    let c = round_trip(&c);

    assert_eq!(PhpArray::new(), c.get_queries());
}

/// `paramProvider()`.
fn param(name: &str) -> Value {
    match name {
        "string" => Value::from("some value"),
        "int" => Value::Int(1),
        "bool" => Value::Bool(true),
        _ => Value::Null,
    }
}

/// The checks of `testCollectQueries()` and `testSerialization()`: the
/// first parameter (a scalar, so `Data` gives it as it is), and the query
/// is explainable and runnable.
fn collected_param(name: &str) -> (Value, Value, Value) {
    let c = collected(&[query(
        "SELECT * FROM table1 WHERE field1 = ?1",
        Value::Array(PhpArray::list([param(name)])),
        1.0,
    )]);
    let query = collected_query(&c, 0);
    (
        params(&query).get(&Key::Int(0)),
        query_field(&query, "explainable"),
        query_field(&query, "runnable"),
    )
}

#[rstest]
#[case::string("string", Value::from("some value"))]
#[case::int("int", Value::Int(1))]
#[case::bool("bool", Value::Bool(true))]
#[case::null("null", Value::Null)]
fn testCollectQueries(#[case] name: &str, #[case] expected: Value) {
    let _clock = set_up();
    assert_eq!(
        (expected, Value::Bool(true), Value::Bool(true)),
        collected_param(name)
    );
}

#[rstest]
fn testCollectQueryWithNoParams() {
    let _clock = set_up();
    let c = collected(&[
        table_query("table1", 1.0),
        query("SELECT * FROM table1", Value::Null, 1.0),
    ]);
    let checks = |i| {
        let query = collected_query(&c, i);
        (
            params(&query).get_value(false),
            query_field(&query, "explainable"),
            query_field(&query, "runnable"),
        )
    };
    let expected = (
        Value::Array(PhpArray::new()),
        Value::Bool(true),
        Value::Bool(true),
    );
    assert_eq!(vec![expected.clone(), expected], vec![checks(0), checks(1)]);
}

#[rstest]
#[case::string("string", Value::from("some value"))]
#[case::int("int", Value::Int(1))]
#[case::bool("bool", Value::Bool(true))]
#[case::null("null", Value::Null)]
fn testSerialization(#[case] name: &str, #[case] expected: Value) {
    let _clock = set_up();
    assert_eq!(
        (expected, Value::Bool(true), Value::Bool(true)),
        collected_param(name)
    );
}

/// Not upstream's: the type of a parameter comes from the type provider of
/// the connection.
#[test]
fn reads_the_types_of_the_connection() {
    let _clock = set_up();
    let types = [(
        "only_here".to_owned(),
        TypeArgument::Instance(Arc::new(IntegerType)),
    )];
    let mut config = Configuration::new();
    config.set_type_provider(Arc::new(TypeRegistry::with_types(types).unwrap()));
    let connection =
        DriverManager::get_connection(php_array!["driver" => "pdo_sqlite"], Some(config)).unwrap();
    let registry = StubRegistry {
        connection: Some(Arc::new(connection)),
    };
    let debug_data_holder = Arc::new(DebugDataHolder::new());
    let mut c = DoctrineDataCollector::new(Arc::new(registry), Arc::clone(&debug_data_holder));
    let mut query = Query::new("SELECT * FROM table1 WHERE field1 = ?1");
    query.set_value(&Key::Int(1), Value::Int(1), Value::from("only_here"));
    query.start();
    debug_data_holder.add_query("default", &query);
    query.stop();

    c.collect(&Request::default(), &Response::default(), None);

    assert_eq!(
        php_array![parameter_type(ParameterType::Integer)],
        *collected_query(&c, 0)
            .get(&Key::from("types"))
            .and_then(Value::as_array)
            .unwrap()
    );
}

/// `createStub(ProfilerStorageInterface::class)`.
#[derive(Debug)]
struct StubStorage;

impl ProfilerStorageInterface for StubStorage {
    fn class(&self) -> &'static str {
        "ProfilerStorageInterface_Stub"
    }

    fn find(&self, _criteria: &Find<'_>) -> Result<Vec<PhpArray>, Throwable> {
        Ok(Vec::new())
    }

    fn read(&self, _token: &str) -> Result<Option<ProfileRef>, Throwable> {
        Ok(None)
    }

    fn write(&self, _profile: &ProfileRef) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn purge(&self) {}
}

/// `createProfiler($holder)`.
fn create_profiler(holder: &Arc<DebugDataHolder>) -> Profiler {
    let registry = Arc::new(StubRegistry::default());
    let mut profiler = Profiler::new(Arc::new(StubStorage), None, true);
    profiler.add(collector(Box::new(DoctrineDataCollector::new(
        registry,
        Arc::clone(holder),
    ))));
    profiler
}

fn add_query(holder: &DebugDataHolder, sql: &str) {
    holder.add_query("default", &Query::new(sql));
}

/// `$profiler->collect(new Request(), new Response())`.
fn collect_profile(profiler: &Profiler) -> ProfileRef {
    let request = RequestHandle::new(Request::default());
    profiler
        .collect(&request, &mut Response::default(), None)
        .unwrap()
        .unwrap()
}

/// The SQL of the queries of a profile.
fn sql_of(profile: &ProfileRef) -> Vec<String> {
    let collector = profile.get_collector("db").unwrap();
    let collector = collector.lock().unwrap();
    let collector = collector
        .as_any()
        .downcast_ref::<DoctrineDataCollector>()
        .unwrap();
    let queries = collector.get_queries();
    let Some(Value::Array(queries)) = queries.get(&Key::from("default")) else {
        return Vec::new();
    };
    let sql: Vec<String> = queries
        .values()
        .map(|query| match query {
            Value::Array(query) => query_field(query, "sql")
                .to_php_string()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        collector.get_query_count(),
        i64::try_from(sql.len()).unwrap()
    );
    sql
}

#[rstest]
fn testQueriesDuringTerminationAreCollectedOnlyForTheLatestProfile() {
    let holder = Arc::new(DebugDataHolder::default());
    let mut profiler = create_profiler(&holder);

    add_query(&holder, "SELECT 1");
    let child_profile = collect_profile(&profiler);
    add_query(&holder, "SELECT 2");
    let main_profile = collect_profile(&profiler);
    add_query(&holder, "SELECT 3");

    profiler.save_profile(&child_profile).unwrap();
    profiler.save_profile(&main_profile).unwrap();

    assert_eq!(vec!["SELECT 1"], sql_of(&child_profile));
    assert_eq!(
        vec!["SELECT 1", "SELECT 2", "SELECT 3"],
        sql_of(&main_profile)
    );

    profiler.reset();
    add_query(&holder, "SELECT 4");
    let next_profile = collect_profile(&profiler);
    profiler.save_profile(&next_profile).unwrap();

    assert_eq!(vec!["SELECT 4"], sql_of(&next_profile));
}

#[rstest]
fn testResetBeforeSavingKeepsThePreviousProfileQueries() {
    let holder = Arc::new(DebugDataHolder::default());
    let mut profiler = create_profiler(&holder);

    add_query(&holder, "SELECT 1");
    let first_profile = collect_profile(&profiler);

    profiler.reset();
    add_query(&holder, "SELECT 2");
    let second_profile = collect_profile(&profiler);
    profiler.save_profile(&first_profile).unwrap();
    profiler.save_profile(&second_profile).unwrap();

    assert_eq!(vec!["SELECT 1"], sql_of(&first_profile));
    assert_eq!(vec!["SELECT 2"], sql_of(&second_profile));
}
