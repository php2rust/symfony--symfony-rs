//! Port of Symfony\Bridge\Doctrine\Tests\Middleware\Debug\MiddlewareTest.
//!
//! The connection is a DBAL connection on an in-memory `SQLite` database,
//! as `ORMSetup::createConfiguration()` with the middleware gives it. The
//! clock is not mocked (`ClockMock::withClockMock(false)`).
//!
//! Upstream: symfony/doctrine-bridge Tests/Middleware/Debug/MiddlewareTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::datetime::{
    DateTimeImmutable, Fields, date_default_timezone_get,
};
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::stream::{Resource, temp_stream};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_doctrine_bridge::middleware::debug::{DebugDataHolder, Middleware};
use php2rust_doctrine_dbal::{
    Configuration, Connection, DriverManager, ParameterType, ParameterTypes,
};
use php2rust_doctrine_orm::run_now::run_now;
use rstest::rstest;
use symfony_stopwatch::Stopwatch;

/// Runs a DBAL future to the end now (the `SQLite` driver never suspends).
fn block<T, E>(future: impl Future<Output = Result<T, E>>) -> Result<T, E> {
    run_now(async { Ok(future.await) }).unwrap()
}

struct Init {
    debug_data_holder: Arc<DebugDataHolder>,
    conn: Connection,
    stopwatch: Option<Arc<Stopwatch>>,
}

/// `init($withStopwatch)`.
fn init(with_stopwatch: bool) -> Init {
    let stopwatch = with_stopwatch.then(|| Arc::new(Stopwatch::new(false)));
    let debug_data_holder = Arc::new(DebugDataHolder::new());
    let mut config = Configuration::new();
    config.set_middlewares(vec![Arc::new(Middleware::new(
        Arc::clone(&debug_data_holder),
        stopwatch.clone(),
        "default",
    ))]);

    let mut params = PhpArray::new();
    params.insert("driver", Value::from("pdo_sqlite"));
    params.insert("memory", Value::Bool(true));
    let conn = DriverManager::get_connection(params, Some(config)).unwrap();

    block(conn.execute_query(
        "CREATE TABLE products (\n\tid INTEGER PRIMARY KEY,\n\tname TEXT NOT NULL,\n\tprice REAL NOT NULL,\n\tstock INTEGER NOT NULL,\n\tpicture BLOB NULL,\n\ttags TEXT NULL,\n\tcreated_at TEXT NULL\n);",
        &PhpArray::new(),
        &ParameterTypes::new(),
    ))
    .unwrap();

    Init {
        debug_data_holder,
        conn,
        stopwatch,
    }
}

/// `getResourceFromString($str)`.
fn get_resource_from_string(s: &str) -> Resource {
    temp_stream(s.as_bytes())
}

