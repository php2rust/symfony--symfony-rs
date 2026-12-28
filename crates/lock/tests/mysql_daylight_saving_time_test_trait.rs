//! `MysqlDaylightSavingTimeTestTrait`: a MySQL lock keeps its expiry when
//! the session time zone goes back one hour.
//!
//! Upstream: symfony/lock Tests/Store/MysqlDaylightSavingTimeTestTrait.php
//!
//! The test skips without `MYSQL_HOST`, or when the server has no time
//! zone tables.

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::pdo::{Pdo, PdoInterface as _};
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface;

use crate::database_support as db;

/// `__METHOD__` of `doTestMysqlLockSurvivesDaylightSavingTimeChange()`.
const METHOD: &str = "Symfony\\Component\\Lock\\Tests\\Store\\MysqlDaylightSavingTimeTestTrait::doTestMysqlLockSurvivesDaylightSavingTimeChange";

/// The database of the test.
const DBNAME: &str = "symfony_lock_test";

/// `array{host, user, password, dbname}`: the connection of
/// `createMysqlStore()`.
pub struct MysqlParams {
    /// `host`.
    pub host: String,
    /// `user`.
    pub user: String,
    /// `password`.
    pub password: String,
    /// `dbname`.
    pub dbname: &'static str,
}

/// The store, and a closure that runs SQL on its connection.
pub type MysqlStore = (Box<dyn PersistingStoreInterface>, Box<dyn Fn(&str)>);

/// One case of the test.
struct Case {
    /// The assertion message.
    name: &'static str,
    /// `SET TIMESTAMP` when the holder saves its key.
    holder_time: i64,
    /// `SET TIMESTAMP` when the contender saves its key.
    contender_time: i64,
    /// Whether the holder still has the lock.
    holder_keeps_lock: bool,
}

/// `testMysqlLockSurvivesDaylightSavingTimeChange()`. On 2025-11-02,
/// America/Chicago went from 02:00 CDT back to 01:00 CST at 07:00 UTC,
/// so 01:00-02:00 local happened twice.
pub fn mysql_lock_survives_daylight_saving_time_change(
    create_mysql_store: &dyn Fn(&MysqlParams) -> MysqlStore,
) {
    let cases = [
        Case {
            name: "lock taken before 02:00 CST",
            // gmmktime(7, 58, 0, 11, 2, 2025)
            holder_time: 1_762_070_280,
            // gmmktime(8, 0, 30, 11, 2, 2025)
            contender_time: 1_762_070_430,
            holder_keeps_lock: true,
        },
        Case {
            name: "lock expired after the second 01:00",
            // gmmktime(6, 58, 0, 11, 2, 2025)
            holder_time: 1_762_066_680,
            // gmmktime(7, 4, 0, 11, 2, 2025)
            contender_time: 1_762_067_040,
            holder_keeps_lock: false,
        },
    ];
    for case in &cases {
        if !run_case(create_mysql_store, case) {
            return;
        }
    }
}

/// The `finally` block: drops the database when the case ends or fails.
struct DropDatabase<'a>(&'a Pdo);

impl Drop for DropDatabase<'_> {
    fn drop(&mut self) {
        let _ = self.0.exec(&format!("DROP DATABASE IF EXISTS {DBNAME}"));
    }
}

/// `doTestMysqlLockSurvivesDaylightSavingTimeChange()`; `false` when the
/// test is skipped.
fn run_case(create_mysql_store: &dyn Fn(&MysqlParams) -> MysqlStore, case: &Case) -> bool {
    let Some(params) = db::mysql_params(DBNAME) else {
        return false;
    };
    let _guard = db::mysql_guard();
    let pdo = Pdo::new(
        &format!("mysql:host={}", params.host),
        Some(&params.user),
        Some(&params.password),
    )
    .unwrap();

    let converted = pdo
        .query_column("SELECT CONVERT_TZ('2025-11-02 07:00:00', '+00:00', 'America/Chicago')")
        .unwrap();
    if converted == Value::Null {
        eprintln!("skipped: MySQL time zone tables are not loaded");
        return false;
    }

    pdo.exec(&format!("CREATE DATABASE IF NOT EXISTS {DBNAME}"))
        .unwrap();

    let _finally = DropDatabase(&pdo);
    let (store, exec) = create_mysql_store(&params);
    exec("SET time_zone = 'America/Chicago'");
    let holder = Key::new(METHOD);
    let contender = Key::new(METHOD);

    exec(&format!("SET TIMESTAMP = {}", case.holder_time));
    store.save(&holder).unwrap();

    exec(&format!("SET TIMESTAMP = {}", case.contender_time));
    match store.save(&contender) {
        // expected when the holder keeps the lock
        Err(e) if e.is_conflicted() => {}
        result => result.unwrap(),
    }

    assert_eq!(
        case.holder_keeps_lock,
        store.exists(&holder).unwrap(),
        "{}",
        case.name
    );
    assert_eq!(
        !case.holder_keeps_lock,
        store.exists(&contender).unwrap(),
        "{}",
        case.name
    );
    true
}
