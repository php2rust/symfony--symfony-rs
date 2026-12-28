//! Upstream: symfony/lock Tests/Store/RedisProxyStoreFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_lock::store::redis_store;
use php2rs_rustfony_lock::store::store_factory::{Connection, StoreFactory};
use symfony_cache::php_redis::{Redis, redis_exception};
use symfony_cache::redis_trait::RedisConnection;

#[test]
fn testCreateStore() {
    // createStub(RedisProxy::class): a lazy \Redis that is never used.
    let proxy = Redis::lazy(Box::new(|| Err(redis_exception("stub"))));
    let store =
        StoreFactory::create_store_for(Connection::Redis(RedisConnection::Redis(Arc::new(proxy))))
            .unwrap();

    assert_eq!(redis_store::CLASS, store.debug_type());
}
