//! RedisTraitTest.php at symfony/cache: `RedisTrait::createConnection()`
//! against live servers. The tests skip without a Redis server at
//! `REDIS_HOST`; the ones that need `REDIS_AUTHENTICATED_HOST` (a server
//! with the password `p@ssword`) skip without it, as upstream's do.
//!
//! Upstream: symfony/cache Tests/Traits/RedisTraitTest.php

use php_value::{PhpArray, Value};
use symfony_cache::exception::Exception;
use symfony_cache::php_redis::{self, Auth, Redis};
use symfony_cache::redis_trait::{self, RedisConnection};

use crate::redis_adapter_test::{options, redis_available, redis_host};

/// `getenv('REDIS_AUTHENTICATED_HOST')`, with a note on stderr when the
/// test skips without it.
fn authenticated_host() -> Option<String> {
    let host = std::env::var("REDIS_AUTHENTICATED_HOST").ok();
    if host.is_none() {
        eprintln!("REDIS_AUTHENTICATED_HOST env var is not defined.");
    }
    host
}

/// The value `testPconnectSelectsCorrectDatabase` sets on database 1.
const CACHE_VALUE_ON_DB1: &str = "I should only be on database 1";

fn redis_of(connection: &RedisConnection) -> &Redis {
    connection.as_redis().expect("a \\Redis")
}

#[test]
fn testUrlDecodeParameters() {
    if !redis_available() {
        return;
    }
    let Some(host) = authenticated_host() else {
        return;
    };
    let connection =
        redis_trait::create_connection(&format!("redis://:p%40ssword@{host}"), &PhpArray::new())
            .unwrap();

    assert_eq!(php_redis::REDIS_CLASS, connection.class());
    assert_eq!(
        Some(Auth::Password("p@ssword".to_owned())),
        redis_of(&connection).get_auth().unwrap()
    );
}

/// `testPconnectSelectsCorrectDatabase`: phpredis keeps the database of
/// a pooled persistent connection. Our connections are not pooled, so
/// each `createConnection()` selects its own database.
#[test]
fn testPconnectSelectsCorrectDatabase() {
    if !redis_available() {
        return;
    }
    let dsn = format!("redis://{}", redis_host());

    let cache_key = b"testPconnectSelectsCorrectDatabase";

    // First connect to database 1 and set a value there so we can
    // identify this database:
    let db1 = redis_trait::create_connection(
        &dsn,
        &options(&[("dbindex", Value::Int(1)), ("persistent", Value::Int(1))]),
    )
    .unwrap();
    assert_eq!(php_redis::REDIS_CLASS, db1.class());
    assert_eq!(1, redis_of(&db1).get_db_num().unwrap());
    redis_of(&db1)
        .set(cache_key, CACHE_VALUE_ON_DB1.as_bytes())
        .unwrap();
    assert_eq!(
        Value::from(CACHE_VALUE_ON_DB1),
        redis_of(&db1).get(cache_key).unwrap()
    );

    drop(db1);

    // Now connect to database 0 and see that we do not actually ended up
    // on database 1 by checking the value:
    let db0 = redis_trait::create_connection(
        &dsn,
        &options(&[("dbindex", Value::Int(0)), ("persistent", Value::Int(1))]),
    )
    .unwrap();
    assert_eq!(php_redis::REDIS_CLASS, db0.class());
    assert_eq!(0, redis_of(&db0).get_db_num().unwrap());
    assert_ne!(
        Value::from(CACHE_VALUE_ON_DB1),
        redis_of(&db0).get(cache_key).unwrap()
    );
}

/// `provideDbIndexDsnParameter()`.
#[test]
fn testDbIndexDsnParameter() {
    if !redis_available() {
        return;
    }
    let Some(auth_host) = authenticated_host() else {
        return;
    };
    let host = redis_host();
    for (dsn, expected_db) in [
        (format!("redis://:p%40ssword@{auth_host}"), 0),
        (format!("redis:?host[{host}]"), 0),
        (format!("redis:?host[{host}]&dbindex=1"), 1),
        (format!("redis://:p%40ssword@{auth_host}?dbindex=2"), 2),
        (format!("redis://:p%40ssword@{auth_host}/4"), 4),
        (format!("redis://:p%40ssword@{auth_host}/?dbindex=5"), 5),
    ] {
        let connection = redis_trait::create_connection(&dsn, &PhpArray::new()).unwrap();
        assert_eq!(
            expected_db,
            redis_of(&connection).get_db_num().unwrap(),
            "{dsn}"
        );
    }
}