/// `$this->debugDataHolder->getData()['default'] ?? []`.
fn debug(init: &Init) -> Vec<PhpArray> {
    match init.debug_data_holder.get_data().get(&Key::from("default")) {
        Some(Value::Array(queries)) => queries
            .iter()
            .filter_map(|(_, query)| match query {
                Value::Array(query) => Some(query.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn field(query: &PhpArray, name: &str) -> Value {
    query.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

fn sql(query: &PhpArray) -> String {
    field(query, "sql")
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `$query['executionMS'] > 0`.
fn timed(query: &PhpArray) -> bool {
    matches!(field(query, "executionMS"), Value::Float(ms) if ms > 0.0)
}

/// The names of the `ParameterType` cases in `types`.
fn types(query: &PhpArray) -> Vec<String> {
    match field(query, "types") {
        Value::Array(types) => types
            .iter()
            .map(|(_, r#type)| match r#type {
                Value::Object(object) => object
                    .downcast_ref::<EnumCase>()
                    .map_or_else(String::new, |case| case.name().to_owned()),
                other => format!("{other:?}"),
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn names(types: &[ParameterType]) -> Vec<String> {
    types.iter().map(|t| t.name().to_owned()).collect()
}

/// `assertSame($expected, $params)`.
fn same_params(expected: &[Value], query: &PhpArray) -> bool {
    let Value::Array(params) = field(query, "params") else {
        return false;
    };
    params.len() == expected.len()
        && params
            .iter()
            .zip(expected)
            .all(|((_, got), want)| match (got, want) {
                (Value::Resource(got), Value::Resource(want)) => got.same(want),
                (got, want) => got.identical(want),
            })
}

#[derive(Clone, Copy, Debug)]
enum Execute {
    Statement,
    Query,
}

/// `provideExecuteMethod()`, on a connection.
fn execute_sql(execute: Execute, conn: &Connection, sql: &str) {
    match execute {
        Execute::Statement => {
            block(conn.execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())).unwrap();
        }
        Execute::Query => {
            block(conn.execute_query(sql, &PhpArray::new(), &ParameterTypes::new())).unwrap();
        }
    }
}

#[rstest]
#[case::executeStatement(Execute::Statement)]
#[case::executeQuery(Execute::Query)]
fn testWithoutBinding(#[case] execute: Execute) {
    let init = init(true);

    execute_sql(
        execute,
        &init.conn,
        "INSERT INTO products(name, price, stock) VALUES (\"product1\", 12.5, 5)",
    );

    let debug = debug(&init);
    assert!(
        debug.len() == 2
            && sql(&debug[1])
                == "INSERT INTO products(name, price, stock) VALUES (\"product1\", 12.5, 5)"
            && same_params(&[], &debug[1])
            && types(&debug[1]).is_empty()
            && timed(&debug[1])
    );
}

#[rstest]
#[case::executeStatement(Execute::Statement)]
#[case::executeQuery(Execute::Query)]
fn testWithValueBound(#[case] execute: Execute) {
    let init = init(true);
    let sql_text = "INSERT INTO products(name, price, stock, picture, tags, created_at)\nVALUES (?, ?, ?, ?, ?, ?)";
    let res = get_resource_from_string("mydata");

    run_now(async {
        let mut stmt = init.conn.prepare(sql_text).await.unwrap();
        stmt.bind_value(1, Value::from("product1"), ParameterType::String)
            .unwrap();
        stmt.bind_value(2, Value::Float(12.5), ParameterType::String)
            .unwrap();
        stmt.bind_value(3, Value::Int(5), ParameterType::Integer)
            .unwrap();
        stmt.bind_value(4, Value::Resource(res.clone()), ParameterType::Binary)
            .unwrap();
        stmt.bind_value(
            5,
            Value::Array(PhpArray::list([Value::from("foo"), Value::from("bar")])),
            "simple_array",
        )
        .unwrap();
        let date = DateTimeImmutable::from_fields(
            Fields {
                year: 2022,
                month: 6,
                day: 12,
                hour: 11,
                ..Fields::default()
            },
            date_default_timezone_get(),
        );
        stmt.bind_value(6, date.object(), "datetime_immutable")
            .unwrap();
        match execute {
            Execute::Statement => {
                stmt.execute_statement().await.unwrap();
            }
            Execute::Query => {
                stmt.execute_query().await.unwrap();
            }
        }
        Ok::<(), php2rs_compatibility_tools::value::Thrown>(())
    })
    .unwrap();

    let debug = debug(&init);
    assert!(
        debug.len() == 2
            && sql(&debug[1]) == sql_text
            && same_params(
                &[
                    Value::from("product1"),
                    Value::Float(12.5),
                    Value::Int(5),
                    Value::Resource(res),
                    Value::from("foo,bar"),
                    Value::from("2022-06-12 11:00:00"),
                ],
                &debug[1]
            )
            && types(&debug[1])
                == names(&[
                    ParameterType::String,
                    ParameterType::String,
                    ParameterType::Integer,
                    ParameterType::Binary,
                    ParameterType::String,
                    ParameterType::String,
                ])
            && timed(&debug[1])
    );
}

#[rstest]
#[case::executeStatement(Execute::Statement)]
#[case::executeQuery(Execute::Query)]
fn testWithParamBound(#[case] execute: Execute) {
    let init = init(true);
    let sql_text =
        "INSERT INTO products(name, price, stock, picture, tags)\nVALUES (?, ?, ?, ?, ?)";
    let res = get_resource_from_string("mydata");
    let expected_res = res.clone();

    run_now(async {
        let mut stmt = init.conn.prepare(sql_text).await.unwrap();
        stmt.bind_value(1, Value::from("product1"), ParameterType::String)
            .unwrap();
        stmt.bind_value(2, Value::from("12.5"), ParameterType::String)
            .unwrap();
        stmt.bind_value(3, Value::Int(5), ParameterType::Integer)
            .unwrap();
        stmt.bind_value(4, Value::Resource(res), ParameterType::Binary)
            .unwrap();
        match execute {
            Execute::Statement => {
                stmt.execute_statement().await.unwrap();
            }
            Execute::Query => {
                stmt.execute_query().await.unwrap();
            }
        }
        Ok::<(), php2rs_compatibility_tools::value::Thrown>(())
    })
    .unwrap();

    // Debug data should not be affected by these changes
    let debug = debug(&init);
    assert!(
        debug.len() == 2
            && sql(&debug[1]) == sql_text
            && same_params(
                &[
                    Value::from("product1"),
                    Value::from("12.5"),
                    Value::Int(5),
                    Value::Resource(expected_res),
                ],
                &debug[1]
            )
            && types(&debug[1])
                == names(&[
                    ParameterType::String,
                    ParameterType::String,
                    ParameterType::Integer,
                    ParameterType::Binary,
                ])
            && timed(&debug[1])
    );
}

#[derive(Clone, Copy, Debug)]
enum End {
    Commit,
    Rollback,
}

fn end_transaction(end: End, conn: &Connection) {
    match end {
        End::Commit => block(conn.commit()).unwrap(),
        End::Rollback => block(conn.roll_back()).unwrap(),
    }
}

#[rstest]
#[case::commit(End::Commit, "\"COMMIT\"")]
#[case::rollback(End::Rollback, "\"ROLLBACK\"")]
fn testTransaction(#[case] end: End, #[case] expected_end_transaction_debug: &str) {
    let init = init(true);
    let conn = &init.conn;

    block(conn.begin_transaction()).unwrap();
    block(conn.begin_transaction()).unwrap();
    execute_sql(
        Execute::Statement,
        conn,
        "INSERT INTO products(name, price, stock) VALUES (\"product1\", 12.5, 5)",
    );
    end_transaction(end, conn);
    end_transaction(end, conn);
    block(conn.begin_transaction()).unwrap();
    execute_sql(
        Execute::Statement,
        conn,
        "INSERT INTO products(name, price, stock) VALUES (\"product2\", 15.5, 12)",
    );
    end_transaction(end, conn);

    let debug = debug(&init);
    let savepoint_end = if expected_end_transaction_debug == "\"ROLLBACK\"" {
        "ROLLBACK TO SAVEPOINT DOCTRINE_2"
    } else {
        "RELEASE SAVEPOINT DOCTRINE_2"
    };
    let sqls: Vec<String> = debug.iter().skip(1).map(sql).collect();
    assert_eq!(
        (sqls, debug.iter().skip(1).all(timed)),
        (
            vec![
                "\"START TRANSACTION\"".to_owned(),
                "SAVEPOINT DOCTRINE_2".to_owned(),
                "INSERT INTO products(name, price, stock) VALUES (\"product1\", 12.5, 5)"
                    .to_owned(),
                savepoint_end.to_owned(),
                expected_end_transaction_debug.to_owned(),
                "\"START TRANSACTION\"".to_owned(),
                "INSERT INTO products(name, price, stock) VALUES (\"product2\", 15.5, 12)"
                    .to_owned(),
                expected_end_transaction_debug.to_owned(),
            ],
            true
        )
    );
}

#[derive(Clone, Copy, Debug)]
enum SqlMethod {
    ExecuteStatement,
    ExecuteQuery,
    PreparedStatement,
}

/// `provideExecuteAndEndTransactionMethods()`.
fn run_sql(method: SqlMethod, conn: &Connection, sql: &str) {
    match method {
        SqlMethod::ExecuteStatement => execute_sql(Execute::Statement, conn, sql),
        SqlMethod::ExecuteQuery => execute_sql(Execute::Query, conn, sql),
        SqlMethod::PreparedStatement => {
            run_now(async {
                let mut stmt = conn.prepare(sql).await.unwrap();
                stmt.execute_query().await.unwrap();
                Ok::<(), php2rs_compatibility_tools::value::Thrown>(())
            })
            .unwrap();
        }
    }
}

/// `$this->stopwatch->getEvent('doctrine')`: whether it is started, and
/// its number of periods.
fn doctrine_event(stopwatch: &Stopwatch) -> (bool, usize) {
    let event = stopwatch.get_event("doctrine").unwrap();
    (event.is_started(), event.get_periods().len())
}

#[rstest]
#[case::commit_and_exec(SqlMethod::ExecuteStatement, End::Commit)]
#[case::rollback_and_query(SqlMethod::ExecuteQuery, End::Rollback)]
#[case::prepared_statement(SqlMethod::PreparedStatement, End::Commit)]
fn testGlobalDoctrineDuration(#[case] sql_method: SqlMethod, #[case] end: End) {
    let init = init(true);
    let stopwatch = init.stopwatch.as_deref().unwrap();
    let mut events = vec![doctrine_event(stopwatch).1];

    block(init.conn.begin_transaction()).unwrap();
    events.push(doctrine_event(stopwatch).1);
    let started_after_begin = doctrine_event(stopwatch).0;

    run_sql(sql_method, &init.conn, "SELECT * FROM products");
    events.push(doctrine_event(stopwatch).1);
    let started_after_sql = doctrine_event(stopwatch).0;

    end_transaction(end, &init.conn);
    let (started_after_end, periods) = doctrine_event(stopwatch);
    events.push(periods);

    assert_eq!(
        (
            events,
            started_after_begin,
            started_after_sql,
            started_after_end
        ),
        (vec![1, 2, 3, 4], false, false, false)
    );
}

#[rstest]
#[case::commit_and_exec(SqlMethod::ExecuteStatement, End::Commit)]
#[case::rollback_and_query(SqlMethod::ExecuteQuery, End::Rollback)]
#[case::prepared_statement(SqlMethod::PreparedStatement, End::Commit)]
fn testWithoutStopwatch(#[case] sql_method: SqlMethod, #[case] end: End) {
    let init = init(false);

    block(init.conn.begin_transaction()).unwrap();
    run_sql(sql_method, &init.conn, "SELECT * FROM products");
    end_transaction(end, &init.conn);

    assert!(init.stopwatch.is_none());
}
