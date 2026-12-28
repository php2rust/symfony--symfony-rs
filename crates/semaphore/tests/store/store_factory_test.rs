//! Upstream: symfony/semaphore Tests/Store/StoreFactoryTest.php
//!
//! The Relay cases are not here (Relay is not ported), and neither are the
//! DSN cases: upstream checks `class_exists(AbstractAdapter::class)` with
//! no `use` for it, so the name is resolved in the test's namespace, the
//! class does not exist and the cases are never yielded.

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_semaphore::store::store_factory::Connection;
use php2rs_rustfony_semaphore::store::{StoreFactory, lock_store, redis_store};
use rstest::rstest;
use symfony_cache::php_redis::Redis;
use symfony_cache::redis_trait::RedisConnection;
use symfony_lock::LockFactory;
use symfony_lock::store::FlockStore;

fn lock_factory() -> Connection<'static> {
    Connection::LockFactory(LockFactory::new(Arc::new(FlockStore::new(None).unwrap())))
}

fn predis_client() -> Connection<'static> {
    let predis = predis::Client::new(&Value::Null, &Value::Array(PhpArray::new())).unwrap();
    Connection::Redis(RedisConnection::Predis(predis))
}

fn redis() -> Connection<'static> {
    Connection::Redis(RedisConnection::Redis(Arc::new(Redis::new())))
}

#[rstest]
#[case::lock_factory(lock_factory(), lock_store::CLASS)]
#[case::predis_client(predis_client(), redis_store::CLASS)]
#[case::redis(redis(), redis_store::CLASS)]
fn testCreateStore(#[case] connection: Connection<'static>, #[case] expected_store_class: &str) {
    let store = StoreFactory::create_store(connection).unwrap();

    assert_eq!(expected_store_class, store.debug_type());
}

#[test]
fn testCreateStoreWithUnsupportedDsnDoesNotLeakCredentials() {
    let e = StoreFactory::create_store(Connection::Dsn("unsupported://user:s3cr3t@localhost"))
        .expect_err("An exception should have been thrown.");
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
    assert_eq!("No semaphore store supports the given DSN.", e.message());
    assert!(!e.message().contains("s3cr3t"));
}
