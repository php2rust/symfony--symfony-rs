//! Port of Symfony\Component\VarDumper\Tests\Caster\SqliteCasterTest.php
//! (feature `sqlite`).
//!
//! Upstream: symfony/var-dumper Tests/Caster/SqliteCasterTest.php

#![cfg(feature = "sqlite")]

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_var_dumper::ext::sqlite3::Sqlite3Object;
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

#[test]
fn testSqlite3Result() {
    let db = Sqlite3Object::new(":memory:").unwrap();
    db.exec("CREATE TABLE foo (id INTEGER PRIMARY KEY, bar TEXT)")
        .unwrap();
    db.exec("INSERT INTO foo (bar) VALUES (\"baz\")").unwrap();
    let stmt = db.prepare("SELECT id, bar FROM foo").unwrap();
    let result = Value::Object(Arc::new(stmt.execute().unwrap()));

    VarDumperTestTrait::new().assert_dump_matches_format(
        &Value::from(
            "SQLite3Result {\n  columnNames: array:2 [\n    0 => \"id\"\n    1 => \"bar\"\n  ]\n}",
        ),
        &result,
        0,
        "",
    );
}