/// `provideInvalidDbIndexDsnParameter()`.
#[test]
fn testInvalidDbIndexDsnParameter() {
    if !redis_available() {
        return;
    }
    let Some(auth_host) = authenticated_host() else {
        return;
    };
    for dsn in [
        format!("redis://:p%40ssword@{auth_host}/abc"),
        format!("redis://:p%40ssword@{auth_host}/3?dbindex=6"),
    ] {
        let e = redis_trait::create_connection(&dsn, &PhpArray::new()).unwrap_err();
        let exception = Exception::of(&*e).expect("a cache exception");
        assert!(
            exception.instance_of("Symfony\\Component\\Cache\\Exception\\InvalidArgumentException"),
            "{dsn}"
        );
    }
}

/// `assertAuthMatchesExpected($expectedAuth, $parameters)`.
#[track_caller]
fn assert_auth_matches_expected(expected: &[&str], parameters: &PhpArray) {
    let get = |name: &str| parameters.get(&php_value::Key::from(name)).cloned();
    match expected {
        [user, password] => {
            assert_eq!(Some(Value::from(*user)), get("username"));
            assert_eq!(Some(Value::from(*password)), get("password"));
        }
        [password] => {
            assert_eq!(None, get("username"));
            assert_eq!(Some(Value::from(*password)), get("password"));
        }
        _ => {
            assert_eq!(None, get("username"));
            assert_eq!(None, get("password"));
        }
    }
}

/// A case of `providePredisMasterAuthResolution()`: the DSN, the `auth`
/// option and the credentials the client gets.
type AuthCase = (&'static str, Option<[&'static str; 2]>, [&'static str; 2]);

/// `providePredisMasterAuthResolution()`.
const PREDIS_MASTER_AUTH_RESOLUTION: &[AuthCase] = &[
    ("redis://user:pass@localhost", None, ["user", "pass"]),
    (
        "redis://user@pass@localhost?auth[]=otheruser&auth[]=otherpass",
        None,
        ["otheruser", "otherpass"],
    ),
    (
        "redis://localhost?auth[]=user&auth[]=pass",
        None,
        ["user", "pass"],
    ),
    (
        "redis://localhost",
        Some(["user", "pass"]),
        ["user", "pass"],
    ),
    (
        "redis://localhost?auth[]=query-user&auth[]=query-pass",
        Some(["opt-user", "opt-pass"]),
        ["query-user", "query-pass"],
    ),
];

/// Upstream captures the `$options` that `createConnection()` gives the
/// `\Predis\Client` constructor; here the client keeps them
/// (`getOptions()`), and it does not connect.
#[test]
fn testPredisMasterAuthResolution() {
    for (dsn, auth, expected) in PREDIS_MASTER_AUTH_RESOLUTION {
        let mut pairs = vec![("class", Value::from(redis_trait::PREDIS_CLIENT_CLASS))];
        if let Some([user, password]) = auth {
            let mut pair = PhpArray::new();
            pair.push(Value::from(*user)).unwrap();
            pair.push(Value::from(*password)).unwrap();
            pairs.push(("auth", Value::Array(pair)));
        }
        let connection = redis_trait::create_connection(dsn, &options(&pairs)).unwrap();
        let client = connection.as_predis().expect("a \\Predis\\Client");
        let parameters = match client.options().get("parameters") {
            Some(Value::Array(parameters)) => parameters.clone(),
            _ => PhpArray::new(),
        };
        assert_auth_matches_expected(expected, &parameters);
    }
}

/// A case of `providePredisSentinelAuthResolution()`.
type SentinelAuthCase = (
    &'static str,
    Option<[&'static str; 2]>,
    &'static [&'static str],
    &'static [&'static str],
);

