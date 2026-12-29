//! `PdoAdapter` and `PdoTagAwareAdapter` on the servers of
//! `POSTGRES_HOST` and `MYSQL_HOST` (`MYSQL_USERNAME`, `MYSQL_PASSWORD`):
//! upstream's two tests with PostgreSQL, and the same operations on both
//! servers. A test without its server is skipped, as upstream's.
//!
//! Upstream: symfony/cache Tests/Adapter/AbstractPdoAdapterTestCase.php Tests/Adapter/PdoAdapterTest.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::clock::sleep;
use php2rs_compatibility_tools::value::{PhpArray, Value, ops};
use php2rs_rustfony_cache::pdo_adapter::{ConnOrDsn, Options, PdoAdapter, PdoConnection};
use php2rs_rustfony_cache::pdo_tag_aware_adapter::{PdoTagAwareAdapter, TagOptions};
use php2rs_rustfony_cache::{AdapterInterface, PruneableInterface, TagAwareAdapterInterface};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};
use rstest::rstest;
use symfony_cache_contracts::ItemInterface;

use crate::adapter_test_case::time_sensitive;

/// A server, which one test uses at a time.
struct Server {
    dsn: String,
    options: Options,
    _guard: MutexGuard<'static, ()>,
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    PostgreSql,
    MySql,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

impl Server {
    fn new(kind: Kind) -> Option<Self> {
        static GUARD: Mutex<()> = Mutex::new(());
        let (dsn, options) = match kind {
            Kind::PostgreSql => {
                let host = env("POSTGRES_HOST")?;
                let dsn = format!("pgsql:host={host};user=postgres;password=password");
                (dsn, PhpArray::new())
            }
            Kind::MySql => {
                let host = env("MYSQL_HOST")?;
                let dsn = format!("mysql:host={host};dbname=pdo_cache_test");
                let user = env("MYSQL_USERNAME").unwrap_or_else(|| "root".to_owned());
                let password = env("MYSQL_PASSWORD").unwrap_or_default();
                let mut options = PhpArray::new();
                options.insert("db_username", Value::from(user));
                options.insert("db_password", Value::from(password));
                (dsn, options)
            }
        };
        let server = Self {
            dsn,
            options: Options::from_array(&options),
            _guard: GUARD.lock().unwrap_or_else(PoisonError::into_inner),
        };
        if matches!(kind, Kind::MySql) {
            let dsn = server.dsn.replace(";dbname=pdo_cache_test", "");
            let pool =
                PdoAdapter::create(ConnOrDsn::Dsn(dsn), b"", 0, server.options.clone(), None);
            let pdo = pool.unwrap().get_connection().unwrap();
            pdo.exec("CREATE DATABASE IF NOT EXISTS pdo_cache_test")
                .unwrap();
        }
        server.drop_tables();
        Some(server)
    }

    fn pool(&self, namespace: &[u8]) -> PdoAdapter {
        let dsn = ConnOrDsn::Dsn(self.dsn.clone());
        PdoAdapter::create(dsn, namespace, 0, self.options.clone(), None).unwrap()
    }

    fn pdo(&self) -> PdoConnection {
        self.pool(b"").get_connection().unwrap()
    }

    fn drop_tables(&self) {
        let pdo = self.pdo();
        for table in ["cache_items", "cache_tags"] {
            pdo.exec(&format!("DROP TABLE IF EXISTS {table}")).unwrap();
        }
    }

    fn count(&self) -> i64 {
        let rows = self.pdo().execute("SELECT COUNT(*) FROM cache_items", &[]);
        ops::to_int(&rows.unwrap()[0][0])
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.drop_tables();
        }
    }
}

fn save(pool: &impl AdapterInterface, key: &[u8], value: Value, seconds: Option<i64>) {
    let mut item = pool.get_item(key).unwrap();
    item.set(value);
    if let Some(seconds) = seconds {
        item.expires_after(Some(Ttl::Seconds(seconds)));
    }
    assert!(pool.save(&item));
}

#[test]
fn testDsnWithPostgreSQL() {
    let Some(server) = Server::new(Kind::PostgreSql) else {
        return;
    };
    save(&server.pool(b""), b"key", Value::from("value"), None);
}

#[rstest]
#[case::postgresql(Kind::PostgreSql)]
#[case::mysql(Kind::MySql)]
fn testLifetimeEndingAfter2038(#[case] kind: Kind) {
    let Some(server) = Server::new(kind) else {
        return;
    };
    let _clock = time_sensitive();
    let pool = server.pool(b"");
    save(&pool, b"long", Value::from("value"), Some(86400 * 365 * 20));
    save(&pool, b"short", Value::from("value"), Some(1));

    sleep(2);

    assert!(pool.get_item(b"long").unwrap().is_hit());
    assert!(pool.has_item(b"long").unwrap());
    assert!(pool.prune());
    assert_eq!(1, server.count());
}

#[rstest]
#[case::postgresql(Kind::PostgreSql)]
#[case::mysql(Kind::MySql)]
fn operations(#[case] kind: Kind) {
    let Some(server) = Server::new(kind) else {
        return;
    };
    let pool = server.pool(b"ns");
    let other = server.pool(b"n");
    // Bytes that are not text, and a second value for the same key.
    let binary = Value::String(vec![0, 0xff, b'\'', b'\\', 0x80].into());
    for value in [Value::from("first"), binary] {
        save(&pool, b"key", value.clone(), None);
        assert_eq!(value, server.pool(b"ns").get_item(b"key").unwrap().get());
    }
    save(&pool, b"caf\xc3\xa9", Value::Int(1), None);
    save(&other, b"key", Value::Int(2), None);
    assert_eq!(3, server.count());

    assert!(pool.delete_item(b"caf\xc3\xa9").unwrap());
    assert!(!pool.has_item(b"caf\xc3\xa9").unwrap());
    // The namespace `n` does not contain the one of the other pool.
    assert!(other.clear());
    assert!(pool.has_item(b"key").unwrap());
    assert!(!other.has_item(b"key").unwrap());
    assert!(server.pool(b"").clear());
    assert_eq!(0, server.count());
}

#[rstest]
#[case::postgresql(Kind::PostgreSql)]
#[case::mysql(Kind::MySql)]
fn tags(#[case] kind: Kind) {
    let Some(server) = Server::new(kind) else {
        return;
    };
    let dsn = ConnOrDsn::Dsn(server.dsn.clone());
    let pool = PdoTagAwareAdapter::create(
        dsn,
        b"ns",
        0,
        server.options.clone(),
        TagOptions::default(),
        None,
    )
    .unwrap();
    for (key, tag) in [(b"a", "red"), (b"b", "blue")] {
        let mut item = pool.get_item(key).unwrap();
        item.set(Value::Int(1));
        item.tag(&Value::from(tag)).unwrap();
        assert!(pool.save(&item));
    }
    assert!(pool.invalidate_tags(&[b"red"]).unwrap());
    assert!(!pool.has_item(b"a").unwrap());
    assert!(pool.has_item(b"b").unwrap());
    assert!(pool.prune());
}
