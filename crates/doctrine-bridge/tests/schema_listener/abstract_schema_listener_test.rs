//! Port of `AbstractSchemaListenerTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/SchemaListener/AbstractSchemaListenerTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_doctrine_bridge::schema_listener::IsSameDatabaseChecker;
use php2rust_doctrine_dbal::ParameterTypes;
use php2rust_doctrine_orm::run_now::run_now;
use rstest::rstest;

use super::connection;

#[rstest]
fn testSameDatabaseChecker() {
    // Create two distinct in-memory SQLite databases
    let connection1 = connection(&[]);
    let connection2 = connection(&[]);
    let exec = |connection: &php2rust_doctrine_dbal::Connection, sql: &str| {
        run_now(async {
            Ok(connection
                .execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())
                .await)
        })
        .unwrap()
    };

    let same = IsSameDatabaseChecker::new(connection1.clone())
        .check(&|sql| exec(&connection1, sql))
        .unwrap();
    let other = IsSameDatabaseChecker::new(connection1.clone())
        .check(&|sql| exec(&connection2, sql))
        .unwrap();

    let remaining_tables = run_now(async {
        let mut result = connection1
            .execute_query(
                "SELECT name FROM sqlite_schema WHERE name <> \"sqlite_sequence\"",
                &PhpArray::new(),
                &ParameterTypes::new(),
            )
            .await
            .unwrap();
        Ok(result.fetch_first_column().unwrap())
    })
    .unwrap();

    assert_eq!(
        (same, other, remaining_tables),
        (true, false, Vec::new()),
        "Temporary table was dropped"
    );
}
