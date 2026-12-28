//! RedisTagAwareAdapterPolicyTest.php at symfony/cache: the eviction
//! policy `getRedisEvictionPolicy()` finds, over a mocked `info()` (here
//! a closure that counts its calls).
//!
//! Upstream: symfony/cache Tests/Adapter/RedisTagAwareAdapterPolicyTest.php

use std::cell::Cell;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::redis_tag_aware_adapter::eviction_policy;

fn array(pairs: &[(&str, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(*k, v.clone());
    }
    Value::Array(array)
}

fn s(value: &str) -> Value {
    Value::from(value)
}

/// `getEvictionPolicy($memoryInfo, $info, $infoCalls)`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the calls read like upstream's, which pass the arrays"
)]
fn get_eviction_policy(memory_info: Value, info: Value, info_calls: usize) -> String {
    let calls = Cell::new(0);
    let policy = eviction_policy([|section: Option<&str>| {
        calls.set(calls.get() + 1);
        Ok(if section.is_some() {
            memory_info.clone()
        } else {
            info.clone()
        })
    }])
    .unwrap();
    assert_eq!(info_calls, calls.get());
    policy
}

#[test]
fn testElastiCacheServerlessValkey() {
    let info = array(&[
        ("redis_version", Value::Float(7.2)),
        ("server_name", s("valkey")),
        ("valkey_version", Value::Int(8)),
        ("redis_mode", s("cluster")),
        ("os", s("Amazon ElastiCache")),
        ("arch_bits", Value::Int(64)),
        ("run_id", Value::Int(0)),
        ("role", s("master")),
        ("connected_slaves", Value::Int(1)),
        (
            "slave0",
            s("ip=xxx.cache.amazonaws.com,port=6380,state=online,offset=0,lag=0"),
        ),
        ("cluster_enabled", Value::Int(1)),
    ]);
    assert_eq!(
        "volatile-lru",
        get_eviction_policy(Value::Bool(false), info, 2)
    );
}

#[test]
fn testElastiCacheServerlessRedis() {
    let info = array(&[
        ("redis_version", Value::Float(7.1)),
        ("redis_mode", s("cluster")),
        ("arch_bits", Value::Int(64)),
        ("run_id", Value::Int(0)),
        ("role", s("master")),
        ("connected_slaves", Value::Int(1)),
        (
            "slave0",
            s("ip=xxx.serverless.euw1.cache.amazonaws.com,port=6380,state=online,offset=0,lag=0"),
        ),
        ("cluster_enabled", Value::Int(1)),
    ]);
    assert_eq!("volatile-lru", get_eviction_policy(array(&[]), info, 2));
}

#[test]
fn testElastiCacheServerlessWithPredisSections() {
    let info = array(&[
        (
            "Server",
            array(&[
                ("redis_version", s("7.1")),
                ("redis_mode", s("cluster")),
                ("arch_bits", s("64")),
                ("run_id", s("0")),
            ]),
        ),
        (
            "Replication",
            array(&[
                ("role", s("master")),
                ("connected_slaves", s("1")),
                (
                    "slave0",
                    s(
                        "ip=xxx.serverless.euw1.cache.amazonaws.com,port=6380,state=online,offset=0,lag=0",
                    ),
                ),
            ]),
        ),
        ("Cluster", array(&[("cluster_enabled", s("1"))])),
    ]);
    assert_eq!("volatile-lru", get_eviction_policy(array(&[]), info, 2));
}

#[test]
fn testReportedPolicyIsUsed() {
    assert_eq!(
        "allkeys-lru",
        get_eviction_policy(
            array(&[("maxmemory_policy", s("allkeys-lru"))]),
            Value::Bool(false),
            1
        )
    );
    assert_eq!(
        "noeviction",
        get_eviction_policy(
            array(&[("Memory", array(&[("maxmemory_policy", s("noeviction"))]))]),
            Value::Bool(false),
            1
        )
    );
}

#[test]
fn testUnknownPolicyIsEmpty() {
    assert_eq!(
        "",
        get_eviction_policy(Value::Bool(false), Value::Bool(false), 2)
    );
    assert_eq!(
        "",
        get_eviction_policy(
            array(&[]),
            array(&[
                ("redis_mode", s("standalone")),
                ("os", s("Linux 6.6.0 x86_64")),
                ("run_id", s("5c1f2d3e4a5b6c7d8e9f00112233445566778899")),
            ]),
            2
        )
    );
    assert_eq!(
        "",
        get_eviction_policy(
            array(&[]),
            array(&[
                ("redis_mode", s("cluster")),
                ("os", s("Amazon ElastiCache")),
                ("run_id", s("5c1f2d3e4a5b6c7d8e9f00112233445566778899")),
            ]),
            2
        )
    );
    assert_eq!(
        "",
        get_eviction_policy(
            array(&[]),
            array(&[
                ("redis_mode", s("cluster")),
                ("run_id", Value::Int(0)),
                (
                    "slave0",
                    s("ip=xxx.serverless.euw1.cache.amazonaws.com.example.org,port=6380")
                ),
            ]),
            2
        )
    );
}