/// `providePredisSentinelAuthResolution()`: the DSN, the `auth` option,
/// the master's auth and the Sentinel's auth (empty for none).
const PREDIS_SENTINEL_AUTH_RESOLUTION: &[SentinelAuthCase] = &[
    // master userinfo, no sentinel auth
    (
        "redis://master-user:master-pass@localhost?redis_sentinel=mymaster",
        None,
        &["master-user", "master-pass"],
        &[],
    ),
    // sentinel query auth, master userinfo
    (
        "redis://master-user:master-pass@localhost?redis_sentinel=mymaster&auth[]=sentinel-user&auth[]=sentinel-pass",
        None,
        &["master-user", "master-pass"],
        &["sentinel-user", "sentinel-pass"],
    ),
    // sentinel options auth when query missing
    (
        "redis://master-pass@localhost?redis_sentinel=mymaster",
        Some(["sentinel-user", "sentinel-pass"]),
        &["master-pass"],
        &["sentinel-user", "sentinel-pass"],
    ),
    // sentinel query auth beats options auth
    (
        "redis://master-pass@localhost?redis_sentinel=mymaster&auth[]=query-user&auth[]=query-pass",
        Some(["opt-user", "opt-pass"]),
        &["master-pass"],
        &["query-user", "query-pass"],
    ),
    // auth shared by master and sentinel when no userinfo
    (
        "redis://localhost?redis_sentinel=mymaster&auth=shared-pass",
        None,
        &["shared-pass"],
        &["shared-pass"],
    ),
];

/// `testPredisSentinelAuthResolution`: upstream captures the arguments
/// of a `\Predis\Client` subclass; here they are read back from the
/// client: the master's auth from its `parameters` option, the
/// Sentinel's from the first Sentinel's parameters.
#[test]
fn testPredisSentinelAuthResolution() {
    for (dsn, auth, master, sentinel) in PREDIS_SENTINEL_AUTH_RESOLUTION {
        let mut pairs = vec![("class", Value::from(redis_trait::PREDIS_CLIENT_CLASS))];
        if let Some([user, password]) = auth {
            let mut pair = PhpArray::new();
            pair.push(Value::from(*user)).unwrap();
            pair.push(Value::from(*password)).unwrap();
            pairs.push(("auth", Value::Array(pair)));
        }
        let connection = redis_trait::create_connection(dsn, &options(&pairs)).unwrap();
        let client = connection.as_predis().expect("a \\Predis\\Client");
        let parameters = match client.options().get("parameters") {
            Some(Value::Array(parameters)) => parameters.clone(),
            _ => PhpArray::new(),
        };
        assert_auth_matches_expected(master, &parameters);
        let predis::Connection::Sentinel(replication) = &**client.connection() else {
            panic!("a Sentinel replication: {dsn}");
        };
        let sentinels = replication.sentinels();
        assert_auth_matches_expected(sentinel, sentinels.first().expect("a Sentinel"));
    }
}

/// `testCreateConnection` with `provideCreateConnection()`: the class of
/// the connection of the first hosts of `REDIS_CLUSTER_HOSTS` (skipped
/// without it, as upstream's is).
#[test]
fn testCreateConnection() {
    if !redis_available() {
        return;
    }
    let Some(hosts) = std::env::var("REDIS_CLUSTER_HOSTS")
        .ok()
        .filter(|h| !h.is_empty())
    else {
        eprintln!("REDIS_CLUSTER_HOSTS env var is not defined.");
        return;
    };
    let hosts: Vec<String> = hosts.split(' ').map(|h| format!("host[{h}]")).collect();
    let cases = [
        (
            format!("redis:?{}&redis_cluster=1", hosts[0]),
            "RedisCluster",
        ),
        (
            format!("redis:?{}&redis_cluster=true", hosts[0]),
            "RedisCluster",
        ),
        (format!("redis:?{}", hosts[0]), php_redis::REDIS_CLASS),
        (
            format!("redis:?{}", hosts[..2.min(hosts.len())].join("&")),
            redis_trait::REDIS_ARRAY_CLASS,
        ),
    ];
    for (dsn, expected) in cases {
        let connection = redis_trait::create_connection(&dsn, &PhpArray::new()).unwrap();
        assert_eq!(expected, connection.class(), "{dsn}");
    }
}
