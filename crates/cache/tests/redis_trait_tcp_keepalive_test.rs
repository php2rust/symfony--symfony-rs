//! RedisTraitTcpKeepaliveTest.php at symfony/cache: `createConnection()`
//! of a `\RedisArray` with the `tcp_keepalive` option. The array connects
//! lazily, so the option is set with no server.
//!
//! Upstream: symfony/cache Tests/Traits/RedisTraitTcpKeepaliveTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::redis_trait;

#[test]
fn testCreateConnectionForRedisArrayWithTcpKeepalive() {
    let mut options = PhpArray::new();
    options.insert("tcp_keepalive", Value::Int(60));

    let connection = redis_trait::create_connection(
        "redis:?host[127.0.0.1:6379]&host[127.0.0.1:6380]",
        &options,
    )
    .unwrap();

    assert_eq!(redis_trait::REDIS_ARRAY_CLASS, connection.class());
}
